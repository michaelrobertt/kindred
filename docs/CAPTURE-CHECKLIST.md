# Checklist de capturas de champ select

Objetivo: trocar o fixture escrito à mão por gravações reais de cada situação
que a automação precisa aguentar. Ferramenta: [`tools/lcu-recorder`](../tools/lcu-recorder/README.md).

## Antes de começar (1x por patch)

1. Feche o KINDRED (as capturas de base são sem automação; veja o item 10).
2. Abra o cliente do League e rode `lcu-recorder help-dump --out captures`.
3. Anote seu Riot ID, tag e login: eles vão no `--forbid` do `verify`.

## Para cada captura

1. `lcu-recorder record --label <rótulo> --out captures` **antes** de entrar
   na fila (assim o ready-check e a transição de fases ficam gravados).
2. Durante o champ select, digite notas curtas + Enter no momento em que algo
   acontece: `hover 64`, `travei`, `pedi troca`, `troca aceita`, `deixei o tempo acabar`.
   Elas são a verdade de referência que o `summarize` coloca ao lado dos eventos.
   Não escreva nomes de pessoas nas notas.
3. Pare com `q` + Enter quando a partida carregar (fase `InProgress`) ou o
   champ select acabar.
4. `lcu-recorder verify <arquivo> --forbid "<RiotID>" --forbid "<tag>" --forbid "<login>"`
   tem de sair sem `VAZAMENTO`.
5. `lcu-recorder summarize <arquivo>`: confira a linha do tempo contra o que
   você viu e contra as notas. Preencha a coluna "confere?" abaixo.
6. Se tudo bater, copie para `tests/fixtures/lcu/captures/` (o teste do parser
   pega sozinho) e exporte com `frames` para os testes de replay do motor.

## Cenários

Custo = o que o cenário custa na sua conta. Penalidades segundo o
[suporte da Riot](https://support.riotgames.com/en-us/league-of-legends/gameplay/queue-dodging):
normal 6 min / 30 min / 12 h; ARAM 15 min / 30 min / 12 h; ranqueada igual ao
normal e mais -5/-15 LP. O nível de penalidade some após 24 h sem esquivar e
**esquivas em normal contam para a ranqueada**.

| # | Rótulo | Fila | Como provocar | O que o `summarize` precisa mostrar | Custo | Confere? |
| - | ------ | ---- | ------------- | ----------------------------------- | ----- | -------- |
| 1 | `draft-normal` | Escolha Alternada (Normal Draft) | Jogue normal: hover, ban, pick, trave | fases `PLANNING`/`BAN_PICK`/`FINALIZATION`; suas ações `ban` e `pick` passando de `inProgress=true` a `completed=true` | nenhum | |
| 2 | `ranked-solo` | Ranqueada Solo/Duo | Jogue normal | o mesmo do 1, com `nameVisibilityType` dos aliados; posição atribuída | nenhum (se não esquivar) | |
| 3 | `blind-custom` | Personalizada, modo Escolha às Cegas, com bots | Crie a sala, entre no champ select, escolha | sessão sem ações de `ban`; `theirTeam` sem campeões visíveis | nenhum | |
| 4 | `aram` | ARAM | Jogue normal; use o reroll e pegue algo do banco | `benchEnabled=true`, `banco: [...]` mudando, `allowReroll` | nenhum | |
| 5 | `autofill` | Normal Draft | Oportunista: quando cair fora das suas posições, grave | `eu: posição` diferente das preferências do lobby (registros `/lol-lobby/`) | nenhum | |
| 6 | `trade` | Normal Draft (com amigo em duo) | Depois dos picks, peçam troca de campeão; repita com troca de ordem de pick se aparecer | `trades:` com estados mudando (`SENT`/`RECEIVED`/`ACCEPTED` ou o que a build usar); `trocas observadas >= 1` | nenhum | |
| 7 | `timeout-custom` | Personalizada com bots | Não escolha; deixe o tempo da sua vez acabar | o que acontece com a sua ação quando o timer zera; evento `Delete` da sessão; fase do gameflow seguinte | nenhum | |
| 8 | `timeout-matchmade` | Normal Draft | Igual ao 7, em fila real (só se o 7 não reproduzir o que a automação precisa) | idem, mais a volta para `Lobby`/`None` | 6 min de fila e 1 nível de esquiva por 24 h | |
| 9 | `dodge-outro` | qualquer com champ select | Oportunista: deixe uma gravação longa rodando (`--label sessao-longa`) numa sessão de jogos; quando alguém esquivar, anote `alguém esquivou` | `Delete` da sessão seguido de `gameflow: Matchmaking` (volta para a fila) sem ação sua | nenhum | |
| 10 | `draft-com-kindred` | Personalizada ou Normal Draft | KINDRED aberto com auto-pick ligado; uma vez com a janela visível, outra minimizada | as ações do app aparecem como eventos; compare o tempo entre `inProgress=true` e o pick do app nas duas | o que a automação implica na sua conta (decisão sua) | |

Cobertura mínima para a automação deixar de ser "nunca testada": 1, 2, 4, 6, 7, 9.
O 3 cobre o caminho cego (a fila Escolha às Cegas saiu do matchmaking no patch
13.22; hoje só existe em personalizada). O 10 mede o risco de
temporizador do webview estrangulado com a janela minimizada.

## O que fazer com o resultado

- `schema-check <captura> captures/lcu-help-<build>.json`: campos "vistos mas não
  declarados" e "declarados mas nunca vistos" viram issues contra o parser.
- `WebSocket x REST: N/M snapshots batem` abaixo de M/M em qualquer captura
  significa que o WebSocket sozinho não reproduz o estado; não remova o
  polling até entender a divergência listada.
- Capture de novo os cenários 1, 4 e 6 a cada patch grande; diffs do
  `help-dump` entre builds mostram o que mudou.
