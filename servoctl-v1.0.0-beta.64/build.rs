//! On Windows the program carries its icon and its name and version, as Explorer and the
//! taskbar show them. Nothing is done for any other system.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/icon.ico")
        .set("ProductName", "servoctl")
        .set(
            "FileDescription",
            "servoctl: controller for Feetech STS servo arms",
        )
        .set("LegalCopyright", "MIT licence");
    // Built on Linux for Windows, the resource compiler is MinGW's, named for the processor
    // the program is for (whatever else the target is called: the Windows 7 targets too).
    if !cfg!(windows) {
        let prefix = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
            Ok("x86") => Some("i686-w64-mingw32-"),
            Ok("x86_64") => Some("x86_64-w64-mingw32-"),
            _ => None,
        };
        if let Some(prefix) = prefix {
            resource
                .set_windres_path(&format!("{prefix}windres"))
                .set_ar_path(&format!("{prefix}ar"));
        }
    }
    // A machine without a resource compiler still builds the program: it only lacks its icon.
    if let Err(why) = resource.compile() {
        println!("cargo:warning=the program's icon was not put in: {why}");
    }
}
