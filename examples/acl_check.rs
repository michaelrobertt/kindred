use std::io::Write;

fn main() {
    let path = std::env::temp_dir().join("riftvault-acl-check.txt");
    let mut f = std::fs::File::create(&path).unwrap();
    f.write_all(b"sem segredos").unwrap();
    drop(f);
    riftvault::platform::restrict_file(&path).unwrap();
    println!("{}", path.display());
}
