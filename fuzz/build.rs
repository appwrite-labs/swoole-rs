// The extension supplies these two native definitions when it links corebase.
// Standalone sanitizer builds also retain the core initialization code.
#[path = "../crates/corebase/platform.rs"]
mod platform;

fn main() {
    let mut build = cc::Build::new();
    build.cpp(true).std("c++17");
    if let Some(include) = std::env::var_os("DEP_OPENSSL_INCLUDE") {
        build.include(include);
    }
    for dir in ["corebase", "include", "locks", "tls", "utilities"] {
        let path = format!("../native/{dir}");
        println!("cargo::rerun-if-changed={path}");
        build.include(path);
    }
    for name in platform::defines(&std::env::var("CARGO_CFG_TARGET_OS").unwrap()) {
        build.define(name, None);
    }
    println!("cargo::rerun-if-changed=../crates/corebase/platform.rs");
    // corebase references the symbols later on the link line. Link the object
    // directly so a single-pass linker cannot skip it as an unused archive.
    build.file("../native/corebase/switches.cc");
    for object in build.compile_intermediates() {
        println!("cargo::rustc-link-arg={}", object.display());
    }
}
