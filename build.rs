fn main() {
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
