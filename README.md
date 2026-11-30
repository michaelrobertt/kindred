# RiftVault

Companion local de League of Legends para Windows 10/11. Reúne sessão ao vivo, elo, campeões, histórico, contas, identidade visual do perfil e ferramentas do cliente em um único app nativo — sem nuvem, sem telemetria e sem plugins no jogo.

![RiftVault](docs/screenshot-dashboard.png)

> **Não afiliado à Riot Games.** League of Legends e Riot Games são marcas da Riot Games, Inc. Automação de cliente pode contrariar os Termos de Serviço; use por sua conta e risco.

## O que o app faz

| Área | Recurso | Fonte |
|---|---|---|
| Visão geral | Cliente conectado, fase atual, Riot ID, nível, Solo/Duo e Flex com LP e W/L | LCU local |
| Campeões | Coleção, maestria e skins; busca e filtros | LCU local |
| Partidas | Histórico recente com campeão, modo, resultado e KDA | LCU local |
| Identidade | Troca visual de ícone, fundo de perfil e banner; campeão e skin escolhidos por imagem | LCU local + assets locais |
| Contas | Cofre cifrado com Riot ID, servidor, nível, elo, notas, tags e proveniência | Local |
| Login | Preenchimento do Riot Client com verificação de foco, fallback por scancode e atalho de pânico | RSO local / UI |
| Ferramentas | Abrir Riot/League, aceitar partida, status, troca de conta e cópia de senha | LCU local |
| Dados | Importação/exportação JSON e CSV, backup do cofre | Local |
| CLI | Paridade com as operações do cofre, sync, login, export/import e diagnóstico | `riftvault.exe` |

O cofre é um **módulo** do produto, não o produto inteiro. A interface abre no painel ao vivo e só pede senha mestra se você configurar uma.

## Privacidade e segurança

- **Zero telemetria.** Nenhum evento, crash dump, analytics ou atualização automática.
- **Zero nuvem.** Contas, senhas e dados de jogo ficam no computador. A LCU é acessada apenas em `127.0.0.1`.
- **Criptografia autenticada.** Argon2id para derivação e XChaCha20-Poly1305 para o payload; envelope versionado com salt e nonce aleatórios.
- **Modo sem senha mestra.** A chave aleatória de 32 bytes é protegida pelo DPAPI do usuário Windows. O payload continua cifrado em repouso.
- **Senha mestra opcional.** Pode ser adicionada ou removida depois; a troca re-cifra a chave com Argon2id.
- **Auto-lock e clipboard.** O cofre bloqueia por inatividade; a senha copiada é apagada após o tempo configurado e ao bloquear/fechar, somente se o clipboard ainda contiver o segredo do RiftVault.
- **Sem segredos em logs.** Senhas, lockfile, tokens da LCU e identificadores sensíveis não são registrados.
- **Assets locais.** Ícones, skins e banners são lidos da própria LCU; o webview não baixa imagens da internet.

Detalhes e limites em [SECURITY.md](SECURITY.md), [PRIVACY.md](PRIVACY.md) e [THREAT_MODEL.md](THREAT_MODEL.md).

## Instalação

### Instalador (recomendado)

1. Baixe `RiftVault-Setup-0.1.0.exe` na página de releases.
2. Execute o instalador. Ele instala por usuário em `%LOCALAPPDATA%\Programs\RiftVault`, cria **um** atalho na área de trabalho e um atalho no menu Iniciar, e registra o desinstalador.
3. Abra o RiftVault. O app detecta o Riot Client/League automaticamente.

Requisitos: Windows 10 22H2 ou 11, x64, WebView2 Runtime (incluído no Windows 10/11 atualizado). Os binários usam CRT estático; não é necessário instalar o Visual C++ Redistributable.

### Portátil

Extraia `RiftVault-0.1.0-portable.zip` em qualquer pasta e execute `riftvault-desktop.exe`. O ZIP contém o app desktop, a CLI e a licença. Não há instalador nem atalhos.

### Verificação

Baixe também `SHA256SUMS.txt` e confira:

```powershell
Get-FileHash .\RiftVault-Setup-0.1.0.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```

O hash deve coincidir exatamente. O instalador não é assinado com certificado de code signing.

## Build

Pré-requisitos: Rust 1.85+ com toolchain `x86_64-pc-windows-msvc`, Visual Studio Build Tools com C++, Windows SDK e Inno Setup 6.3+ (somente para o instalador).

```powershell
# testes e lint
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
node --check ui/app.js

# app de desenvolvimento
cargo build --manifest-path src-tauri/Cargo.toml
.\src-tauri\target\debug\riftvault-desktop.exe

# release completo: testes, binários, ZIP portátil, instalador e SHA256
.\scripts\build-release.ps1
.\scripts\verify-release.ps1 -DistPath .\dist -RequireInstaller
```

Saída em `dist/`:

- `RiftVault-0.1.0-portable.zip`
- `RiftVault-Setup-0.1.0.exe`
- `SHA256SUMS.txt`

O script de release usa o target `x86_64-pc-windows-msvc` explicitamente. O build do Tauri embute `ui/` no executável; alterações de HTML/CSS/JS exigem recompilar o app.

## CLI

```text
riftvault init | add | edit | list | show | set-password | remove | pass
riftvault sync [conta] [--bind]
riftvault login <conta> [--backend auto|rso|ui] [--dry-run] [--allow-clipboard]
riftvault logout --yes | launch [riot|league]
riftvault export <arquivo> [--include-secrets --yes]
riftvault import <arquivo> [--yes]
riftvault backup | doctor | settings
```

Use `--master-stdin` para scripts. `pass` copia a senha e agenda a limpeza; `login --dry-run` valida foco e plano sem digitar. Exemplos completos em `riftvault --help`.

## Como os dados são lidos

A sincronização é sob demanda e usa somente a LCU local:

1. Valida o lockfile do League e confirma que o PID ainda existe.
2. Espera `/riotclient/region-locale` responder.
3. Lê summoner, ranked, maestria, coleção, histórico, perfil e regalia pelos endpoints locais.
4. Usa `queueMap.RANKED_SOLO_5x5` e `queueMap.RANKED_FLEX_SR`; não usa `highestRankedEntry`.
5. Guarda a identidade como SHA-256 do PUUID para impedir que a conta errada seja vinculada.

Cada campo sincronizado carrega origem e horário. Campo ausente aparece como desconhecido, não como zero. Se a LCU não responder, a UI mostra o erro real e mantém o último dado com a data.

## Estrutura

```text
src/            núcleo, cofre, LCU, login, transferência e CLI
src-tauri/      shell Tauri e comandos IPC
ui/             interface vanilla HTML/CSS/ESM, sem bundler
installer/      script Inno Setup
scripts/        build e verificação de release
docs/           design, funcionalidades e capturas
```

O binário desktop depende da biblioteca `riftvault`; não existe uma segunda implementação de cofre.

## Limitações atuais

- **RSO local é experimental.** O caminho preferido tenta o RSO; se a LCU não oferecer o fluxo, o login por UI é usado como fallback. O login por UI foi medido com uma conta real, mas não é uma garantia para captcha, 2FA ou mudanças de layout.
- **Somente Windows x64.** Não há macOS, Linux, mobile ou sincronização entre máquinas.
- **Sem plugins.** PenguLoader, overlays e injeção no jogo não são incluídos.
- **Itens não possuídos.** A UI permite selecionar skins e banners não possuídos e mostra o estado de posse; a LCU pode recusar a troca. O erro é exibido, não simulado como sucesso.
- **Crest/emblema do perfil.** A troca de banner preserva o crest atual; a seleção visual de crest ainda não está exposta.
- **Sem automação de honor/requeue/pick-ban.** O único automatismo armado é aceitar partida, e ele é opt-in.
- **Instalador sem assinatura.** SmartScreen pode exibir aviso; confira o SHA256.

## Licença

MIT. Veja [LICENSE](LICENSE).

## Documentação

- [docs/FEATURES.md](docs/FEATURES.md) — matriz de funcionalidades e estados
- [docs/DESIGN.md](docs/DESIGN.md) — direção visual e componentes
- [CAPABILITIES.md](CAPABILITIES.md) — o que foi medido na LCU
- [THREAT_MODEL.md](THREAT_MODEL.md) — modelo de ameaças
- [SECURITY.md](SECURITY.md) — política e reporte
- [PRIVACY.md](PRIVACY.md) — dados e telemetria
- [CONTRIBUTING.md](CONTRIBUTING.md) — build e contribuição
