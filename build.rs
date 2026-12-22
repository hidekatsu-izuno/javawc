#[path = "build/character_data.rs"]
mod character_data;

fn main() {
    for codec in encoding_rs::java::double_byte::CODECS.iter() {
        codec.verify();
    }
    for codec in encoding_rs::java::host::CODECS.iter() {
        codec.verify();
    }
    encoding_rs::java::iso2022::verify();
    character_data::generate();
    println!("cargo:rustc-check-cfg=cfg(javawc_openssl3)");
    println!("cargo:rustc-check-cfg=cfg(javawc_image)");
    println!("cargo:rustc-check-cfg=cfg(javawc_desktop)");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build/character_data.rs");
    println!("cargo:rerun-if-changed=build/break_rules.rs");
    println!("cargo:rerun-if-env-changed=DEP_OPENSSL_VERSION_NUMBER");
    let version = std::env::var("DEP_OPENSSL_VERSION_NUMBER")
        .ok()
        .and_then(|value| u64::from_str_radix(&value, 16).ok());
    if version.is_some_and(|version| version >= 0x3000_0000) {
        println!("cargo:rustc-cfg=javawc_openssl3");
    }
}
