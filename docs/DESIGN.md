# Design — RiftVault 0.1.0

> **Status:** direção implementada na interface Tauri atual. A referência é a estrutura do cliente moderno de League of Legends — navegação superior enxuta, painéis escuros, tipografia serifada nos títulos, dourado como hierarquia e teal como estado — sem copiar assets, textos ou layout exato da Riot.

## 1. Princípios

1. **O jogo primeiro.** A abertura é o painel ao vivo, não uma tela de cofre. Contas são uma aba, não a identidade do produto.
2. **Menos chrome.** Sem barra lateral permanente; uma única navegação superior e uma barra de status discreta. O conteúdo ocupa a largura disponível.
3. **Hierarquia por tipografia e espaço.** Títulos em Georgia, rótulos em Segoe UI/Bahnschrift, corpo em Segoe UI. Dourado para título/ativo; teal para conexão e ação primária.
4. **Arte só quando existe.** O cabeçalho do painel usa o splash do fundo de perfil da LCU quando o cliente está conectado. Sem cliente, fica um fundo sóbrio — nada de arte remota.
5. **Estado honesto.** Desconectado, desatualizado e desconhecido são textos explícitos; erro da LCU é mostrado, não convertido em sucesso.
6. **Segredo não aparece.** A senha nunca é renderizada; o cofre não devolve a senha ao frontend depois de gravar.

## 2. Estrutura

```text
┌────────────────────────────────────────────────────────────────────┐
│ RIFTVAULT   Visão geral  Campeões  Partidas  Contas  Ferramentas  ● │
├────────────────────────────────────────────────────────────────────┤
│ SEU QG NO LEAGUE                                      [Atualizar]  │
│ fase · atualizado há …                                             │
│                                                                    │
│ ┌──────────────────────────────────┐ ┌───────────────────────────┐ │
│ │ Sessão ao vivo                   │ │ Ranqueada Solo            │ │
│ │ Riot ID · nível · fase           │ │ elo · LP · V/D            │ │
│ └──────────────────────────────────┘ └───────────────────────────┘ │
│ ┌───────────────────────┐ ┌───────────────────────┐                │
│ │ Maestria              │ │ Últimas partidas      │                │
│ └───────────────────────┘ └───────────────────────┘                │
│ ┌──────────────────────────────────────────────────────────────┐   │
│ │ Ferramentas rápidas                                          │   │
│ └──────────────────────────────────────────────────────────────┘   │
├────────────────────────────────────────────────────────────────────┤
│ RiftVault 0.1.0                                  LCU há 0s        │
└────────────────────────────────────────────────────────────────────┘
```

- **Topbar 56 px:** marca, cinco abas, um indicador de cliente, preferências e ocultar. Sem ícones decorativos nas abas.
- **Conteúdo:** largura máxima de 1240 px, padding de 24 px; em 980 px a navegação continua visível e o grid do painel passa a uma coluna.
- **Painel:** grid 1,75fr/0,85fr; cards de 4 px de raio, borda de 1 px e nenhum gradiente ornamental.
- **Perfil:** prévia do splash, avatar circular com anel dourado, três botões (ícone, fundo/skin, banner) e um modal com abas.
- **Contas:** lista virtualizada à esquerda, detalhe com proveniência à direita; em telas estreitas, uma coluna.
- **Barra de status:** versão, estado do cofre e idade da última consulta à LCU. O caminho do cofre não ocupa a barra; fica em Preferências.

## 3. Tokens

| Token | Valor | Uso |
|---|---|---|
| `--bg` | `#010a13` | fundo da janela |
| `--panel` | `#08141e` | cards e listas |
| `--panel-alt` | `#0c1a25` | estados elevados |
| `--border` | `#1c2a35` | divisórias e contornos |
| `--text` | `#e7e3d7` | texto principal |
| `--muted` | `#8797a2` | texto secundário |
| `--gold` | `#c8aa6e` | ativo, título, destaque |
| `--gold-bright` | `#f0e6d2` | títulos e texto sobre escuro |
| `--accent` | `#0ac8b9` | conexão, ação primária |
| `--danger` | `#ef6b6b` | erro e derrota |
| `--radius` | `4px` | cards, modais e botões |

Tipografia: **Georgia** para títulos de página e marca; **Segoe UI** para corpo, botões e navegação; **Bahnschrift** apenas onde já existe suporte, com fallback para Segoe UI.

## 4. Componentes e estados

- **Abas:** texto em maiúsculas de 10,5 px, sublinhado dourado de 2 px na ativa. Sem pílulas, sem ícones.
- **Botões:** contorno de 1 px; primário em teal sólido; desabilitado é contorno neutro, nunca um bloco teal.
- **Cards:** título curto e uma única ação. Não há `card-kicker` visível; o contexto vem do título.
- **Modal de identidade:** abas Ícone/Fundo/Banner, conteúdo rolável, rodapé com Fechar. O erro aparece no topo do corpo e substitui o estado de carregamento.
- **Badges de posse:** “não possuído” é um selo discreto; o item continua clicável. A LCU decide e o erro é exibido.
- **Estados vazios:** uma frase e uma ação, sem ilustrações gigantes.

## 5. Acessibilidade e DPI

- Contraste alto entre texto e painéis; foco visível em botões/inputs; `aria-label` no ícone-only e no botão de ocultar.
- Nenhuma informação depende só de cor: conexão tem texto + ponto + tooltip; vitória/derrota tem texto.
- Layout testado em 1180×760 e 980×640. DPI 150%/200% e monitores mistos **não foram medidos** nesta versão.
- O app não usa animações contínuas; transições são curtas e respeitam `prefers-reduced-motion` quando aplicável.

## 6. O que não é

- Não é uma réplica do cliente da Riot, não usa splash/ícones da Riot como assets fixos e não se apresenta como afiliado.
- Não é um painel de automação de fila; a única automação armável é aceitar partida, opt-in.
- Não há tema claro, mobile ou web. O alvo é Windows 10/11 x64.
