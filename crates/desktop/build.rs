fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/studio.m");
        println!("cargo:rerun-if-changed=src/macos.m");
        println!("cargo:rerun-if-changed=src/file_info.m");
        println!("cargo:rerun-if-changed=src/video.m");
        println!("cargo:rerun-if-changed=src/movie_view.m");
        println!("cargo:rerun-if-changed=../core/include/yarixamp.h");
        println!("cargo:rerun-if-changed=src/cd.m");
        println!("cargo:rerun-if-changed=src/servers.m");
        println!("cargo:rerun-if-changed=src/file_types.m");
        println!("cargo:rerun-if-changed=src/preferences.m");
        cc::Build::new()
            .file("src/macos.m")
            .file("src/studio.m")
            .file("src/cd.m")
            .file("src/file_types.m")
            .file("src/preferences.m")
            .file("src/servers.m")
            .file("src/file_info.m")
            .file("src/video.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .compile("desktop_mac");
        for framework in [
            "AppKit",
            "OpenGL",
            "ServiceManagement",
            "UniformTypeIdentifiers",
            "ImageIO",
            "MediaPlayer",
            "Carbon",
            "AVFoundation",
            "CoreMedia",
            "QuartzCore",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
}
