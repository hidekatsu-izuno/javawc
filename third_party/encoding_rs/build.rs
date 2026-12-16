#[allow(dead_code)]
#[path = "src/single_byte_data.rs"]
mod data;
#[path = "build/single_byte.rs"]
mod single_byte;
#[path = "build/double_byte.rs"]
mod packed;

fn main() {
    println!("cargo:rerun-if-changed=data/double-byte.tsv");
    packed::generate();
    single_byte::generate();
    println!("cargo::rustc-check-cfg=cfg(slow_mm_packus_epi16)");
    if rustversion::cfg!(all(since(1.96), before(1.99))) {
        println!("cargo:rustc-cfg=slow_mm_packus_epi16");
    }
}
