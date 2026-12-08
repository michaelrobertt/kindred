# Changelog

Todas as mudanças relevantes deste projeto são registradas aqui. O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o versionamento segue [SemVer](https://semver.org/lang/pt-BR/).

## [Não lançado]

### Segurança da cadeia de suprimentos

- Cada release passa a publicar **atestado de proveniência** (Sigstore/SLSA) e **SBOM CycloneDX** do app e da CLI, também atestado. Qualquer pessoa confere com `gh attestation verify`. Ver [docs/SUPPLY_CHAIN.md](docs/SUPPLY_CHAIN.md).
- Workflow de release endurecido: actions fixadas por SHA, permissões mínimas por job, publicação separada do build, sem cache de build e hashes conferidos antes do upload.
- Assinatura Authenticode preparada (`build-release.ps1 -Sign`, `verify-release.ps1 -RequireSignature`, SignPath no CI). Fica desligada até haver certificado.

## [0.3.0] — 2026-12-01

Versão de acabamento: perfil mais pessoal, navegação reorganizada e automação de pick/ban que confirma a escolha de verdade.

### Adicionado

#### Perfil e personalização

- **Sobre** com autor, links para YouTube, X e GitHub, além da versão instalada.
- Verificação de atualizações pelo GitHub Releases, com notas da versão, link para o download e tratamento de falha de rede sem derrubar o app.
- Visual de elo/PDL editável no Perfil, com prévia e três modos: **até fechar o app**, **por tempo determinado** ou **permanente**. O rank real continua visível e não é alterado.
- Seleção de **título de desafio** da conta LoL, com busca, filtro por raridade e opção de remover o título.
- Filtros de raridade (Comum, Raro, Épico, Lendário) na listagem de emblemas e de títulos, combináveis com a busca.

#### Contas, amigos e organização

- Cada conta da lista e do detalhe mostra o **próprio ícone de invocador e Riot ID**, em vez de repetir os dados da conta ativa.
- Amigos com caixas de seleção, **Selecionar todos**, **Limpar** e remoção em lote com confirmação.
- Área **Utilitários** com **Perfil**, **Automação** e **Ferramentas** na ordem vertical; presença e disponibilidade passaram para Perfil.

#### Automação

- Pick automático agora faz **PATCH do campeão e POST de confirmação** na ação da LCU, em vez de apenas destacar o campeão.
- **Pick + confirmar** é o modo padrão; **Só pré-selecionar** continua disponível.
- Assinatura de ação inclui o `gameId` e é limpa ao sair da seleção, evitando que uma ação antiga bloqueie a próxima.
- Campeões inimigos já escolhidos são excluídos da prioridade de pick.

### Corrigido

- O título atual é preservado ao trocar emblemas: a preferência usa o `contentId` do título, não o `itemId` do inventário.
- O botão **Remover título** não é mais recusado pelo backend.
- Contas com Riot ID vindo da LCU deixam de exibir `[object Object]` no detalhe.
- Quando a release publicada é anterior à versão instalada, o selo mostra **release anterior** em vez de **em dia**.

### Verificado

- `cargo test --workspace`: **68 testes unitários + 1 teste de integração**, 0 falhas. Inclui PATCH/confirmação de champ select, recusa de ação de outro jogador, idempotência, raridade de título e preferências de desafio.
- `cargo test --manifest-path src-tauri/Cargo.toml`: **1 teste** da comparação de versões do atualizador, 0 falhas.
- `cargo check --manifest-path src-tauri/Cargo.toml` e `node --check ui/app.js`: passam.
- Interface revisada com backend simulado: Sobre, contas com ícones próprios, amigos em lote, filtros de raridade, título, visual de elo e automação.

### Limitações

- A confirmação de pick/ban foi validada por testes de contrato e backend simulado, não dentro de uma seleção de campeões real nesta máquina.
- A checagem de atualização exige internet; sem rede, o app mostra o erro e continua funcionando.
- O download e a página da release abrem no navegador padrão; o KINDRED não se auto-atualiza.

[0.3.0]: https://github.com/michaelrobertt/kindred/releases/tag/v0.3.0
## [0.2.0] — 2026-11-30

Primeira versão com a identidade **KINDRED**: dashboard compacto inspirado em ferramentas de companion, contas por usuário Riot, automação de pick/ban e emblemas de desafio.

### Adicionado

#### Interface

- Rebrand completo para KINDRED, com sidebar vertical, tema escuro de alto contraste e acento lima.
- Nove áreas: Visão geral, Campeões, Partidas, Contas, Perfil, Amigos, Automação, Ferramentas e Ajustes.
- Busca global, atalhos `/` e `Esc`, menu de excedentes e layout responsivo a partir de 1100 px.
- Textos revisados para português direto, sem jargão de produto ou fantasia; caminhos de armazenamento ficam em Ajustes.
- Assets oficiais do League (173 ícones de campeão, ranks, tokens de desafio, splash de Kindred) embarcados localmente.

#### Contas

- Cadastro por **usuário Riot + senha**, com rótulo, servidor, tags e notas. O campo interno `email` foi mantido apenas por compatibilidade do formato salvo.
- Ação **Copiar usuário** ao lado de **Copiar senha**, ambas com limpeza automática do clipboard.
- Validação de usuário sem espaços, duplicidade sem diferenciar maiúsculas e persistência de metadados na criação.
- Sincronização por identidade da LCU, detalhe com proveniência, edição, remoção e relatório de login.

#### Automação

- Aceite automático de partida, opt-in e com trava mestre.
- Pick e ban por prioridade de rota, com campeões de fallback, preenchimento de autofill e modo **hover** ou **Pick + confirmar**.
- Ações de champ select via LCU: PATCH do campeão e POST de confirmação somente quando o modo escolhido exige.
- Estado da seleção ao vivo com fase, campeão, ação, turno e timer; log local da automação.

#### Perfil, amigos e desafios

- Troca de ícone, fundo e banner com catálogo visual e estado de posse.
- Emblemas de desafio com três slots, catálogo de 353 tokens e suporte a **tokens repetidos**, preservando ordem e preferências existentes.
- Seleção de nível de desafio (`IRON` a `CHALLENGER`, além de `NONE`).
- Lista de amigos com presença, nota local e remoção individual ou em lote.

#### Dados e empacotamento

- Leitura do catálogo real de desafios (payload de ~4 MB) com limite de resposta elevado para 12 MB.
- Na primeira abertura, dados da versão anterior são copiados uma vez para `%LOCALAPPDATA%\KINDRED Data`, fora da pasta de instalação; desinstalar não apaga contas.
- Instalador NSIS por usuário, portátil ZIP e `SHA256SUMS.txt` gerados por `scripts/build-release.ps1`.
- Janela única com instância única, sem console visível, ícone próprio e atalho no Menu Iniciar/área de trabalho.

### Verificado

- `cargo test`: **65 testes unitários + 1 teste de integração**, 0 falhas.
- `node --check ui/app.js`: passa.
- E2E isolado: criação de perfil local, desbloqueio, navegação pelas nove áreas sem erro de JavaScript, criação/edição de conta, cópia de usuário, emblemas repetidos, automação e Ajustes.
- Fluxo de senha mestra: adicionar senha, bloquear, reabrir com a senha correta e confirmar o retorno ao app.
- Leitura real da LCU: 173 campeões canônicos, 232 amigos, catálogo de desafios com 353 tokens.

### Limitações

- Automação de pick/ban **não foi confirmada dentro de uma seleção de campeões real**; a validação foi de interface e de estado. Hover é o padrão.
- O RSO continua experimental e não foi medido com captcha ou 2FA.
- A troca de banner/crest pode ser recusada pela LCU; o erro é exibido.
- Instalador sem assinatura Authenticode; SmartScreen pode avisar.
- Sem auto-update, telemetria ou sincronização entre máquinas.

[0.2.0]: https://github.com/michaelrobertt/kindred/releases/tag/v0.2.0
## [0.1.0] — 2026-11-30

Primeira versão pública: app desktop Tauri 2 para Windows 10/11 x64, com base local cifrada, painel ao vivo da LCU e identidade visual do perfil.

### Adicionado

#### App desktop

- Shell Tauri 2 com janela 1180×760 (mínimo 980×640), UI HTML/CSS/ESM local, sem bundler e sem telemetria.
- Navegação superior enxuta: Visão geral, Campeões, Partidas, Contas e Ferramentas; indicador de cliente e preferências.
- Tema minimalista inspirado no cliente moderno do League: fundo `#010a13`, painéis `#08141e`, dourado `#c8aa6e`, teal `#0ac8b9`, títulos em Georgia.
- Painel com fase, Riot ID, nível, Solo/Flex, maestria e últimas partidas; estado desconectado explícito e arte local do perfil quando disponível.
- Prévia de identidade com avatar, splash, nome do campeão/skin e três ações (ícone, fundo/skin, banner).
- Modais de identidade com abas, catálogo visual, busca, badges de posse e erro da LCU exibido sem simular sucesso.
- Lista de contas virtualizada, detalhe com proveniência por campo, formulário de criação/edição e ações de copiar/sincronizar/entrar/remover.
- Ferramentas: aceitar ready check, status personalizado, abrir Riot/League, sair e automação opt-in.
- Preferências: auto-lock, limpeza de clipboard, confirmação de login, fallback de clipboard, pasta de dados e lock imediato.

#### Base local e segurança

- Envelope versionado com Argon2id e XChaCha20-Poly1305; nonce e salt aleatórios, header em AAD.
- Modo sem senha mestra com chave de 32 bytes protegida por DPAPI; payload sempre cifrado.
- Senha mestra opcional: adicionar, trocar e remover, com re-cifra e backup.
- Escrita atômica, backups rotativos, ACL restrita ao usuário, zeroize em tipos sensíveis e auto-lock.
- Clipboard limpo após timeout e ao bloquear/fechar, somente se o conteúdo ainda for o segredo do app.
- CSP restritiva, sem script inline, sem CDN e sem assets remotos.
- Teste de integração que varre o binário por marcadores óbvios de segredo.

#### LCU e perfil

- Cliente LCU loopback com lockfile validado por PID, readiness tolerante a 404 autenticado e rejeição de lockfile stale.
- Leitura de summoner, ranked por `queueMap`, maestria, histórico, fase, lobby e champ select.
- Sync de conta vinculado por SHA-256 do PUUID; primeira vinculação exige confirmação.
- Catálogo de ícones, campeões, skins e banners; 173 campeões canônicos após filtrar variantes legadas 6xxxx.
- Troca de ícone e fundo por chamadas LCU reais; banner via PUT da regalia preservando crest.
- Itens não possuídos são mostrados com badge e continuam selecionáveis; a LCU decide e o erro é exibido.

#### Login, dados e CLI

- Login por UI com validação de processo/janela/foco, digitação por scancode/Unicode, fallback de clipboard opt-in, dry-run e hotkey de aborto.
- Backend RSO experimental com testes em LCU falsa; não medido com conta real nesta versão.
- Exportação/importação JSON e CSV, com opção explícita de segredos, merge por e-mail e proteção contra injeção de fórmula.
- CLI com `init`, `add`, `edit`, `list`, `show`, `set-password`, `remove`, `pass`, `sync`, `login`, `logout`, `launch`, `export`, `import`, `backup`, `doctor` e `settings`.

#### Empacotamento

- Instalador Inno Setup por usuário, x64, com **um** atalho na área de trabalho, Menu Iniciar e desinstalador.
- ZIP portátil com app desktop, CLI, README e LICENSE.
- `SHA256SUMS.txt` gerado e verificado pelo script de release.
- CI Windows com fmt, clippy, testes, check do frontend e clippy/test do shell Tauri.
- Documentação PT-BR de recursos, design, segurança, privacidade, ameaças e contribuição.

### Medido

- Login real por UI: **1/1**, sem captcha/2FA.
- Summoner nível 94, 165 campeões possuídos na resposta bruta (173 canônicos após deduplicação), 110 entradas de maestria, 6 partidas.
- Solo/Duo e Flex lidos de `queueMap`; perfil, ícone, fundo e regalia lidos da LCU.
- Instalador instalado, desinstalado e reinstalado; um atalho confirmado.
- 37 testes unitários + 1 teste de integração, 0 falhas.

### Limitações

- RSO real, captcha, 2FA, DPI 150%/200%, Windows 11 e monitores mistos não medidos.
- Escrita de banner e de itens não possuídos não tem repetição de teste real; a LCU pode recusar.
- Seleção visual de crest/emblema não implementada; a troca de banner preserva o crest atual.
- “Lembrar neste dispositivo” existe como módulo/setting, mas não está ligado ao login.
- Instalador sem assinatura Authenticode; SmartScreen pode avisar.
- Sem benchmark de 100+ contas, sem auditoria externa e sem auto-update.
- Automação pode contrariar os Termos da Riot; uso por conta e risco.

[0.1.0]: https://github.com/michaelrobertt/kindred/releases/tag/v0.1.0
