//! Manual and opt-in scheduled release checks. Never open URLs supplied by a release.
use crate::{App, Message, download};
use rfd::{MessageButtons, MessageDialog, MessageDialogResult};
use semver::Version;
use std::{
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use winit::event_loop::{ActiveEventLoop, ControlFlow};

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Frequency {
    Off,
    Daily,
    Weekly,
    Monthly,
}
impl Frequency {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
            Self::Monthly => "Every 30 days",
        }
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Schedule {
    pub frequency: Option<Frequency>,
    last_attempt: u64,
    notified: Option<String>,
}

const FILE: &str = "updates.json";

impl Schedule {
    pub fn read(dir: &Path) -> Self {
        match std::fs::read(dir.join(FILE)) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }
    fn save(&self, dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
        crate::profile::write(&dir.join(FILE), &serde_json::to_vec(self)?)?;
        Ok(())
    }
    fn delay(&self, now: u64) -> Option<Duration> {
        let days = match self.frequency? {
            Frequency::Off => return None,
            Frequency::Daily => 1,
            Frequency::Weekly => 7,
            Frequency::Monthly => 30,
        };
        let remaining = if self.last_attempt == 0 || now < self.last_attempt {
            0
        } else {
            (days * 86400u64).saturating_sub(now - self.last_attempt)
        };
        Some(Duration::from_secs(remaining))
    }
    fn announce(&mut self, version: &Version) -> bool {
        if !newer(version)
            || self
                .notified
                .as_ref()
                .is_some_and(|v| v == &version.to_string())
        {
            return false;
        }
        self.notified = Some(version.to_string());
        true
    }
}

#[derive(PartialEq)]
pub enum Check {
    Manual,
    Automatic,
}

fn newer(version: &Version) -> bool {
    version > &Version::parse(CURRENT).expect("Cargo package version")
}

const API: &str = "https://api.github.com/repos/deemoun/yarixamp/releases/latest";
const RELEASES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");
const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(serde::Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: u64,
}

fn available(assets: &[Asset], version: &Version, os: &str, arch: &str) -> bool {
    let suffixes: &[&str] = match (os, arch) {
        ("windows", "x86_64") => &["Windows-x86_64.msi", "Windows-x86_64.exe"],
        ("macos", "aarch64") => &["macOS-arm64.dmg", "macOS-arm64.zip"],
        ("macos", "x86_64") => &["macOS-x86_64.dmg", "macOS-x86_64.zip"],
        ("linux", "aarch64") => &["Linux-aarch64.AppImage"],
        ("linux", "x86_64") => &["Linux-x86_64.AppImage"],
        _ => return false,
    };
    suffixes.iter().any(|suffix| {
        let name = format!("YarixAmp-{version}-{suffix}");
        assets
            .iter()
            .any(|a| a.name == name && a.size > 0 && a.state == "uploaded")
    })
}

fn latest(url: &str) -> Result<Option<Version>, String> {
    #[derive(serde::Deserialize)]
    struct Release {
        tag_name: String,
        draft: bool,
        prerelease: bool,
        assets: Vec<Asset>,
    }
    let body = download::download(url)
        .map_err(|_| "Could not reach a public stable release on GitHub. Check your connection or try again later.")?;
    let release: Release = serde_json::from_slice(&body).map_err(|_| "Invalid GitHub response.")?;
    let tag = &release.tag_name;
    if !release.draft
        && !release.prerelease
        && tag.len() <= 65
        && let Ok(version) = Version::parse(tag.strip_prefix('v').unwrap_or(tag))
        && version.pre.is_empty()
        && version.build.is_empty()
    {
        if newer(&version)
            && !available(
                &release.assets,
                &version,
                std::env::consts::OS,
                std::env::consts::ARCH,
            )
        {
            return Ok(None);
        }
        return Ok(Some(version));
    }
    Err("GitHub returned an unexpected release tag.".into())
}

impl App {
    pub(super) fn set_updates(&mut self, frequency: Frequency) {
        let Some(profile) = &self.profile else {
            return crate::profile::warn("Update preferences require a writable profile.");
        };
        let schedule = &mut self.setup.updates;
        schedule.frequency = Some(frequency);
        if frequency == Frequency::Off {
            schedule.last_attempt = 0;
        }
        if let Err(e) = schedule.save(&profile.dir) {
            schedule.frequency = Some(Frequency::Off);
            crate::profile::warn(format!("Could not save update preferences: {e}"));
        }
        self.setup.redraw();
    }

    pub(super) fn scheduled_updates(&mut self, el: &ActiveEventLoop) {
        if self.smoke || cfg!(feature = "benchmark") || self.checking_release.is_some() {
            return;
        }
        let Some(profile) = &self.profile else {
            return;
        };
        let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
            return;
        };
        let schedule = &mut self.setup.updates;
        let Some(delay) = schedule.delay(now.as_secs()) else {
            return;
        };
        if !delay.is_zero() {
            let next = Instant::now() + delay;
            if !matches!(el.control_flow(),ControlFlow::WaitUntil(t) if t<=next) {
                el.set_control_flow(ControlFlow::WaitUntil(next));
            }
            return;
        }
        // Record failures too, so offline launches never turn into a retry loop.
        schedule.last_attempt = now.as_secs();
        if let Err(error) = schedule.save(&profile.dir) {
            eprintln!("Could not record update check: {error}");
            return;
        }
        self.start_check(Check::Automatic);
    }

    pub(super) fn release_result(&mut self, result: Result<Option<Version>, String>) {
        if self.checking_release.take() == Some(Check::Automatic) {
            let Ok(Some(version)) = &result else {
                return;
            };
            let schedule = &mut self.setup.updates;
            if !matches!(
                schedule.frequency,
                Some(Frequency::Daily | Frequency::Weekly | Frequency::Monthly)
            ) || !schedule.announce(version)
            {
                return;
            }
            if let Some(profile) = &self.profile
                && let Err(error) = schedule.save(&profile.dir)
            {
                eprintln!("Could not save update notification: {error}");
            }
        }
        show(result);
    }

    pub(super) fn check_updates(&mut self) {
        self.start_check(Check::Manual);
    }

    fn start_check(&mut self, check: Check) {
        if self.checking_release.replace(check).is_some() {
            return;
        }
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let _ = proxy.send_event(Message::Release(latest(API)));
        });
    }
}

fn show(result: Result<Option<Version>, String>) {
    let dialog = MessageDialog::new().set_title("YarixAmp Updates");
    match result {
        Ok(Some(version)) if newer(&version) => {
            if dialog.set_description(format!(
                "YarixAmp {version} is available. You have {CURRENT}.\n\nOpen GitHub Releases to download the update?"
            )).set_buttons(MessageButtons::YesNo).show() == MessageDialogResult::Yes {
                crate::open_browser(RELEASES);
            }
        }
        Ok(None) => {
            dialog.set_description("The latest release has no download for this operating system and processor yet.").show();
        }
        Ok(Some(_)) => {
            dialog.set_description(format!("You have YarixAmp {CURRENT}. No newer stable release is available.")).show();
        }
        Err(error) => {
            dialog.set_level(rfd::MessageLevel::Warning).set_description(error).show();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use download::serve;

    #[test]
    fn update_schedule_persists_consent_attempts_and_notifications() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut schedule = Schedule::read(dir);
        assert!(schedule.frequency.is_none());
        assert_eq!(schedule.delay(1), None);
        schedule.frequency = Some(Frequency::Off);
        schedule.save(dir).unwrap();
        let mut schedule = Schedule::read(dir);
        assert!(schedule.frequency == Some(Frequency::Off));
        assert_eq!(schedule.delay(1), None);
        schedule.frequency = Some(Frequency::Weekly);
        assert_eq!(schedule.delay(1), Some(Duration::ZERO));
        schedule.last_attempt = 100;
        let newer = Version::new(999, 0, 0);
        assert!(!schedule.announce(&Version::parse(CURRENT).unwrap()));
        assert!(schedule.announce(&newer));
        schedule.save(dir).unwrap();
        let mut schedule = Schedule::read(dir);
        assert!(!schedule.announce(&newer));
        assert!(schedule.announce(&Version::new(999, 0, 1)));
        for (freq, days) in [
            (Frequency::Daily, 1),
            (Frequency::Weekly, 7),
            (Frequency::Monthly, 30),
        ] {
            schedule.frequency = Some(freq);
            let due = 100 + days * 86400;
            assert_eq!(schedule.delay(due - 1), Some(Duration::from_secs(1)));
            assert_eq!(schedule.delay(due), Some(Duration::ZERO));
            assert_eq!(schedule.delay(50), Some(Duration::ZERO));
        }
        std::fs::write(dir.join(FILE), b"broken").unwrap();
        assert_eq!(Schedule::read(dir).delay(u64::MAX), None);
    }

    #[test]
    fn downloads_must_match_platform_version_and_upload_state() {
        let v = Version::new(1, 2, 3);
        let withdrawn = [Asset {
            name: format!("YarixAmp-{v}-Windows-x86_64.notices.txt"),
            state: "uploaded".into(),
            size: 42,
        }];
        assert!(!available(&withdrawn, &v, "windows", "x86_64"));
        for (os, arch, suffix) in [
            ("macos", "aarch64", "macOS-arm64.dmg"),
            ("macos", "x86_64", "macOS-x86_64.zip"),
            ("linux", "aarch64", "Linux-aarch64.AppImage"),
            ("linux", "x86_64", "Linux-x86_64.AppImage"),
            ("windows", "x86_64", "Windows-x86_64.msi"),
            ("windows", "x86_64", "Windows-x86_64.exe"),
        ] {
            let mut assets = [Asset {
                name: format!("YarixAmp-{v}-{suffix}"),
                state: "uploaded".into(),
                size: 1,
            }];
            assert!(available(&assets, &v, os, arch));
            assert!(!available(
                &assets,
                &v,
                os,
                if arch == "aarch64" {
                    "x86_64"
                } else {
                    "aarch64"
                }
            ));
            assert!(!available(&assets, &Version::new(1, 2, 4), os, arch));
            assets[0].state = "starter".into();
            assert!(!available(&assets, &v, os, arch));
            assets[0].state = "uploaded".into();
            assets[0].size = 0;
            assert!(!available(&assets, &v, os, arch));
        }
    }

    #[test]
    fn check_stable_release_on_loopback() {
        let check = |tag, draft, prerelease| {
            let assets: Vec<_> = [
                "Windows-x86_64.msi",
                "Linux-x86_64.AppImage",
                "Linux-aarch64.AppImage",
                "macOS-arm64.zip",
                "macOS-x86_64.dmg",
            ]
            .into_iter()
            .map(|suffix| {
                serde_json::json!({
                    "name": format!("YarixAmp-1.10.0-{suffix}"),
                    "state": "uploaded",
                    "size": 1
                })
            })
            .collect();
            let body = serde_json::json!({"tag_name":tag, "draft":draft, "prerelease":prerelease, "assets":assets});
            latest(&serve("200 OK", body.to_string().as_bytes()))
        };
        let release = check("v1.10.0", false, false).unwrap().unwrap();
        assert!(release > Version::new(1, 9, 0));
        assert!(release > Version::parse("1.10.0-rc.1").unwrap());
        assert_eq!(Some(release), check("1.10.0", false, false).unwrap());
        assert_eq!(check("v999.0.0", false, false).unwrap(), None);
        assert!(check("v2.0.0", true, false).is_err());
        assert!(check("v2.0.0", false, true).is_err());
        assert!(check("v2.0.0-beta", false, false).is_err());
        assert!(check("https://example.invalid", false, false).is_err());
        assert!(latest(&serve("404 Not Found", b"{}")).is_err());
    }
}
