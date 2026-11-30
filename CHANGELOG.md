# Changelog

Todas as mudanças relevantes deste projeto são registradas aqui. O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o versionamento segue [SemVer](https://semver.org/lang/pt-BR/).

## [0.1.0] — 2026-11-30

Primeira versão pública: app desktop Tauri 2 para Windows 10/11 x64, com cofre cifrado, painel ao vivo da LCU e identidade visual do perfil.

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

#### Cofre e segurança

- Envelope versionado com Argon2id e XChaCha20-Poly1305; nonce e salt aleatórios, header em AAD.
- Modo sem senha mestra com chave de 32 bytes protegida por DPAPI; payload sempre cifrado.
- Senha mestra opcional: adicionar, trocar e remover, com re-cifra e backup.
- Escrita atômica, backups rotativos, ACL restrita ao usuário, zeroize em tipos sensíveis e auto-lock.
- Clipboard limpo após timeout e ao bloquear/fechar, somente se o conteúdo ainda for o segredo do RiftVault.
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

- Instalador Inno Setup por usuário em `%LOCALAPPDATA%\Programs\RiftVault`, x64, com **um** atalho na área de trabalho, Menu Iniciar e desinstalador.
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

[0.1.0]: https://github.com/michaelrobertt/riftvault/releases/tag/v0.1.0
