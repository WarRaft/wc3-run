fn main() {
    // Game.dll's functions matched byte for byte (matching/src), built for
    // the host: the Rust replacements are checked against them
    // (tests/matching.rs).
    println!("cargo:rerun-if-changed=matching/src");
    cc::Build::new().cpp(true).file("matching/src/host.cpp").flag_if_supported("-w").compile("matched");
    // The guest (Game.dll, 32-bit) needs the low 4 GB. macOS gives a
    // 64-bit program a 4 GB __PAGEZERO there; shrink it and put the
    // image above 4 GB (as Wine does).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-pagezero_size,0x1000");
        println!("cargo:rustc-link-arg=-Wl,-image_base,0x200000000");
        println!("cargo:rustc-link-arg=-Wl,-no_pie");
    }
    stack();
}

/// The main thread's stack, where the game runs: 64 MB (the guest's calls
/// through replaced functions nest on it, a host frame each: a replay's
/// deep frees went past 8 MB). macOS and Windows by the program's header;
/// Linux by the limit (`wc3_run::os::big_stack`).
fn stack() {
    match (std::env::var("CARGO_CFG_TARGET_OS").as_deref(), std::env::var("CARGO_CFG_TARGET_ENV").as_deref()) {
        (Ok("macos"), _) => println!("cargo:rustc-link-arg-bins=-Wl,-stack_size,0x4000000"),
        (Ok("windows"), Ok("msvc")) => println!("cargo:rustc-link-arg-bins=/STACK:67108864"),
        (Ok("windows"), _) => println!("cargo:rustc-link-arg-bins=-Wl,--stack,67108864"),
        _ => {}
    }
}
