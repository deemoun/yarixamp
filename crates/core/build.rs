use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=YARIXAMP_TEST_CODECS");
    println!("cargo:rustc-check-cfg=cfg(movie_codecs)");
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    if env::var_os("CARGO_FEATURE_LOCAL_PLAYBACK").is_some() {
        if os == "macos" {
            println!("cargo:rerun-if-changed=src/playback/output/macos.c");
            cc::Build::new()
                .file("src/playback/output/macos.c")
                .compile("output_rate");
            println!("cargo:rustc-link-lib=framework=CoreAudio");
            println!("cargo:rustc-link-lib=framework=CoreFoundation");
        } else if os == "windows" {
            println!("cargo:rerun-if-changed=src/playback/output/windows.cpp");
            cc::Build::new()
                .cpp(true)
                .std("c++17")
                .file("src/playback/output/windows.cpp")
                .compile("direct_output");
            for lib in ["ole32", "advapi32", "user32"] {
                println!("cargo:rustc-link-lib={lib}");
            }
        }
    }
    if os == "android" && env::var_os("CARGO_FEATURE_RADIO").is_some() {
        println!("cargo:rerun-if-changed=src/playback/android_aac.c");
        cc::Build::new()
            .file("src/playback/android_aac.c")
            .compile("android_aac");
        println!("cargo:rustc-link-lib=mediandk");
    }
    if os == "macos" && env::var_os("CARGO_FEATURE_PLAYBACK").is_some() {
        println!("cargo:rerun-if-changed=src/live/aac.c");
        println!("cargo:rustc-link-lib=framework=AudioToolbox");
        cc::Build::new().file("src/live/aac.c").compile("radio_aac");
    }
    if env::var_os("CARGO_FEATURE_LOCAL_PLAYBACK").is_none()
        || !(matches!(os.as_str(), "windows" | "linux")
            || (os == "macos" && env::var_os("YARIXAMP_TEST_CODECS").is_some()))
    {
        return;
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../build/video-codecs");
    let script = if os == "windows" {
        "scripts/build_video_codecs.bat"
    } else {
        "scripts/build_video_codecs.sh"
    };
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let stamp = root.join("complete");
    let policy = workspace.join("scripts/video-codecs.txt");
    println!("cargo:rerun-if-changed={}", policy.display());
    let reviewed = std::fs::read(policy).expect("Missing codec allowlist");
    let current = || {
        stamp.is_file() && std::fs::read(root.join("video-codecs.txt")).is_ok_and(|v| v == reviewed)
    };
    if !current() && env::var("HOST") == env::var("TARGET") {
        let result = std::process::Command::new(workspace.join(script))
            .current_dir(&workspace)
            .status()
            .expect("Cannot start the local codec build");
        assert!(
            result.success(),
            "Local codec build failed. See build/video-codecs"
        );
    }
    assert!(current(), "Run {script} for the target first");
    println!("cargo:rerun-if-changed={}", stamp.display());
    println!("cargo:rustc-cfg=movie_codecs");
    println!("cargo:rerun-if-changed=src/video/reader.c");
    println!("cargo:rerun-if-changed={}/config.h", root.display());
    let mut reader = cc::Build::new();
    reader.file("src/video/reader.c").include(&root).std("c17");
    println!("cargo:rerun-if-changed=src/video/system.h");
    if os == "linux" {
        println!("cargo:rerun-if-changed=src/video/gstreamer.c");
        for key in [
            "PKG_CONFIG_PATH",
            "PKG_CONFIG_LIBDIR",
            "PKG_CONFIG_SYSROOT_DIR",
        ] {
            println!("cargo:rerun-if-env-changed={key}");
        }
        let flags = std::process::Command::new("pkg-config")
            .args(["--cflags", "gstreamer-app-1.0"])
            .output()
            .expect("Missing pkg-config");
        assert!(
            flags.status.success(),
            "pkg-config could not resolve gstreamer-app-1.0. On Debian/Ubuntu install libgstreamer-plugins-base1.0-dev.\n{}",
            String::from_utf8_lossy(&flags.stderr)
        );
        for flag in String::from_utf8(flags.stdout).unwrap().split_whitespace() {
            reader.flag(flag);
        }
        reader
            .define("SYSTEM_MEDIA", None)
            .file("src/video/gstreamer.c");
        println!("cargo:rustc-link-lib=dl");
    }
    if os == "windows" {
        reader.define("SYSTEM_MEDIA", None);
    }
    reader.compile("movie_reader");
    if os == "windows" {
        println!("cargo:rerun-if-changed=src/video/media_foundation.cpp");
        cc::Build::new()
            .cpp(true)
            .std("c++17")
            .file("src/video/media_foundation.cpp")
            .compile("media_foundation");
        for lib in ["mfuuid", "ole32", "uuid"] {
            println!("cargo:rustc-link-lib={lib}");
        }
    }
    for lib in ["avformat", "avcodec", "swscale", "swresample", "avutil"] {
        println!("cargo:rustc-link-search=native={}/lib{lib}", root.display());
        println!("cargo:rustc-link-lib=static={lib}");
    }
    if os == "macos" {
        for lib in ["CoreFoundation", "CoreVideo", "CoreMedia"] {
            println!("cargo:rustc-link-lib=framework={lib}");
        }
    }
    if os == "windows" {
        println!("cargo:rustc-link-lib=bcrypt");
    }
}
