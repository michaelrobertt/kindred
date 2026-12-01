# Funcionalidades — KINDRED 0.3.0

> **Regra:** “implementado” significa que existe código no workspace e o caminho principal foi compilado/testado nesta versão. Não significa que toda variação real foi medida. Onde não houve medição real, o estado é **NÃO MEDIDO**. Nenhum item futuro é apresentado como pronto.

## 1. Estado da suíte

- `cargo fmt --all --check`: passa.
- `cargo clippy --all-targets --all-features -- -D warnings`: passa na raiz.
- `cargo test`: **68 testes unitários + 1 teste de integração** (`tests/binary_strings.rs`), 0 falhas.
- `cargo test --manifest-path src-tauri/Cargo.toml`: 0 testes no momento; o shell Tauri é fino.
- E2E isolado com WebView2/CDP: nove áreas, criação e edição de conta, cópia de usuário, emblemas repetidos, automação e senha mestra. A interface desta versão foi revisada com backend simulado nas dez áreas, incluindo Sobre e atualizações.
- `node --check ui/app.js`: passa.
- Testes manuais: login real **1/1** (sem captcha/2FA), leitura de perfil/ranked/maestria/histórico, troca de ícone e fundo, instalador/atalho/desinstalador.

## 2. Painel e dados

| Recurso | Estado | Observação |
|---|---|---|
| Sessão ao vivo (fase, Riot ID, nível, ícone) | **IMPLEMENTADO** | LCU local; estado desconectado explícito |
| Ranqueada Solo e Flex (elo, LP, V/D) | **IMPLEMENTADO** | `queueMap`, não `highestRankedEntry` |
| Maestria e pool de campeões | **IMPLEMENTADO** | Top de maestria; página com a coleção |
| Histórico recente | **IMPLEMENTADO** | 6 partidas medidas; formato aninhado `games.games` |
| Proveniência e idade do dado | **IMPLEMENTADO** | Cada campo sincronizado guarda origem/horário |
| Auto-refresh do painel | **IMPLEMENTADO** | Poll da LCU; intervalo configurável |
| Substituição de dados ausentes por zero | **NUNCA** | Campo ausente é “desconhecido”/“sem dados” |
| 100+ contas com lista virtualizada | **IMPLEMENTADO no código; sem benchmark publicado** | A lista renderiza apenas a janela visível |

## 3. Armazenamento local e contas

| Recurso | Estado | Observação |
|---|---|---|
| Criar base local com senha mestra | **IMPLEMENTADO** | Argon2id; recusa senha vazia ou base existente |
| Abrir com senha ou modo sem senha | **IMPLEMENTADO** | Chave de dispositivo DPAPI no modo sem senha |
| Adicionar/editar/remover conta | **IMPLEMENTADO** | UI + CLI; usuário Riot + senha; remoção exige confirmação |
| Senha mestra opcional | **IMPLEMENTADO** | Adicionar, trocar e remover; re-cifra com backup |
| Criptografia autenticada | **IMPLEMENTADO** | XChaCha20-Poly1305; header em AAD; versão validada |
| Escrita atômica + backups | **IMPLEMENTADO** | Temp + sync + rename; gerações de backup |
| ACL restrita ao usuário | **IMPLEMENTADO** | Cofre, backups e exportações; a pasta em si não é endurecida |
| Auto-lock | **IMPLEMENTADO** | Poll de inatividade; lock sem senha é tela de privacidade |
| Clipboard limpo | **IMPLEMENTADO** | Copiar usuário ou senha; só limpa se o conteúdo ainda for o valor copiado, também ao bloquear/fechar |
| Import/export JSON e CSV | **IMPLEMENTADO** | Exportar sem segredos por padrão; com segredos exige confirmação |
| Busca por rótulo/e-mail/UUID | **IMPLEMENTADO** | Rótulo duplicado exige UUID |
| Sincronizar conta com a LCU | **IMPLEMENTADO** | Exige vínculo por hash do PUUID; não vincula ao Riot ID |
| Lembrar senha mestra via DPAPI | **PARCIAL** | Fluxo na tela de desbloqueio e setting existem; falta medir reabertura após reinício |

## 4. Identidade visual

| Recurso | Estado | Observação |
|---|---|---|
| Selecionar ícone por imagem | **IMPLEMENTADO** | Catálogo da LCU; badge de atual |
| Selecionar fundo por campeão e skin | **IMPLEMENTADO** | Grade visual com splash/tile; busca |
| Selecionar banner por imagem | **IMPLEMENTADO** | Catálogo da LCU; badge de posse |
| Itens não possuídos | **SELECIONÁVEIS** | Não são filtrados nem desabilitados; a LCU pode recusar e o erro é exibido |
| Trocar ícone/fundo | **MEDIDO** | Escrita real e releitura do perfil |
| Trocar banner | **IMPLEMENTADO; escrita real não repetida nesta revisão** | PUT do objeto completo, preservando crest |
| Selecionar crest/emblema | **NÃO IMPLEMENTADO** | Catálogo visual não confirmado; a UI diz que o crest é preservado |
| Prévia de identidade no painel | **IMPLEMENTADO** | Splash, avatar circular e nome do fundo |
| Título de desafio da conta | **IMPLEMENTADO; seleção real NÃO MEDIDA** | Catálogo LCU, busca, filtro por raridade, posse e remoção |
| Visual de elo/PDL | **IMPLEMENTADO** | Só visual; prévia e modos sessão, temporizado e permanente. O rank real não é alterado |
| Filtros de raridade em emblemas e títulos | **IMPLEMENTADO** | Comum, Raro, Épico e Lendário; combinam com a busca |
| Presença e disponibilidade no Perfil | **IMPLEMENTADO** | Antes em Ferramentas; agora em Utilitários › Perfil |

## 5. Login, ferramentas e integrações

| Recurso | Estado | Observação |
|---|---|---|
| Login por UI do Riot Client | **IMPLEMENTADO; 1 execução real** | Foco validado, senha por scancode/Unicode, submissão |
| Fallback por clipboard | **EXPERIMENTAL, opt-in** | `--allow-clipboard`; limpeza posterior |
| RSO local | **EXPERIMENTAL** | Testado com LCU falsa, não com conta real |
| Atalho de pânico | **IMPLEMENTADO** | Interrompe a automação; não é um kill-switch do cliente |
| Dry-run | **IMPLEMENTADO** | Valida foco/plano sem digitar |
| Abrir Riot/League | **IMPLEMENTADO** | `launch`/botões; não mede sucesso do login |
| Logout | **IMPLEMENTADO** | Exige confirmação |
| Aceitar partida | **IMPLEMENTADO, opt-in** | Só age em `ReadyCheck`; sem auto-honor/requeue |
| Automação de pick/ban | **IMPLEMENTADO; seleção real NÃO MEDIDA** | Trava mestre; **Pick + confirmar** é o padrão, hover é opcional; confirmação só no turno do jogador |
| Prioridades por rota e fallback | **IMPLEMENTADO** | Cada rota tem lista ordenada; fallback preenche autofill |
| Estado ao vivo do champ select | **IMPLEMENTADO** | Fase, campeão, ação, turno e timer da LCU |
| Log local da automação | **IMPLEMENTADO** | Registra decisões e erros sem token da LCU |
| Status personalizado | **IMPLEMENTADO** | LCU local |
| Injeção de plugin/PenguLoader | **AUSENTE** | Não baixa, não carrega, não altera binários |
| Riot API oficial | **AUSENTE** | Nenhuma chave, nenhuma chamada remota |
| Discord RPC | **AUSENTE** | Sem SDK, sem presença |
| Telemetria/auto-update | **AUSENTE** | Sem analytics e sem auto-update; a checagem de versão é manual, via API pública do GitHub |

## 6. Empacotamento

| Recurso | Estado | Observação |
|---|---|---|
| Instalador x64 por usuário | **IMPLEMENTADO localmente** | NSIS; um atalho na área de trabalho + menu Iniciar + desinstalador |
| ZIP portátil | **IMPLEMENTADO** | App desktop, CLI, README e LICENSE |
| SHA-256 | **IMPLEMENTADO** | `SHA256SUMS.txt` gerado no build |
| Assinatura Authenticode | **AUSENTE** | SmartScreen pode avisar; conferir hash |
| CI | **IMPLEMENTADO** | fmt/clippy/test e build; release workflow publica artefatos |
| Publicação no GitHub | **PENDENTE até o push desta versão** | O repositório/URL do README será o alvo do release |

## 7. Limitações explícitas

- RSO real, captcha, 2FA, DPI >100%, Windows 11 e monitores mistos **não foram medidos**.
- A escrita de itens não possuídos depende da LCU; não há garantia de aceitação.
- A troca de banner preserva o crest/emblema atual; a seleção visual de crest não está exposta.
- Automação de pick/ban não foi confirmada em uma seleção real; o padrão é **Pick + confirmar**, com hover opcional.
- Não há benchmark de 100+ contas nem de memória do webview.
- O instalador não é assinado.
- Automação pode contrariar os Termos da Riot; use por sua conta e risco.
