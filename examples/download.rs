#[cfg(windows)]
fn main() {
    use easystt::{catalog, download};
    let files = catalog::required(&[catalog::TRIO.to_owned()], true, true);
    let dir = std::path::Path::new("target/checks/winhttp");
    let stop = std::sync::atomic::AtomicBool::new(false);
    let mut prev = String::new();
    let ok = download::install(dir, files, &stop, |done, _, name| {
        if name != prev {
            println!("{done}: {name}");
            prev = name.to_owned()
        }
    })
    .unwrap();
    assert!(ok);
}
#[cfg(not(windows))]
fn main() {}
