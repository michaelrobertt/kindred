# KINDRED

<a id="readme-top"></a>

<div align="center">

  <img src="docs/icon.png" width="104" height="104" alt="Ícone do KINDRED: monograma K branco e verde-limão sobre fundo escuro" />

  <h1>KINDRED</h1>

## 🎬 Tour rápido

![Tour animado pelas telas principais do KINDRED](docs/kindred-tour.gif)

<sub>Dezesseis segundos pelas telas principais — da sessão ao pick/ban. Amigos são dados de demonstração.</sub>

  <p><strong>Seu companheiro local para League of Legends.</strong><br />
  Sua conta, sua seleção e seu perfil em uma janela só.<br />
  Sem nuvem. Sem telemetria. Sem plugins no jogo.</p>

  <p>
    <img alt="Versão 0.3.0" src="https://img.shields.io/badge/vers%C3%A3o-0.3.0-c8ff3d?style=flat-square&amp;labelColor=111315" />
    <img alt="Windows 10 e 11 x64" src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?style=flat-square&amp;logo=windows11&amp;logoColor=white" />
    <img alt="100% local" src="https://img.shields.io/badge/100%25-local-c8ff3d?style=flat-square&amp;labelColor=111315" />
    <img alt="Licença MIT" src="https://img.shields.io/badge/licen%C3%A7a-MIT-8b5cf6?style=flat-square&amp;labelColor=111315" />
  </p>

  <p>
    <a href="#instalar"><strong>📥 Instalar</strong></a> &nbsp;·&nbsp;
    <a href="#recursos"><strong>🚀 Recursos</strong></a> &nbsp;·&nbsp;
    <a href="#como-usar"><strong>🎮 Como usar</strong></a> &nbsp;·&nbsp;
    <a href="#privacidade"><strong>🛡️ Privacidade</strong></a>
  </p>

</div>

<p align="center"><sub>Projeto de fã, não oficial. League of Legends e Riot Games são marcas da Riot Games, Inc.</sub></p>

## 🐺 Conheça o KINDRED

O KINDRED fica ao lado do League of Legends para você parar de alternar entre o cliente, sites de elo, planilhas e anotações espalhadas.

Abra o jogo, abra o KINDRED e pronto: ele reconhece a sessão local, mostra em que fase você está, organiza suas contas, traz seu perfil e seus campeões e, se você quiser, ajuda no pick e no ban da seleção.

**Você não precisa criar uma conta no KINDRED, pagar assinatura nem enviar seus dados para servidor nenhum.** O app conversa apenas com a LCU — a API local que o próprio League expõe no seu computador.

> **Feito para quem joga, não para quem quer configurar.** As telas são compactas, os caminhos técnicos ficam escondidos em Ajustes e o padrão é sempre o mais seguro.

## ✨ O que você ganha

- 🛰️ **Sua sessão em um olhar.** Campeão, fase, elo, LP, histórico e status do cliente na mesma tela.
- 👤 **Contas sem bagunça.** Usuário, senha, Riot ID, servidor e notas no mesmo lugar — com cópia rápida e login assistido.
- ⚔️ **Pick/ban do seu jeito.** Prioridades por rota, reserva para autofill e confirmação no seu turno — com hover opcional.
- 🎨 **Seu perfil com a sua cara.** Ícone, fundo, banner, título, visual de elo e até três emblemas, com filtros por raridade.
- 🏆 **Seus campeões e suas partidas.** Coleção completa, maestria e as últimas partidas sem abrir o cliente.
- 🤝 **Amigos organizados.** Veja a lista e remova quem quiser, com confirmação antes de qualquer ação em lote.
- 🔒 **Privacidade de verdade.** Base local cifrada, bloqueio automático e nenhum dado da conta saindo do computador.

<a id="recursos"></a>
## 🚀 Recursos

### 🛰️ Visão geral ao vivo

A primeira tela é o seu painel. Ele mostra o estado real da LCU, não um mockup:

- Riot ID, nível, ícone e fundo do perfil.
- **Solo/Duo** e **Flex** com elo, LP, vitórias, derrotas e número de partidas.
- As últimas partidas com campeão, modo, resultado, KDA e duração.
- Indicador de **LCU conectada** e a fase atual do cliente.
- Atualização automática e botão para atualizar na hora.

Quando um dado não existe, o KINDRED mostra **desconhecido** em vez de inventar zero. Cada informação sincronizada também guarda a origem e o horário da leitura.

### 👤 Contas e login

Pensado para quem tem mais de uma conta e não quer procurar senha em lugar nenhum:

- Cadastro com rótulo, usuário Riot, senha, servidor, Riot ID, elo e notas.
- Cada conta mostra o **próprio ícone de invocador e Riot ID**, mesmo quando outra conta está ativa.
- Busca rápida na lista de contas.
- **Copiar usuário** e **copiar senha** com limpeza automática do clipboard.
- Login assistido pela janela do Riot Client, com validação de foco.
- Sincronização com a conta certa mesmo se você mudar de Riot ID.
- Importação e exportação de dados, com escolha explícita de incluir ou não segredos.

Remover uma conta do KINDRED **não apaga a conta na Riot**. O dado sensível é removido apenas deste computador, depois de uma confirmação clara.

![Tela de contas com usuário, senha mascarada e ações de login](docs/screenshot-accounts.png)

### ⚔️ Automação de seleção

A automação é **opt-in** e começa desligada. Quando você ativa, o KINDRED só age quando a LCU permite: no ready check, se o aceite estiver ligado, ou no seu turno de pick/ban.

- ✅ **Aceitar partida automaticamente**, se você quiser.
- 🎯 **Prioridades independentes por rota** para pick e ban: Topo, Selva, Meio, Atirador e Suporte.
- 🧩 **Reserva/autofill** para quando a rota sorteada não tiver campeões na lista principal.
- 🖱️ **Hover (prepick)** ou **Pick + confirmar**, que é o padrão. No hover, o KINDRED só destaca; no confirmar, ele faz o PATCH do campeão e o POST de confirmação no seu turno.
- 🛡️ **Ban sempre confirmado** quando o ban automático está ativo.
- ⏸️ **Pausar nesta seleção** sem desligar a configuração para as próximas.
- 📝 **Log local** das decisões e erros, sem registrar token da LCU.

Antes de usar em ranqueada, teste em uma seleção normal. A confirmação foi coberta por testes de contrato e backend simulado, mas não foi medida dentro de uma seleção real em todos os cenários; a LCU pode recusar uma ação.

![Automação de seleção com prioridades de pick e ban por rota](docs/screenshot-automation.png)

### 🏆 Campeões e partidas

- Coleção completa com os ícones oficiais, busca e maestria por campeão.
- Filtros para achar rápido quem você joga mais.
- Histórico recente com resultado, KDA, modo e duração.
- Tudo lido da sua conta local; nenhuma chave de API da Riot é necessária.

### 🎨 Perfil, emblemas e amigos

- Troque **ícone**, **fundo de campeão/skin** e **banner** com prévia antes de aplicar.
- Escolha o **título de desafio** da conta, com busca e filtro por raridade; títulos não possuídos aparecem, mas não podem ser aplicados.
- Personalize o **visual de elo e PDL** no Perfil, com três modos: até fechar o app, por tempo determinado ou permanente. É só visual: o rank real continua o mesmo e aparece ao lado da prévia.
- Monte até **três espaços de emblema**, inclusive com o mesmo token repetido. A lista de emblemas e a de títulos têm filtros **Comum, Raro, Épico e Lendário**, combináveis com a busca.
- Ajuste **presença de status** e **disponibilidade** dentro do Perfil.
- Veja a lista de amigos com Riot ID e presença. Marque amigos individualmente, use **Selecionar todos** ou **Limpar** e remova a seleção em lote — sempre com confirmação.

![Seleção de título com filtros Comum, Raro, Épico e Lendário](docs/screenshot-title-picker.png)

![Seleção de emblema com filtros de raridade e tokens da LCU](docs/screenshot-token-picker.png)

![Perfil com identidade, emblemas e nível de desafio](docs/screenshot-profile.png)

![Lista de amigos com presença, busca e remoção](docs/screenshot-friends.png)

### 🧰 Ferramentas

- Abrir o Riot Client ou o League direto do app.
- Fazer backup da base local.
- Importar e exportar dados.
- Rodar o **doctor** para conferir versão, caminho dos dados, estado da LCU e a conexão com o GitHub.
- Ajustar senha mestra, auto-lock, tempo do clipboard e pasta de dados.

### 💡 Sobre e atualizações

- Autor **nappy**, com links para [YouTube](https://www.youtube.com/@nappybr), [X](https://x.com/nappyzin) e GitHub.
- Versão instalada, notas da release e checagem sob demanda no GitHub Releases.
- Quando há uma versão nova, o app mostra **Baixar atualização** e **Abrir release**; os links abrem no navegador padrão.
- Sem internet, a checagem falha com uma mensagem clara e o restante do app continua funcionando. O KINDRED não se auto-atualiza.

![Sobre com autor, links e estado da verificação de atualização](docs/screenshot-about.png)

<a id="instalar"></a>
## 📥 Instalação

### Instalador recomendado

1. Baixe **`KINDRED-Setup-0.3.0.exe`** na página de [Releases](https://github.com/michaelrobertt/kindred/releases).
2. Execute o instalador. Ele é **NSIS, por usuário**, instala em `%LOCALAPPDATA%\KINDRED` e não pede administrador.
3. O instalador cria **um** atalho na área de trabalho, **um** atalho no Menu Iniciar e o desinstalador.
4. Abra o KINDRED. Se o Riot Client e o League estiverem abertos, a sessão aparece sozinha.

| Requisito | Detalhe |
|---|---|
| Sistema | Windows 10 22H2 ou Windows 11, x64 |
| WebView2 | Incluído no instalador offline; no portátil, use o runtime do Windows atualizado |
| Conta | Uma conta Riot e o League of Legends/Riot Client instalados |
| Permissões | Usuário comum; o app não pede administrador |
| Espaço | Cerca de 300 MB para o instalador com WebView2 offline |

### Versão portátil

Extraia **`KINDRED-0.3.0-portable.zip`** em qualquer pasta e abra o app. O ZIP contém o app desktop, o README e a licença. Não há instalador, atalhos ou registro.

### Confira o download

Baixe também o `SHA256SUMS.txt` e compare o hash antes de executar:

```powershell
Get-FileHash .\KINDRED-Setup-0.3.0.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```

A partir da próxima versão, cada release também traz um **atestado de proveniência** e um **SBOM** (lista de dependências). Com o [GitHub CLI](https://cli.github.com/), confira que o arquivo saiu deste repositório:

```powershell
gh attestation verify .\KINDRED-Setup-<versão>.exe -R michaelrobertt/kindred
```

O instalador ainda **não é assinado** com certificado Authenticode, então o SmartScreen pode avisar. Confira o hash e a origem do arquivo antes de continuar. Detalhes em [docs/SUPPLY_CHAIN.md](docs/SUPPLY_CHAIN.md).

<a id="como-usar"></a>
## 🎮 Como usar

### Primeiro uso

1. **Crie sua base local.** Você pode proteger com uma **senha mestra** (mínimo de 12 caracteres) ou usar o modo selado pelo DPAPI do seu usuário Windows. A senha não é enviada para lugar nenhum e não tem recuperação: guarde-a.
2. **Adicione sua conta.** Informe usuário e senha da Riot; o rótulo e o servidor ajudam a se organizar.
3. **Abra o League of Legends.** O painel deve sair de “cliente fechado” e mostrar a sessão real.
4. **Sincronize** a conta com a LCU para trazer Riot ID, elo, maestria, histórico e perfil.
5. **Configure o pick/ban só se quiser.** O padrão é **Pick + confirmar**; teste em uma seleção sem rankeada antes de levar para ranqueada.

### Tela por tela

| Tela | O que você faz |
|---|---|
| 🛰️ **Visão geral** | Sessão, elo, últimas partidas e atalhos. |
| 🏆 **Campeões** | Coleção completa, busca e maestria. |
| 🕘 **Partidas** | Histórico recente com resultado e KDA. |
| 👤 **Contas** | Cadastro, cópia, login, sincronização e o ícone/Riot ID de cada conta. |
| 🤝 **Amigos** | Lista, presença, seleção em lote e remoção. |
| 🎨 **Perfil** | Ícone, fundo, banner, título, visual de elo, emblemas, presença e disponibilidade. |
| ⚔️ **Automação** | Aceite, pick/ban, prioridades e pausa. |
| 🧰 **Ferramentas** | Clientes, backup, import/export e diagnóstico. |
| 💡 **Sobre** | Autor, links, versão e atualizações. |
| ⚙️ **Ajustes** | Senha mestra, auto-lock, clipboard e pasta de dados. |

A sidebar organiza as telas em **Jogar** (Visão geral, Campeões, Partidas), **Conta** (Contas, Amigos), **Utilitários** (Perfil, Automação, Ferramentas) e **Sistema** (Sobre, Ajustes).

### Conectar ao League

1. Abra o Riot Client e entre na sua conta.
2. Abra o League of Legends e espere chegar ao lobby ou à tela inicial.
3. No KINDRED, confira o indicador **LCU conectada** no topo.
4. O painel atualiza sozinho; o botão de atualizar força uma nova leitura.

O KINDRED só usa a LCU quando o lockfile local é válido e o processo do jogo está vivo. Se a conexão estiver velha, ele recusa em vez de mostrar dados inventados.

### Configurar pick/ban

1. Abra **Automação** e leia o estado no topo. A trava mestre começa pausada.
2. Ative a **Automação de seleção**.
3. Ative **Pick automático** e/ou **Ban automático**.
4. Escolha a rota e monte a lista por prioridade. Use a **reserva** para autofill.
5. Escolha **Pick + confirmar** (padrão) para confirmar no seu turno ou **Hover (prepick)** para só destacar.
6. Se algo der errado, use **Pausar nesta seleção**; a configuração continua salva para a próxima.

> A automação não substitui você. Ela pode deixar de agir se a LCU negar, se o campeão não estiver disponível ou se a seleção mudar. O log local mostra o que aconteceu.

<a id="privacidade"></a>
## 🛡️ Privacidade e segurança

- **Zero telemetria.** Nenhum evento, crash dump, analytics ou anúncio. O KINDRED não se auto-atualiza.
- **Zero nuvem.** Contas, senhas, elo e histórico ficam neste computador. A LCU é acessada apenas em `127.0.0.1`.
- **Checagem de atualização explícita.** Ao abrir **Sobre** ou clicar em **Verificar agora**, o backend consulta a API pública de releases do GitHub. Nenhum dado da conta é enviado; o GitHub vê o IP e o User-Agent `KINDRED/<versão>`.
- **Criptografia autenticada.** Argon2id para derivação de chave e XChaCha20-Poly1305 para o payload.
- **Senha mestra opcional.** Pode ser adicionada, trocada ou removida depois; a operação re-cifra a chave e cria backup.
- **Modo selado pelo Windows.** Sem senha mestra, a chave aleatória é protegida pelo DPAPI do seu usuário; o payload continua cifrado em repouso.
- **Auto-lock e clipboard.** O app bloqueia por inatividade; usuário/senha copiados são apagados após o tempo configurado, ao bloquear e ao fechar — somente se o clipboard ainda contiver aquele valor.
- **Assets locais.** Ícones, skins, banners e emblemas vêm dos assets embarcados ou da LCU; o webview não baixa imagens da internet.
- **Sem segredos em logs.** Tokens da LCU, lockfile, senhas e identificadores sensíveis não são registrados.

A base local fica em **`%LOCALAPPDATA%\KINDRED Data\data`**, fora da pasta de instalação. Desinstalar o app não apaga suas contas por acidente.

![Tela de bloqueio do KINDRED com aviso de dados locais e senha mestra](docs/screenshot-lock.png)

<p align="center"><sub>Bloqueio: os dados continuam locais; a senha mestra nunca sai deste computador.</sub></p>

Leia os detalhes em [SECURITY.md](SECURITY.md), [PRIVACY.md](PRIVACY.md) e [THREAT_MODEL.md](THREAT_MODEL.md).

## ❓ Problemas comuns

| Sintoma | O que conferir |
|---|---|
| **LCU desconectada** | Riot Client e League estão abertos? Reinicie o cliente e clique em atualizar. Não execute o app como administrador se o jogo não estiver elevado. |
| **WebView2 ausente** | Use o instalador (runtime offline incluído) ou instale o WebView2 Runtime. No portátil, o runtime do sistema é necessário. |
| **SmartScreen bloqueou** | O instalador não é assinado. Confira o SHA-256, clique em **Mais informações** e só então em **Executar assim mesmo** se o hash bater. |
| **Esqueci a senha mestra** | Não há recuperação. Restaure um backup da base ou recrie a base; a senha não é enviada a nenhum servidor. |
| **Automação não age** | Trava mestre ativa? Pick/ban ativos? É o seu turno? A lista da rota tem campeões? A seleção está pausada? Veja o log local. |
| **Login não preenche** | Confira o foco da janela do Riot Client e evite escala de DPI incomum. Captcha e 2FA precisam ser resolvidos manualmente. |

## 🧑‍💻 Para desenvolvedores

### Stack

- **Tauri 2** com núcleo em **Rust**.
- Interface em **HTML, CSS e ESM puro**, sem bundler.
- Instalador **NSIS** por usuário, com WebView2 offline e empacotamento portátil.
- Base local cifrada com **Argon2id + XChaCha20-Poly1305**.

### Rodar localmente

Pré-requisitos: Rust 1.85+ com toolchain `x86_64-pc-windows-msvc`, Visual Studio Build Tools com **Desktop development with C++**, Windows SDK, Node.js 20+ e WebView2 Runtime.

```powershell
npm ci
npm run tauri:dev
```

O Tauri embute a pasta `ui/` no executável. Alterações de HTML, CSS ou JS exigem rebuild e reinício do app.

### Testes e verificações

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
node --check ui/app.js
```

Estado atual: **68 testes unitários + 1 teste de integração no crate principal e 1 teste do atualizador no crate Tauri**, sem falhas. A interface foi revisada com backend simulado em todas as áreas, incluindo Sobre, contas com ícones próprios, amigos em lote, filtros de raridade, título, visual de elo e automação.

### Gerar o release

```powershell
.\scripts\build-release.ps1
.\scripts\verify-release.ps1 -DistPath .\dist -RequireInstaller
```

A saída fica em `dist/`:

- `KINDRED-0.3.0-portable.zip`
- `KINDRED-Setup-0.3.0.exe`
- `SHA256SUMS.txt`

O script usa explicitamente o target `x86_64-pc-windows-msvc`. O instalador NSIS é por usuário, com WebView2 offline e idiomas Português (Brasil) e Inglês.

### Estrutura

```text
src/            núcleo Rust: armazenamento local, LCU, login, transferência e CLI
src-tauri/      shell Tauri e comandos IPC
ui/             interface HTML/CSS/ESM, assets locais e catálogo
scripts/        build, verificação de release e utilitário de CDP
docs/           design, funcionalidades, capturas e este ícone
tests/          testes de integração e fixtures da LCU
```

### Documentação

- [docs/FEATURES.md](docs/FEATURES.md) — matriz de funcionalidades e estados.
- [docs/DESIGN.md](docs/DESIGN.md) — direção visual, componentes e identidade.
- [CAPABILITIES.md](CAPABILITIES.md) — o que foi medido na LCU e no app.
- [SECURITY.md](SECURITY.md) — política de segurança e como reportar.
- [PRIVACY.md](PRIVACY.md) — dados coletados (e por que não há telemetria).
- [THREAT_MODEL.md](THREAT_MODEL.md) — ativos, ameaças e mitigações.
- [docs/SUPPLY_CHAIN.md](docs/SUPPLY_CHAIN.md) — como conferir um download, SBOM e assinatura de código.
- [CONTRIBUTING.md](CONTRIBUTING.md) — build, testes e contribuição.
- [CHANGELOG.md](CHANGELOG.md) — histórico de versões.

## 📄 Licença

Distribuído sob a licença **MIT**. Veja [LICENSE](LICENSE).

## ⚠️ Aviso

KINDRED é um projeto de fã, feito para uso pessoal e educacional. Não é afiliado, endossado ou patrocinado pela Riot Games. League of Legends, Riot Client e todos os assets relacionados são propriedade da Riot Games, Inc. O uso de automação de cliente é de sua responsabilidade e pode contrariar os Termos de Serviço da Riot Games.

<p align="right">(<a href="#readme-top">Voltar ao topo</a>)</p>
