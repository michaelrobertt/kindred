# Capacidades e evidências — KINDRED 0.3.0

> **O que este documento é:** o que o produto faz hoje e o que foi realmente medido nesta máquina Windows 10 22H2 (build 19045, x64). Não é roadmap nem benchmark.
> **Data da revisão:** 2026-12-01. **Regra:** ausência de medição aparece como **NÃO MEDIDO**; ausência de código aparece como **NÃO IMPLEMENTADO**.
> **Privacidade:** nomes, Riot IDs, PUUIDs, tokens de lockfile e credenciais não são reproduzidos aqui.

## 1. Produto

KINDRED é um app desktop Tauri 2 com núcleo Rust e interface HTML/CSS/ESM local. As contas são um módulo; a tela inicial é o painel ao vivo do League.

| Área | Estado | Evidência |
|---|---|---|
| App desktop Tauri para Windows x64 | **IMPLEMENTADO** | `src-tauri/`, build MSVC; UI embutida via `frontendDist` |
| Base local cifrada com ou sem senha mestra | **IMPLEMENTADO** | Argon2id + XChaCha20-Poly1305; chave de dispositivo de 32 bytes protegida por DPAPI quando não há senha |
| Contas com Riot ID, servidor, nível, elo e proveniência | **IMPLEMENTADO** | `src/model.rs`, `src/service.rs`, UI de contas |
| Sincronização LCU por conta | **IMPLEMENTADO** | `src/lcu/sync.rs`; vínculo por hash do PUUID, não por Riot ID |
| Automação de pick/ban | **IMPLEMENTADO; seleção real NÃO MEDIDA** | Prioridades por rota, fallback, hover/confirmar e trava mestre; validado por testes e interface |
| Login automatizado no Riot Client | **IMPLEMENTADO, com 1 medição real** | `src/login/`; uma tentativa autorizada terminou com a home do Riot; sem captcha/2FA nessa amostra |
| RSO local | **EXPERIMENTAL** | Código e testes com LCU falsa; não medido em conta real nesta revisão |
| Identidade visual do perfil | **IMPLEMENTADO; escrita real parcialmente medida** | Ícone e fundo via LCU; banners com preservação de crest; título, visual de elo e filtros de raridade; ver §3 |
| Importação/exportação JSON e CSV | **IMPLEMENTADO** | `src/transfer.rs`; CSV protegido contra injeção de fórmula |
| CLI | **IMPLEMENTADO** | `riftvault init/add/edit/list/show/set-password/remove/pass/sync/login/logout/launch/export/import/backup/doctor/settings` |
| Instalador e portátil | **IMPLEMENTADO localmente** | NSIS por usuário, um atalho na área de trabalho; ZIP com app + CLI + README + LICENSE |
| Telemetria / nuvem | **AUSENTE POR DESIGN** | Nenhum cliente de analytics; CSP restritiva; LCU apenas em loopback. Checagem de releases no GitHub é explícita e não envia dados da conta |
| Checagem de atualizações | **IMPLEMENTADO; rede real NÃO MEDIDA** | `api.github.com`, timeout de 10 s, comparação de versão e link para o navegador padrão |

## 2. Medições reais da LCU

Medições feitas antes da redesign, no cliente desta máquina, com redaction:

- Summoner nível **94**, ícone **6481**, Riot ID presente; `displayName` vazio no endpoint.
- **165** campeões possuídos e **110** entradas de maestria.
- Após o redesign: **173** campeões canônicos, **232** amigos e **353** tokens de desafio no catálogo; três slots de emblema com suporte a tokens repetidos.
- Histórico: **6** partidas, no formato aninhado `games.games`.
- Solo/Duo **EMERALD I, 65 LP, 17V/19D**; Flex **EMERALD I, 85 LP, 32V/18D**.
- Fase observada: **Lobby** e **ReadyCheck** em sessões distintas.
- Perfil: `backgroundSkinId=22076`; regalia com `bannerType=1`, `crestType=1`, `selectedPrestigeCrest=3`.
- `/lol-champions/v1/owned-champions-minimal` retornou entradas duplicadas por ID; o backend agora deduplica antes de montar a grade visual.
- Lockfile stale é rejeitado quando o PID não existe; a UI mostra cliente fechado, não dados inventados.

Endpoints usados para perfil: `/lol-summoner/v1/current-summoner`, `/lol-summoner/v1/current-summoner/summoner-profile`, `/lol-regalia/v2/current-summoner/regalia`, `/lol-regalia/v3/inventory/REGALIA_BANNER`, assets `/lol-game-data/assets/...`.

## 3. Escrita cosmética: o que foi confirmado

| Ação | Estado | Observação |
|---|---|---|
| Trocar ícone de invocador | **MEDIDO** | `PUT /lol-summoner/v1/current-summoner/icon`; UI relê o perfil após aplicar |
| Trocar fundo do perfil por campeão/skin | **MEDIDO** | `POST /lol-summoner/v1/current-summoner/summoner-profile` com `{"key":"backgroundSkinId","value":<id>}` |
| Escolher banner visualmente | **IMPLEMENTADO; escrita não repetida nesta revisão** | `GET/PUT /lol-regalia/v2/current-summoner/regalia`; PUT envia o objeto completo e preserva o crest atual |
| Escolher skin não possuída | **IMPLEMENTADO como tentativa** | A LCU decide; erro é exibido, sem simular sucesso |
| Escolher banner não possuído | **IMPLEMENTADO como tentativa** | Itens marcados com badge; não são filtrados |
| Escolher título de desafio | **IMPLEMENTADO; seleção real NÃO MEDIDA** | Catálogo e preferências da LCU; busca, filtro por raridade e remoção |
| Escolher crest/emblema | **NÃO IMPLEMENTADO** | O catálogo visual de crest não foi confirmado; a seleção de banner preserva o crest |
| Trocar regalia por challenge preferences | **NÃO MEDIDO** | `POST /lol-challenges/v1/update-player-preferences` existe, mas o mapeamento visual de crest não foi validado |

## 4. Limites e não medidos

- **Windows 11, DPI 150%/200% e monitores mistos:** não medidos; o ambiente é 100% DPI.
- **RSO real:** não medido; o login por UI é o caminho com uma execução real.
- **Captcha, 2FA e “Are you still there?”:** não fazem parte da amostra de 1 login.
- **Unowned cosmetics:** a LCU pode recusar; nenhuma taxa de sucesso é afirmada.
- **Crest/emblema visual:** não implementado.
- **Desempenho com 100+ contas:** a lista é virtualizada, mas não há benchmark publicado.
- **Assinatura Authenticode:** o instalador não é assinado; hashes SHA-256 são publicados.
- **Termos da Riot:** automação pode contrariar os Termos de Serviço; o uso é por conta e risco do usuário.

## 5. Testes executados

`cargo fmt --all --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test` e `node --check ui/app.js` passaram no workspace. A suíte raiz soma **68 testes unitários + 1 teste de integração de strings do binário**; o crate Tauri tem **1 teste da comparação de versões do atualizador**. Isso não substitui os testes manuais de instalador, login e escrita cosmética.
