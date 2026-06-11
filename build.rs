// build.rs — standard Hotaru build script (do not edit)
// Copies templates/ and programfiles/ next to the binary so the server
// can find them at runtime. Also generates src/resource.rs.
fn main() {
    println!("cargo:rerun-if-changed=templates/");
    println!("cargo:rerun-if-changed=programfiles/");
}
