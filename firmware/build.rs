fn main() {
    if !std::path::Path::new("cfg.toml").exists() {
        panic!("firmware/cfg.toml is missing: copy cfg.toml.example to cfg.toml and fill it in");
    }
    println!("cargo:rerun-if-changed=cfg.toml");
    embuild::espidf::sysenv::output();
}
