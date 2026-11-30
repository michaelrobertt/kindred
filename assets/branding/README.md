# Identidade visual do KINDRED

O símbolo é um **K** monolítico: haste branca e diagonais lima sobre um quadrado escuro arredondado. É original e não usa arte, logotipo ou fonte da Riot Games.

| Arquivo | Uso |
|---|---|
| `ui/assets/branding/kindred-mark.svg` | marca usada na interface, no boot e nos avatares padrão |
| `ui/assets/branding/champion-silhouette.svg` | silhueta neutra quando a LCU não fornece o campeão |
| `src-tauri/icons/icon.ico` | executável e instalador (16–256 px) |
| `src-tauri/icons/icon.png` | fonte 512 × 512 usada pelo bundler |
| `src-tauri/icons/*.png` | tamanhos exigidos pelo bundle Tauri/Windows Store |

Paleta: fundo `#07080a`, superfície `#0e1013`, texto `#f4f6f8`, lima `#c8ff3d`, violeta `#8b5cf6`.

Os ícones são versionados prontos em `src-tauri/icons/`; não há script de geração no repositório. Ao trocar a marca, mantenha o SVG e o PNG 512 × 512 sincronizados e regenere o ICO com `npx tauri icon <png>`.

Os ícones lineares da interface ficam em `ui/assets/icons/` e foram gerados com a skill [generate-icons](https://github.com/sergiobanhos/generate-icons), licença MIT.
