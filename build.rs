fn main() {
    // 把生成的 .res（图标资源）直接交给链接器，避免依赖 rc.exe / Windows SDK
    println!("cargo:rerun-if-changed=assets/app.res");
    let res = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/app.res");
    if res.exists() {
        println!("cargo:rustc-link-arg={}", res.display());
    }
}
