# Design — KINDRED 0.3.0

> **Status:** direção implementada na interface Tauri atual. A referência é uma ferramenta de perfil e desempenho para League — densa, escura e escaneável —, sem copiar assets, textos ou layout exato da Riot.

## 1. Princípios

1. **O jogo primeiro.** A abertura é o painel ao vivo. Contas, automação e ajustes são áreas separadas.
2. **Uma barra lateral fixa.** Navegação por área, sempre visível, com contagem de contas, atalhos e estado de proteção no rodapé.
3. **Densidade legível.** Números e nomes importam; rótulos pequenos em maiúsculas organizam sem competir com o dado.
4. **Arte só quando existe.** Splash, ícones de campeão, ranks e emblemas vêm dos assets locais; o webview não baixa imagens.
5. **Estado honesto.** Desconectado, desatualizado e desconhecido são explícitos. Erro da LCU é mostrado, não convertido em sucesso.
6. **Segredo não aparece.** A senha nunca é renderizada; o backend não devolve a senha ao frontend depois de gravar.

## 2. Estrutura

```text
+-----------+--------------------------------------------------------+
| KINDRED   | Visao geral   [PATCH 16.23] [LCU conectada]   busca  + |
|           +--------------------------------------------------------+
| JOGAR     | JOGAR / VISAO GERAL                                    |
| Visao     | Visao geral                              [Atualizar]   |
| Campeoes  | Dados lidos da LCU local. Nada e enviado.               |
| Partidas  | +----------------------+ +---------------------------+ |
| CONTA     | | perfil + ranks       | | historico / sessao        | |
| Contas    | +----------------------+ +---------------------------+ |
| Amigos    | +----------------------+ +---------------------------+ |
| UTILITARIOS | | Solo/Duo e Flex    | | pick/ban e atalhos        | |
| Perfil    | +----------------------+ +---------------------------+ |
| Automacao |                                                        |
| Ferramentas|                                                       |
| SISTEMA   |                                                        |
| Sobre     |                                                        |
| Ajustes   |                                                        |
+-----------+--------------------------------------------------------+
| Protegido | KINDRED 0.3.0          LCU consultada ha 0s             |
+-----------+--------------------------------------------------------+
```

- **Sidebar 232 px:** marca, grupos JOGAR/CONTA/UTILITÁRIOS/SISTEMA, badges de contagem e cartão de proteção. Utilitários contém Perfil, Automação e Ferramentas, nessa ordem; Sobre e Ajustes ficam em Sistema.
- **Topbar 58 px:** seção atual, patch, conexão com a LCU, busca global e avatar.
- **Conteúdo:** grid de 12 colunas; cartões de 12 px de raio, borda de 1 px e sombra discreta.
- **Contas:** lista à esquerda, detalhe com proveniência à direita; em telas estreitas, uma coluna.
- **Automação:** trava mestre, estado da seleção, próxima ação e prioridades por rota em dois painéis.
- **Statusbar:** versão e idade da última consulta; ações destrutivas pedem confirmação.

## 3. Tokens

| Token | Valor | Uso |
|---|---|---|
| `--bg` | `#07080a` | fundo da janela |
| `--surface` | `#0e1013` | cards e listas |
| `--raised` | `#15181d` | estados elevados e entradas |
| `--border` | `#242a31` | divisórias e contornos |
| `--text` | `#f4f6f8` | texto principal |
| `--muted` | `#8d96a3` | texto secundário |
| `--lime` | `#c8ff3d` | ação primária, ativo, foco |
| `--violet` | `#8b5cf6` | destaque de desafio |
| `--win` | `#4aa3ff` | vitória |
| `--loss` | `#ff5d6c` | derrota e erro |
| `--radius` | `12px` | cards, modais e botões |

Tipografia: **Manrope** (variável, embarcada) para toda a interface; números usam `font-variant-numeric: tabular-nums`.

## 4. Componentes e estados

- **Navegação:** item ativo com fundo lima translúcido, barra à esquerda e texto claro; ícones lineares.
- **Botões:** primário lima sólido com texto escuro; secundário com contorno; perigo em vermelho translúcido.
- **Cards:** rótulo em maiúsculas de 9–10 px, título de 18–22 px e uma ação no canto.
- **Modal:** overlay escuro, painel de 12 px, foco no primeiro campo, `Esc` fecha e `Enter` confirma.
- **Badges:** posse, vitória/derrota, rank e tag usam cor + texto; nenhum estado depende só de cor.
- **Estados vazios:** uma frase e uma ação, sem ilustrações gigantes.
- **Emblemas e títulos:** três slots de emblema com 353 tokens e repetição permitida; títulos da conta, ambos com busca, filtro por raridade e estado de posse.
- **Visual de elo:** prévia com seletor de elo/divisão/PDL e três modos (sessão, temporizado, permanente); o rank real permanece visível.
- **Sobre:** autor, links externos e cartão de atualização com estados verificado, em dia, disponível e sem conexão.

## 5. Acessibilidade e DPI

- Contraste alto; foco visível em botões, inputs, abas e cartões clicáveis.
- `aria-label` em botões somente-ícone; diálogos usam `role="dialog"` e `aria-modal`.
- Layout testado em 1320×840 e 1100×700. DPI 150%/200% e monitores mistos **não foram medidos**.
- Transições curtas e respeito a `prefers-reduced-motion`.

## 6. O que não é

- Não é uma réplica do cliente da Riot nem se apresenta como afiliado.
- Não é um injetor de plugins: não carrega PenguLoader, overlay ou código no jogo.
- A automação de pick/ban é opt-in e opera apenas pela LCU local; **Pick + confirmar** é o padrão e o hover é opcional.
- Não há tema claro, mobile ou web. O alvo é Windows 10/11 x64.
