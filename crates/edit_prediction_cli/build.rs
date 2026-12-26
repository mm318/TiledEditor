fn main() {
    println!("cargo:rerun-if-changed=../codecraft/Cargo.toml");
    let cargo_toml = std::fs::read_to_string("../codecraft/Cargo.toml")
        .expect("Failed to read crates/codecraft/Cargo.toml");
    let version = cargo_toml
        .lines()
        .find(|line| line.starts_with("version = "))
        .expect("Version not found in crates/codecraft/Cargo.toml")
        .split('=')
        .nth(1)
        .expect("Invalid version format")
        .trim()
        .trim_matches('"');
    println!("cargo:rustc-env=CODECRAFT_PKG_VERSION={}", version);
}
