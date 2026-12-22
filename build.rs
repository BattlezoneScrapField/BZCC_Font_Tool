//! Puts the icon, the manifest and the version into the program.

fn main() {
    println!("cargo::rerun-if-changed=assets");
    let version = env!("CARGO_PKG_VERSION");
    let numbers = version.split(['.', '-']).take(3).collect::<Vec<_>>().join(",");
    let macros = [format!("VER_NUMBERS={numbers},0"), format!("VER_TEXT=\"{version}\"")];
    embed_resource::compile("assets/app.rc", &macros).manifest_required().unwrap();
}
