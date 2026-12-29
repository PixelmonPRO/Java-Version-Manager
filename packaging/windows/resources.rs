//! Windows Explorer metadata shared by both executables.
fn main() -> Result<(), embed_resource::CompilationResult> {
    const RESOURCE: &str = "../../packaging/windows/manager.rc";
    println!("cargo:rerun-if-changed={RESOURCE}");
    println!("cargo:rerun-if-changed=../app/assets/java-manager.ico");
    let flags = if env!("CARGO_PKG_VERSION_PRE").is_empty() {
        0
    } else {
        2
    };
    let defines = [
        format!("JVM_CLI={}", u8::from(env!("CARGO_PKG_NAME") == "set-java")),
        concat!("JVM_MAJOR=", env!("CARGO_PKG_VERSION_MAJOR")).to_owned(),
        concat!("JVM_MINOR=", env!("CARGO_PKG_VERSION_MINOR")).to_owned(),
        concat!("JVM_PATCH=", env!("CARGO_PKG_VERSION_PATCH")).to_owned(),
        concat!("JVM_VERSION=", env!("CARGO_PKG_VERSION")).to_owned(),
        format!("JVM_FLAGS={flags}"),
    ];
    embed_resource::compile(RESOURCE, &defines).manifest_required()
}
