fn main() {
    let icon = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/logo/zenlid.res");
    println!("cargo::rerun-if-changed={icon}");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo::rustc-link-arg-bins={icon}");
    }
}
