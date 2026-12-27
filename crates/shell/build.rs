//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/styled.ico").set_manifest_file("res/styled.manifest").set("ProductName", "Styled").set("FileDescription", "Styled")
        .set("CompanyName", "Masum")
        .set("LegalCopyright", "© 2026 Masum. Based on Smooth, © 2026 Smooth contributors. GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
