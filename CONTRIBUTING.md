# Contribuindo — KINDRED

Obrigado pelo interesse. Este projeto é um app desktop Tauri 2 para Windows 10/11 x64, com núcleo Rust e interface HTML/CSS/ESM sem bundler.

Antes de contribuir, leia [README.md](README.md), [SECURITY.md](SECURITY.md) e [THREAT_MODEL.md](THREAT_MODEL.md). **Não descreva uma função como pronta sem ter compilado/testado o caminho real.** São bem-vindas correções de documentação, testes e bugs; mudanças de segurança precisam de justificativa e teste.

## Requisitos

- Windows 10 22H2 ou 11, x64.
- Rust stable com toolchain `x86_64-pc-windows-msvc`.
- Visual Studio Build Tools com “Desenvolvimento para desktop com C++” e Windows SDK.
- Node.js 20+ (apenas para `node --check` e CLI opcional do Tauri).
- WebView2 Runtime (presente no Windows atualizado).
- NSIS é baixado/gerenciado pelo Tauri ao gerar o instalador; não é preciso instalar Inno Setup.

Com o MSVC carregado:

```powershell
& "C:\Program Files (x86)\Microsoft Visual Studio\2019\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
```

## Build e testes

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
node --check ui/app.js

# Shell Tauri
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
cargo build --manifest-path src-tauri/Cargo.toml

# Release completo (testes + ZIP + instalador + hashes)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-release.ps1
```

O app de desenvolvimento usa `src-tauri/target/debug/riftvault-desktop.exe`. A UI é embutida no binário no build; **editar `ui/` exige rebuild e reiniciar o app** — recarregar a página não troca o CSS embutido.

## Estrutura

| Caminho | Conteúdo |
|---|---|
| `src/` | Núcleo: armazenamento local, modelo, LCU, automação, login, transferência, CLI |
| `src-tauri/` | Janela Tauri, comandos IPC, configuração e CSP |
| `ui/` | HTML/CSS/ESM da interface, sem framework e sem bundler |
| `assets/` | Marca e ícones |
| `scripts/` | Build/verificação de release |
| `docs/` | Design, funcionalidades e screenshot |
| `tests/` | Integração, incluindo ausência de marcadores de segredo no binário |

## Regras de código

- Não introduza telemetria, CDN, fonte remota, auto-update ou analytics. A única chamada externa permitida é a checagem de releases em `api.github.com`, pelo backend Rust, sem dados da conta; a LCU continua restrita a `127.0.0.1`.
- Não logue senhas, tokens, lockfile, PUUID, Riot ID completo ou conteúdo do armazenamento local.
- A senha só cruza o IPC para autenticar/criar/editar; nunca volte a senha ao frontend depois de gravada.
- Todo valor controlado pelo usuário injetado em `innerHTML` passa por `esc()`; erros de modal usam `textContent`.
- Mantenha a CSP restritiva; não adicione script inline.
- Não altere o identificador do bundle nem crie um segundo atalho na área de trabalho.
- Não apresente itens não possuídos como aplicados: mostre o erro da LCU.
- Preserve a semântica de “desconhecido/desatualizado”; não substitua campo ausente por zero.

## Fluxo de PR

1. Descreva o problema e o comportamento esperado.
2. Inclua teste quando a mudança for de lógica (Rust) ou um passo manual reproduzível para UI.
3. Rode os gates acima e cole a saída relevante.
4. Se não conseguiu rodar algo por falta de ambiente (sem MSVC, LCU, Riot), diga isso; não escreva “testado” sem ter executado.
5. Mudanças de segurança, login ou escrita cosmética exigem revisão extra.

## Áreas abertas

- Testes reais de RSO, captcha/2FA e DPI 150%/200%.
- Catálogo visual de crest/emblema (a seleção atual preserva o crest existente).
- Mais testes de UI Tauri e de escrita cosmética com itens não possuídos.
- Melhorias de acessibilidade e virtualização.
- CI de release com assinatura Authenticode (hoje ausente).

Não abra PR com credenciais reais, dados reais de conta, screenshots com Riot ID completo ou tokens de lockfile.
