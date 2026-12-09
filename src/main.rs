fn main() {
    let dir = std::path::PathBuf::from("data");
    let _ = std::fs::create_dir_all(&dir);
    dartscheme::run(dir);
}
