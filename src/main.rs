#![cfg_attr(windows, windows_subsystem = "windows")]

mod desktop;
#[cfg(windows)]
fn main() {
    if let Err(error) = desktop::run() {
        use easystt::win::wide;
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                wide(&error).as_ptr(),
                wide("EasySTT").as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}
#[cfg(unix)]
fn main() {
    if let Err(error) = desktop::run() {
        eprintln!("EasySTT · {error}");
        std::process::exit(1);
    }
}
