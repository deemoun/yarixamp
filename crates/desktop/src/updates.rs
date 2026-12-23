//! Manual release lookup. Never open URLs supplied by a release.
use crate::{App, Message, download};
use rfd::{MessageButtons, MessageDialog, MessageDialogResult};
use semver::Version;

const API: &str = "https://api.github.com/repos/deemoun/yarixamp/releases/latest";
const RELEASES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");
const CURRENT: &str = env!("CARGO_PKG_VERSION");

fn latest(url: &str) -> Result<Version, String> {
    #[derive(serde::Deserialize)]
    struct Release {
        tag_name: String,
        draft: bool,
        prerelease: bool,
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
        return Ok(version);
    }
    Err("GitHub returned an unexpected release tag.".into())
}

impl App {
    pub(super) fn check_updates(&mut self) {
        if self.checking_release {
            return;
        }
        self.checking_release = true;
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let _ = proxy.send_event(Message::Release(latest(API)));
        });
    }
}

pub fn show(result: Result<Version, String>) {
    let dialog = MessageDialog::new().set_title("YarixAmp Updates");
    match result {
        Ok(version) if version > Version::parse(CURRENT).expect("Cargo package version") => {
            if dialog.set_description(format!(
                "YarixAmp {version} is available. You have {CURRENT}.\n\nOpen GitHub Releases to download the update?"
            )).set_buttons(MessageButtons::YesNo).show() == MessageDialogResult::Yes {
                crate::open_browser(RELEASES);
            }
        }
        Ok(_) => {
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
    fn check_stable_release_on_loopback() {
        let check = |tag, draft, prerelease| {
            let body = serde_json::json!({"tag_name":tag, "draft":draft, "prerelease":prerelease});
            latest(&serve("200 OK", body.to_string().as_bytes()))
        };
        let release = check("v1.10.0", false, false).unwrap();
        assert!(release > Version::new(1, 9, 0));
        assert!(release > Version::parse("1.10.0-rc.1").unwrap());
        assert_eq!(release, check("1.10.0", false, false).unwrap());
        assert!(check("v2.0.0", true, false).is_err());
        assert!(check("v2.0.0", false, true).is_err());
        assert!(check("v2.0.0-beta", false, false).is_err());
        assert!(check("https://example.invalid", false, false).is_err());
        assert!(latest(&serve("404 Not Found", b"{}")).is_err());
    }
}
