fn main() {
    if let Err(error) = riftvault::cli::run() {
        eprintln!("erro: {error}");
        std::process::exit(1);
    }
}
