//! Verificação no estilo `strings`: o binário não pode conter marcadores de
//! segredos que o produto jamais deve incorporar.

use std::fs;

fn ascii_strings(bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = Vec::new();
    for &byte in bytes {
        if (0x20..=0x7e).contains(&byte) {
            current.push(byte);
        } else {
            if current.len() >= 4 {
                if let Ok(text) = std::str::from_utf8(&current) {
                    out.push(text.to_owned());
                }
            }
            current.clear();
        }
    }
    if current.len() >= 4 {
        if let Ok(text) = std::str::from_utf8(&current) {
            out.push(text.to_owned());
        }
    }
    out
}

fn utf16le_strings(bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = Vec::new();
    for pair in bytes.chunks_exact(2) {
        let code = u16::from_le_bytes([pair[0], pair[1]]);
        if (0x20..=0x7e).contains(&code) {
            current.push(code as u8);
        } else {
            if current.len() >= 4 {
                if let Ok(text) = std::str::from_utf8(&current) {
                    out.push(text.to_owned());
                }
            }
            current.clear();
        }
    }
    if current.len() >= 4 {
        if let Ok(text) = std::str::from_utf8(&current) {
            out.push(text.to_owned());
        }
    }
    out
}

#[test]
fn binary_has_no_secret_markers() {
    let bytes = fs::read(env!("CARGO_BIN_EXE_riftvault")).expect("binário do CLI");
    let mut strings = ascii_strings(&bytes);
    strings.extend(utf16le_strings(&bytes));

    let forbidden = [
        "mucJwtDto",
        "remoting-auth-token",
        "tdid",
        "MASTER_PASSWORD",
        "test-master-edit",
        "test-account-edit",
        "correct horse battery staple",
        "hunter2",
    ];
    for marker in forbidden {
        assert!(
            !strings.iter().any(|value| value == marker),
            "marcador de segredo encontrado no binário: {marker}"
        );
    }

    assert!(
        strings.iter().any(|value| value.contains("RiftVault")),
        "a extração de strings não encontrou o nome do produto; teste inválido"
    );
}
