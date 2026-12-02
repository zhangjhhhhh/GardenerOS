fn main() {
    // Cargo does not track the contents of files passed directly to the linker.
    println!("cargo:rerun-if-changed=src/linker.ld");
}
