fn main() {
    #[cfg(windows)]
    {
        // Como dependência (por exemplo, no app Tauri), os recursos seriam
        // duplicados com o manifesto gerado pelo bundler. Só o pacote principal
        // (o binário da CLI) recebe o ícone e os metadados daqui.
        if std::env::var_os("CARGO_PRIMARY_PACKAGE").is_none() {
            return;
        }
        let mut res = winres::WindowsResource::new();
        res.set_icon("src-tauri/icons/icon.ico");
        res.set("ProductName", "KINDRED");
        res.set(
            "FileDescription",
            "KINDRED - companion local para League of Legends",
        );
        res.set("LegalCopyright", "MIT");
        if let Err(error) = res.compile() {
            panic!("falha ao incorporar o ícone do executável: {error}");
        }
    }
}
