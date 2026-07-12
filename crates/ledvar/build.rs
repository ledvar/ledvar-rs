//! Build script: embed the Windows executable icon. On non-Windows hosts this is a no-op, so the
//! Linux/macOS builds are unaffected. Only relevant when building the `.exe` (done natively on the
//! Windows runner in the release workflow).
fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app-icon.ico");
        if let Err(e) = res.compile() {
            // Cosmetic — never fail the build over the icon.
            println!("cargo:warning=could not embed the Windows icon: {e}");
        }
    }
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
}
