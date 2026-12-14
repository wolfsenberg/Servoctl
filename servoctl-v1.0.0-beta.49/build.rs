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
    // A machine without a resource compiler still builds the program: it only lacks its icon.
    if let Err(why) = resource.compile() {
        println!("cargo:warning=the program's icon was not put in: {why}");
    }
}
