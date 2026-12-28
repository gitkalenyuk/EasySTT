fn main() {
    let target = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    if matches!(target.as_str(), "macos" | "linux") {
        println!("cargo:rerun-if-changed=native");
        let mut build = cc::Build::new();
        build
            .include("native")
            .file("native/http.c")
            .flag("-Wno-unused-parameter")
            .flag_if_supported("-std=gnu11");
        if target == "linux" {
            let config = std::process::Command::new("pkg-config")
                .args([
                    "--cflags",
                    "--libs",
                    "gtk+-3.0",
                    "x11",
                    "xtst",
                    "libsecret-1",
                    "libcurl",
                    "ayatana-appindicator3-0.1",
                    "atspi-2",
                    "gtk-layer-shell-0",
                ])
                .output()
                .expect("pkg-config is required on Linux");
            assert!(
                config.status.success(),
                "{}",
                String::from_utf8_lossy(&config.stderr)
            );
            for arg in String::from_utf8(config.stdout).unwrap().split_whitespace() {
                if let Some(name) = arg.strip_prefix("-l") {
                    println!("cargo:rustc-link-lib={name}");
                } else if let Some(path) = arg.strip_prefix("-L") {
                    println!("cargo:rustc-link-search=native={path}");
                } else {
                    build.flag(arg);
                }
            }
            build
                .file("native/linux.c")
                .file("native/shortcuts.c")
                .file("native/text-x11.c")
                .flag("-Wno-deprecated-declarations");
            build.compile("easy_host");
        } else {
            build.compile("easy_http");
            cc::Build::new()
                .include("native")
                .flag("-Wno-unused-parameter")
                .file("native/macos.m")
                .flag("-fobjc-arc")
                .flag("-fblocks")
                .flag("-Wno-deprecated-declarations")
                .compile("easy_host");
            for name in [
                "Cocoa",
                "Carbon",
                "ApplicationServices",
                "AVFoundation",
                "Security",
                "QuartzCore",
            ] {
                println!("cargo:rustc-link-lib=framework={name}");
            }
            println!("cargo:rustc-link-lib=curl");
            println!("cargo:rustc-link-lib=objc");
        }
    }
    println!("cargo:rerun-if-changed=assets/EasySTT.ico");
    println!("cargo:rerun-if-changed=assets/windows.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/EasySTT.ico")
            .set("ProductName", "EasySTT")
            .set("FileDescription", "EasySTT — Local voice typing")
            .set("OriginalFilename", "EasySTT.exe")
            .set("InternalName", "EasySTT")
            .set("LegalCopyright", "EasySTT contributors · GPL-3.0-or-later")
            .set_manifest_file("assets/windows.manifest")
            .compile()
            .expect("Windows resource compiler");
    }
}
