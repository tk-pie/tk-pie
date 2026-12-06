//! Embed keyboard layer config at compile-time.

use std::fs::File;
use std::io::Write;
use std::{env, fs};

use tk_pie::layer::Layer;

fn main() {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    if target_os != "none" {
        return; // Only run build script for embedded targets
    }

    println!("cargo:rustc-link-arg-bins=-Tlinkall.x");

    serialize_layout("./left.layers.ron", "./src/left.layers.pc");
    serialize_layout("./right.layers.ron", "./src/right.layers.pc");
}

fn serialize_layout(ron_path: &str, postcard_path: &str) {
    println!("cargo:rerun-if-changed={ron_path}");
    println!("cargo:rerun-if-changed={postcard_path}");

    let layers = fs::read_to_string(ron_path).expect("Failed to read .ron");
    let layers: Vec<Vec<Layer>> = ron::from_str(&layers).expect("Failed to deserialize .ron");

    let serialized = postcard::to_stdvec(&layers).expect("Failed to serialize layers");

    File::create(postcard_path)
        .expect("Failed to create .pc")
        .write_all(&serialized)
        .expect("Failed to write .pc");
}
