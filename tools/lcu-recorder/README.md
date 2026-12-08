# lcu-recorder

Gravador redigido da LCU para transformar champ selects **reais** em fixtures
de teste. Ferramenta de desenvolvimento: não entra no instalador do KINDRED e
não escreve nada na LCU (só `GET` e inscrição no WebSocket).

Por que existe: a automação de champ select nunca foi testada contra um champ
select de verdade. O único fixture (`tests/fixtures/lcu/champ-select.json`) foi
escrito à mão. Este gravador captura o que a LCU realmente envia, sem deixar
dados pessoais irem para o repositório.

## O que ele grava

Um arquivo JSONL por captura, uma linha por registro, com `seq` (ordem) e `ms`
(relógio monotônico desde o início):

| `t` | conteúdo |
| --- | --- |
| `meta` | rótulo do cenário, versão do formato e da política de redação, opções |
| `client` | build da LCU (`/system/v1/builds`), região, subprotocolo do handshake |
| `ws` | evento `[8, topic, {uri, eventType, data}]` cuja URI está na allowlist |
| `wamp` | outros frames WAMP (welcome, erro) |
| `snap` | `GET` periódico (padrão 1 s) de `gameflow-phase` e `champ-select/v1/session`, gravado só quando muda |
| `note` | o que você digitou no console durante a captura |
| `disconnect` / `waiting` | buracos na captura, explícitos |
| `end` | eventos por URI, **formas** das URIs descartadas, estatísticas da redação |

Assina o firehose `OnJsonApiEvent` e filtra por prefixo de URI (`/lol-champ-select/`,
`/lol-champ-select-legacy/`, `/lol-lobby-team-builder/`, `/lol-gameflow/`,
`/lol-lobby/`, `/lol-matchmaking/`). Assim nenhum endpoint relevante de nome
desconhecido fica de fora, e chat, tokens e lista de amigos nunca chegam ao disco:
deles fica só a forma (`/lol-chat/v1/conversations/{id}/messages: 3`). Isso
mostra se a allowlist está deixando passar algo útil.

## Redação (política v1)

Acontece em memória, antes de escrever:

1. **Segredos** (chaves com `password`, `token`, `jwt`, `cookie`, `ticket`,
   `entitlement`...) viram `"<redacted>"`. Booleanos ficam.
2. **Identidades** (`puuid`, `summonerId`, `accountId`, `gameName`, `tagLine`,
   `gameId`, ids de chat...) viram um pseudônimo HMAC-SHA256 **do mesmo tipo**:
   número continua número (inteiro em [1, 2^52]), `0` continua `0` (bot/vazio),
   `""` continua `""`, string vira `pz-xxxxxxxxxx`. O mesmo jogador tem o mesmo
   pseudônimo durante toda a captura, inclusive dentro de URIs.
3. **Padrões** em qualquer outra string: JWT, UUID, JID `@pvp.net` e blobs de
   32+ caracteres.

A chave do HMAC é aleatória por captura e nunca é gravada: não dá para
reverter nem cruzar duas capturas. Campos que o parser usa (`cellId`,
`championId`, `championPickIntent`, `assignedPosition`, `actions`, `bans`,
`localPlayerCellId`, `timer`, `trades`, `benchChampions`) ficam intactos.

## Uso (Windows, com o cliente aberto)

```powershell
cd tools\lcu-recorder
cargo build --release
$rec = ".\target\release\lcu-recorder.exe"

# 1x por patch: o esquema que a própria build declara
& $rec help-dump --out ..\..\captures

# Uma captura por cenário do checklist (docs/CAPTURE-CHECKLIST.md)
& $rec record --label draft-normal --out ..\..\captures
#   digite notas + Enter durante a partida ("hover lee", "troca pedida")
#   q + Enter para parar

# Portão de vazamento: código 1 se achar algo. Passe seu Riot ID e login.
& $rec verify ..\..\captures\<arquivo>.jsonl --forbid "SeuNome" --forbid "SuaTag" --forbid "seulogin"

# Linha do tempo + consistência WebSocket x REST
& $rec summarize ..\..\captures\<arquivo>.jsonl

# Campos vistos x campos declarados no /help
& $rec schema-check ..\..\captures\<arquivo>.jsonl ..\..\captures\lcu-help-<build>.json

# Formato "um frame por linha" para os testes de replay do motor
& $rec frames ..\..\captures\<arquivo>.jsonl --out <destino>.jsonl
```

`--lockfile <caminho>` se o League não estiver em `C:\Riot Games\League of Legends`.
`--wamp-subprotocol` se o handshake for recusado sem ele.

## O que confere o resultado (sem depender de quem escreveu o código)

- **O próprio cliente:** `summarize` compara cada snapshot REST com o estado
  reconstruído do WebSocket. Se não bater, trocar polling por eventos perde estado.
- **O contrato declarado pela Riot:** `schema-check` compara os campos
  capturados com os tipos de `/help?format=Full` da build instalada.
- **Suas notas:** o que você digitou durante a partida aparece na linha do
  tempo ao lado dos eventos; tem de bater com o que aconteceu na tela.
- **Um scanner de segredos independente:** além do `verify`, rode
  `gitleaks detect --no-git --source captures` antes de versionar.
- **O parser do app:** capturas em `tests/fixtures/lcu/captures/*.jsonl` passam
  por `parse_champ_select_state` no teste
  `real_champ_select_captures_satisfy_parser_invariants` (CI no Windows).

## Testes

```bash
cargo test --manifest-path tools/lcu-recorder/Cargo.toml
```

Inclui um teste ponta a ponta contra uma LCU falsa em loopback (handshake com
Basic auth, inscrição WAMP, eventos com segredos, snapshots, notas, senha errada).

## Limites conhecidos

- O formato de `/help?format=Full` não é documentado; o `schema-check` é
  tolerante, mas se a Riot mudar o formato ele avisa que não achou tipos.
- O certificado da LCU é aceito sem validação, como no app, mas só para
  `127.0.0.1`/`localhost` (o destino é recusado fora de loopback).
- Ctrl+C perde só o registro `end`; cada linha é gravada com flush imediato.
- Pseudônimos numéricos podem, por acaso, coincidir com um ID real de outra
  pessoa; não identificam ninguém, mas não use-os para buscar jogadores.
