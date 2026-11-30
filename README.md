<a id="readme-top"></a>

<div align="center">

  <img src="docs/icon.png" width="112" height="112" alt="Ícone do KINDRED: monograma K branco e verde-limão sobre fundo escuro" />

  <h1>KINDRED</h1>

  <p><strong>Companheiro local para League of Legends.</strong><br />
  Sessão ao vivo, contas, identidade visual e automação de pick/ban<br />
  em um app nativo para Windows. Sem nuvem. Sem telemetria. Sem plugins no jogo.</p>

  <p>
    <img alt="Versão 0.2.0" src="https://img.shields.io/badge/vers%C3%A3o-0.2.0-c8ff3d?style=flat-square&amp;labelColor=111315" />
    <img alt="Windows 10 e 11 x64" src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?style=flat-square&amp;logo=windows11&amp;logoColor=white" />
    <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&amp;logo=tauri&amp;logoColor=white" />
    <img alt="Licença MIT" src="https://img.shields.io/badge/licen%C3%A7a-MIT-8b5cf6?style=flat-square&amp;labelColor=111315" />
    <img alt="Zero telemetria" src="https://img.shields.io/badge/telemetria-0-c8ff3d?style=flat-square&amp;labelColor=111315" />
  </p>

  <p>
    <a href="#instalação"><strong>Instalar</strong></a> &nbsp;·&nbsp;
    <a href="#recursos"><strong>Recursos</strong></a> &nbsp;·&nbsp;
    <a href="#como-usar"><strong>Como usar</strong></a> &nbsp;·&nbsp;
    <a href="#privacidade-e-segurança"><strong>Privacidade</strong></a> &nbsp;·&nbsp;
    <a href="#build"><strong>Build</strong></a>
  </p>

</div>

<p align="center"><sub>O monograma K assimétrico, em verde-limão sobre preto, é a única marca visual do app.</sub></p>

![Painel do KINDRED com sessão ao vivo, Riot ID, nível, ícone e ranqueadas Solo/Duo e Flex](docs/screenshot-dashboard.png)

<p align="center"><sub>Visão geral: sessão ao vivo, identidade e ranqueadas. Captura de demonstração com identidade fictícia.</sub></p>

> **Projeto de fã, não oficial.** O KINDRED não é afiliado, endossado ou patrocinado pela Riot Games. League of Legends e Riot Games são marcas da Riot Games, Inc. Automação de cliente pode contrariar os Termos de Serviço; use por sua conta e risco.

<details>
<summary><strong>Índice</strong></summary>

- [Um companheiro local, do jeito certo](#um-companheiro-local-do-jeito-certo)
- [Destaques](#destaques)
- [Recursos](#recursos)
- [Instalação](#instalação)
- [Como usar](#como-usar)
- [Privacidade e segurança](#privacidade-e-segurança)
- [CLI](#cli)
- [Build](#build)
- [Estrutura](#estrutura)
- [Limitações atuais](#limitações-atuais)
- [Solução de problemas](#solução-de-problemas)
- [Documentação](#documentação)

</details>

## Um companheiro local, do jeito certo

O KINDRED reúne o que normalmente fica espalhado entre o cliente do League, planilhas e várias ferramentas: **quem está conectado, em que fase está, como foi a última partida, qual é o elo, quais campeões você domina e o que fazer na seleção**. Tudo em uma janela compacta, legível e rápida.

Ele conversa apenas com a **LCU (League Client Update)**, a API local que o próprio cliente expõe em `127.0.0.1`. Não injeta DLL, não instala plugin, não altera arquivos do jogo e não precisa de chave da Riot API. As contas e senhas ficam em uma base local cifrada neste computador.

## Destaques

- **Sessão ao vivo, sem F5.** Painel, fase, Riot ID, nível, ícone, Solo/Duo e Flex são lidos da LCU e atualizados enquanto o cliente está aberto.
- **Contas organizadas.** Rótulo, servidor, Riot ID, elo, notas, usuário e senha em um só lugar, com cópia de usuário, cópia de senha e login assistido.
- **Pick/ban com prioridade por rota.** Listas ordenadas para cada rota, reserva para autofill, modo hover ou pick + confirmar e botão de pausa para a seleção atual.
- **Perfil com a sua cara.** Troque ícone, fundo de campeão/skin e banner; monte até três espaços de emblema, inclusive com tokens repetidos.
- **Amigos sem bagunça.** Veja a lista com Riot ID e remova um amigo ou faça uma limpeza completa com confirmação.
- **Privacidade por padrão.** Sem conta na nuvem, sem analytics, sem auto-update, sem requests para fora do loopback. O instalador não é assinado; o hash SHA-256 está publicado.

## Recursos

### Painel ao vivo e histórico

Ao abrir o KINDRED, a primeira tela já é o painel da conta conectada. Ele mostra o estado real da LCU, não um mockup:

- **Identidade:** Riot ID, nível, ícone e skin de fundo do perfil.
- **Ranqueadas:** Solo/Duo e Flex com elo, LP, vitórias e derrotas, lidos de `queueMap` (não de um campo “maior elo” que costuma misturar filas).
- **Maestria e pool:** os campeões com mais pontos e a coleção completa em uma grade visual.
- **Histórico recente:** campeão, modo, resultado, KDA e duração das últimas partidas.
- **Proveniência:** cada dado sincronizado carrega origem e horário. Campo ausente aparece como **desconhecido**, nunca como zero inventado.
- **Atualização automática:** o painel consulta a LCU em intervalo configurável; você também pode atualizar na hora.

### Contas, login e sincronização

O módulo de contas foi feito para quem tem mais de uma conta e não quer procurar senha em lugar nenhum:

- Cadastro com rótulo, usuário Riot, senha, servidor, Riot ID, elo e notas.
- Busca por rótulo, e-mail ou UUID; lista virtualizada para muitas contas.
- **Copiar usuário** e **copiar senha** com limpeza automática do clipboard, inclusive ao bloquear ou fechar o app.
- Login assistido pela interface do Riot Client, com validação de foco, `dry-run` e opção de fallback por clipboard (experimental, opt-in).
- Sincronização com a LCU vinculada pelo **hash do PUUID**, não pelo Riot ID. Isso evita associar dados à conta errada quando o nome muda.
- Importação/exportação JSON e CSV. Exportar com segredos é uma escolha explícita e pede confirmação.

### Automação de seleção

Automação é **opt-in** e tem uma trava mestre visível. Quando você ativa, o KINDRED age somente quando a LCU permite: no ready check, se o aceite estiver ligado, ou no seu turno de pick/ban.

- **Aceitar partida automaticamente** no ready check, se você quiser.
- **Prioridades independentes por rota** para pick e ban: Topo, Selva, Meio, Atirador e Suporte.
- **Reserva/autofill** para quando a rota sorteada não tiver campeões na lista principal.
- **Hover (prepick)** ou **Pick + confirmar**. No modo hover, o KINDRED só destaca o campeão; no modo confirmar, ele confirma quando a ação é sua.
- **Pausar nesta seleção** sem desligar a configuração para as próximas.
- **Log local** das decisões e erros, sem registrar token da LCU.

![Tela de automação do KINDRED com trava mestre ativa, pick e ban por rota e prioridades](docs/screenshot-automation.png)

<p align="center"><sub>Automação: trava mestre, prioridades por rota e pausa por seleção. Captura de demonstração; nenhuma seleção real é mostrada.</sub></p>

O fluxo está implementado e coberto por testes de unidade e pela interface. A confirmação em uma seleção de campeões real ainda não foi medida; o modo **hover** é o padrão e o mais conservador para começar.

### Perfil, campeões, emblemas e amigos

- **Catálogo de campeões** com busca, maestria e filtros, usando os assets oficiais embarcados ou servidos pela LCU.
- **Identidade visual:** troca de ícone, fundo por campeão/skin e banner. A prévia aparece no painel antes ou depois de aplicar.
- **Itens não possuídos** não são escondidos: a UI mostra o estado de posse e a LCU decide; se recusar, o erro real é exibido.
- **Emblemas de desafio:** até três espaços, com catálogo visual e suporte a tokens repetidos.
- **Amigos:** Riot ID, status e remoção individual; a limpeza total pede confirmação.
- **Banner com preservação de crest:** o PUT envia o objeto completo da regalia sem apagar o emblema atual.

![Catálogo de campeões do KINDRED com busca, maestria e ícones oficiais](docs/screenshot-champions.png)

<p align="center"><sub>Campeões: coleção completa, busca, maestria e filtros. Captura de demonstração.</sub></p>

### Ferramentas e portabilidade

- Abrir Riot Client ou League direto do app.
- Alterar status personalizado e aceitar ready check.
- Fazer backup da base local e importar/exportar dados.
- Rodar o **doctor** para conferir versão, caminho dos dados, existência da base e estado da LCU.
- Usar a CLI para as mesmas operações de conta, sync, login, backup e diagnóstico.

## Instalação

### Instalador (recomendado)

1. Baixe `KINDRED-Setup-0.2.0.exe` na página de [Releases](https://github.com/michaelrobertt/kindred/releases).
2. Execute o instalador. Ele é **NSIS, por usuário**, instala em `%LOCALAPPDATA%\KINDRED` e não exige administrador.
3. O instalador cria **um** atalho na área de trabalho, **um** atalho no Menu Iniciar e o desinstalador.
4. Abra o KINDRED. O app detecta o Riot Client/League automaticamente quando estiverem abertos.

Os dados não ficam dentro da pasta de instalação: a base local fica em `%LOCALAPPDATA%\KINDRED Data\data`. Assim, desinstalar o app não apaga suas contas por acidente.

| Requisito | Detalhe |
|---|---|
| Sistema | Windows 10 22H2 ou Windows 11, x64 |
| WebView2 | Incluído no instalador offline; no portátil, use o runtime já presente no Windows atualizado |
| Conta | Uma conta Riot e o League of Legends/Riot Client instalados |
| Permissões | Usuário comum; o app não pede administrador |
| Espaço | Cerca de 300 MB para o instalador com WebView2 offline; o app em si é bem menor |

### Portátil

Extraia `KINDRED-0.2.0-portable.zip` em qualquer pasta e execute `riftvault-desktop.exe`. O ZIP contém o app desktop, a CLI (`riftvault.exe`), o README e a licença. Não há instalador, atalhos ou registro.

### Verificar o download

Baixe também `SHA256SUMS.txt` e compare o hash antes de executar:

```powershell
Get-FileHash .\KINDRED-Setup-0.2.0.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```

O hash calculado deve ser idêntico ao da linha correspondente. O instalador **não é assinado** com certificado Authenticode; por isso o SmartScreen pode exibir um aviso. Confira o hash e a origem do arquivo.

### Primeiro uso

1. **Crie a base local.** Você pode proteger com uma **senha mestra** (mínimo de 12 caracteres) ou usar o modo selado pelo DPAPI do seu usuário Windows. A senha mestra não é enviada para lugar nenhum e não tem recuperação: guarde-a.
2. **Adicione sua conta.** Informe usuário e senha da Riot; o rótulo e o servidor ajudam a se organizar.
3. **Abra o League of Legends.** O painel deve sair de “cliente fechado” e mostrar a sessão real.
4. **Sincronize** a conta com a LCU para trazer Riot ID, elo, maestria, histórico e perfil.
5. **Configure o pick/ban** só se quiser automação. Comece em **Hover** e teste em uma seleção sem rankeada.

## Como usar

A navegação lateral é dividida em quatro grupos:

| Grupo | Tela | Para quê |
|---|---|---|
| Jogar | **Visão geral** | Sessão, elo, maestria e últimas partidas |
| Jogar | **Campeões** | Coleção completa, busca e maestria |
| Jogar | **Partidas** | Histórico recente com resultado e KDA |
| Conta | **Contas** | Cadastro, edição, cópia, login e sincronização |
| Conta | **Perfil** | Ícone, fundo, banner e emblemas de desafio |
| Conta | **Amigos** | Lista de amigos e remoção |
| Automação | **Automação** | Aceite, pick/ban, prioridades e pausa |
| Sistema | **Ferramentas** | Ações rápidas, import/export, backup e diagnóstico |
| Sistema | **Ajustes** | Senha mestra, auto-lock, clipboard e pasta de dados |

### Conectar ao League

1. Abra o Riot Client e entre na sua conta.
2. Abra o League of Legends e espere chegar ao lobby ou à tela inicial.
3. No KINDRED, confira o indicador **LCU conectada** no topo. Se estiver desconectado, veja [Solução de problemas](#solução-de-problemas).
4. O painel atualiza sozinho; o botão de atualizar força uma nova leitura.

O KINDRED lê o lockfile da LCU, valida que o PID ainda existe e só então consulta os endpoints locais. Se o lockfile estiver velho, a conexão é recusada em vez de mostrar dados inventados.

### Gerenciar contas

Em **Contas**, use **Adicionar conta** para cadastrar. A lista mostra o rótulo, o usuário mascarado e o status do vínculo. No detalhe você pode:

- copiar o usuário ou a senha (com limpeza programada do clipboard);
- entrar no Riot Client com assistência;
- sincronizar com a LCU;
- editar, adicionar notas ou remover a conta deste computador.

Remover uma conta do KINDRED **não apaga a conta na Riot**. A confirmação é explícita e o dado sensível é removido da base local.

### Configurar pick/ban

1. Abra **Automação** e leia o estado no topo. A trava mestre começa pausada.
2. Ative a **Automação de seleção**. O indicador muda para ativa e o app passa a aguardar a seleção.
3. Ative **Pick automático** e/ou **Ban automático**.
4. Escolha a rota e monte a lista de campeões por prioridade. Use **Adicionar campeão** e a reserva para autofill.
5. Escolha **Hover (prepick)** para só destacar ou **Pick + confirmar** para confirmar no seu turno.
6. Se algo der errado, use **Pausar nesta seleção**; a configuração continua salva para a próxima.

> A automação não substitui você. Ela pode deixar de agir se a LCU negar, se o campeão não estiver disponível ou se a seleção mudar. O log local mostra o que aconteceu.

### Perfil e emblemas

Na tela **Perfil**, clique em **Ícone**, **Fundo / skin** ou **Banner** para abrir o catálogo visual. A busca filtra por nome; o badge indica o item atual e o estado de posse. Ao aplicar, o KINDRED relê o perfil para confirmar o resultado em vez de simular sucesso.

Os três espaços de emblema aceitam o mesmo token mais de uma vez. O botão **Limpar espaço** remove um slot; **Aplicar** envia apenas os IDs escolhidos.

## Privacidade e segurança

![Tela de bloqueio do KINDRED com aviso de dados locais e senha mestra](docs/screenshot-lock.png)

<p align="center"><sub>Bloqueio: os dados continuam locais; a senha mestra nunca sai deste computador. Captura de demonstração.</sub></p>

- **Zero telemetria.** Nenhum evento, crash dump, analytics, anúncio ou auto-update.
- **Zero nuvem.** Contas, senhas, elo e histórico ficam neste computador. A LCU é acessada apenas em `127.0.0.1`.
- **Criptografia autenticada.** Argon2id para derivação de chave e XChaCha20-Poly1305 para o payload, com salt, nonce e header versionado como AAD.
- **Modo sem senha mestra.** A chave aleatória de 32 bytes é selada pelo DPAPI do usuário Windows; o payload continua cifrado em repouso.
- **Senha mestra opcional.** Pode ser adicionada, trocada ou removida depois; a operação re-cifra a chave e cria backup.
- **Auto-lock e clipboard.** O app bloqueia por inatividade; usuário/senha copiados são apagados após o tempo configurado, ao bloquear e ao fechar — somente se o clipboard ainda contiver aquele valor.
- **Assets locais.** Ícones, skins, banners e emblemas vêm dos assets embarcados ou da LCU. O webview não baixa imagens da internet.
- **Sem segredos em logs.** Tokens da LCU, lockfile, senhas e identificadores sensíveis não são registrados.

Leia os detalhes em [SECURITY.md](SECURITY.md), [PRIVACY.md](PRIVACY.md) e [THREAT_MODEL.md](THREAT_MODEL.md).

## CLI

A CLI usa o mesmo núcleo e a mesma base local do app desktop:

```text
riftvault init | add | edit | list | show | set-password | remove | pass
riftvault sync [conta] [--bind]
riftvault login <conta> [--backend auto|rso|ui] [--dry-run] [--allow-clipboard]
riftvault logout --yes | launch [riot|league]
riftvault export <arquivo> [--include-secrets --yes]
riftvault import <arquivo> [--yes]
riftvault backup | doctor | settings
```

Use `--master-stdin` em scripts. `pass` copia a senha e agenda a limpeza; `login --dry-run` valida foco e plano sem digitar. Exemplos completos em `riftvault --help`.

## Build

### Pré-requisitos

- Rust 1.85+ com toolchain `x86_64-pc-windows-msvc`.
- Visual Studio Build Tools com workload **Desktop development with C++** e Windows SDK.
- Node.js 20+ (Tauri CLI).
- WebView2 Runtime para rodar o build de desenvolvimento.

### Rodar localmente

```powershell
npm ci
npm run tauri:dev
```

O frontend é HTML/CSS/ESM puro, sem bundler. O Tauri embute `ui/` no executável; alterações de HTML, CSS ou JS exigem recompilar o app.

### Testes e verificações

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
node --check ui/app.js
```

Estado atual: **65 testes unitários + 1 teste de integração**, sem falhas; o shell Tauri é fino e não tem testes próprios. O E2E isolado cobre nove áreas, criação/edição de conta, cópia de usuário, emblemas repetidos, automação e senha mestra.

### Gerar o release

```powershell
.\scripts\build-release.ps1
.\scripts\verify-release.ps1 -DistPath .\dist -RequireInstaller
```

A saída fica em `dist/`:

- `KINDRED-0.2.0-portable.zip`
- `KINDRED-Setup-0.2.0.exe`
- `SHA256SUMS.txt`

O script usa explicitamente o target `x86_64-pc-windows-msvc`. O instalador NSIS é por usuário, com WebView2 offline e idiomas Português (Brasil) e Inglês.

## Estrutura

```text
src/            núcleo Rust: armazenamento local, LCU, login, transferência e CLI
src-tauri/      shell Tauri e comandos IPC
ui/             interface HTML/CSS/ESM, assets locais e catálogo
scripts/        build, verificação de release e utilitário de CDP
docs/           design, funcionalidades, capturas e este ícone
tests/          testes de integração e fixtures da LCU
```

O binário desktop depende da biblioteca `riftvault`; não existe uma segunda implementação de armazenamento. Os nomes internos do crate e do executável foram mantidos por compatibilidade, mas todo o produto visível ao usuário é **KINDRED**.

## Limitações atuais

- **Automação de pick/ban:** o fluxo existe e foi exercitado na interface, mas a confirmação em uma seleção real ainda precisa ser medida. Hover é o padrão; o modo confirmar só age no seu turno.
- **RSO local:** experimental. O login pela UI do Riot Client foi medido uma vez, sem captcha/2FA; não há garantia para todas as contas ou layouts.
- **Somente Windows x64.** Não há macOS, Linux, mobile nem sincronização entre máquinas.
- **Sem plugins.** PenguLoader, overlays e injeção no jogo não são incluídos.
- **Itens não possuídos:** a LCU pode recusar a troca de skin/banner; o erro é exibido, não simulado como sucesso.
- **Sem assinatura Authenticode:** o SmartScreen pode avisar; confira o SHA-256.
- **Sem auto-update:** novas versões são instaladas manualmente.

## Solução de problemas

| Sintoma | O que conferir |
|---|---|
| **LCU desconectada** | Riot Client e League abertos? O lockfile existe? Reinicie o cliente e clique em atualizar. Não execute o app como administrador se o jogo não estiver elevado. |
| **WebView2 ausente** | Use o instalador (runtime offline incluído) ou instale o WebView2 Runtime. No portátil, o runtime do sistema é necessário. |
| **SmartScreen bloqueou** | O instalador não é assinado. Confira o SHA-256, clique em **Mais informações** e só então em **Executar assim mesmo** se o hash bater. |
| **Esqueci a senha mestra** | Não há recuperação. Restaure um backup da base ou recrie a base; a senha não é enviada a nenhum servidor. |
| **Automação não age** | Trava mestre ativa? Pick/ban ativos? É o seu turno? A lista da rota tem campeões? A seleção está pausada? Veja o log local. |
| **Login não preenche** | Use `--dry-run` na CLI, confira o foco da janela do Riot Client e evite escala de DPI incomum. Captcha/2FA precisam ser resolvidos manualmente. |
| **Dados em pasta errada** | A base padrão fica em `%LOCALAPPDATA%\KINDRED Data`. A CLI e o app aceitam `KINDRED_DATA_DIR` para um perfil isolado. |

## Documentação

- [docs/FEATURES.md](docs/FEATURES.md) — matriz de funcionalidades e estados.
- [docs/DESIGN.md](docs/DESIGN.md) — direção visual, componentes e identidade.
- [CAPABILITIES.md](CAPABILITIES.md) — o que foi medido na LCU e no app.
- [SECURITY.md](SECURITY.md) — política de segurança e como reportar.
- [PRIVACY.md](PRIVACY.md) — dados coletados (e por que não há telemetria).
- [THREAT_MODEL.md](THREAT_MODEL.md) — ativos, ameaças e mitigações.
- [CONTRIBUTING.md](CONTRIBUTING.md) — build, testes e contribuição.
- [CHANGELOG.md](CHANGELOG.md) — histórico de versões.

## Licença

Distribuído sob a licença **MIT**. Veja [LICENSE](LICENSE).

## Aviso

KINDRED é um projeto de fã, feito para uso pessoal e educacional. Não é afiliado, endossado ou patrocinado pela Riot Games. League of Legends, Riot Client e todos os assets relacionados são propriedade da Riot Games, Inc. O uso de automação de cliente é de sua responsabilidade e pode contrariar os Termos de Serviço da Riot Games.

<p align="right">(<a href="#readme-top">Voltar ao topo</a>)</p>
