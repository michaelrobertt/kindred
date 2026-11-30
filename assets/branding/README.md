# Identidade visual do RiftVault

O símbolo é um cofre circular original: aro verde, três raios e cubo central sobre um
quadrado escuro arredondado. Não usa arte, logotipo ou fonte da Riot Games.

| Arquivo | Uso |
|---|---|
| `riftvault-icon.svg` | fonte vetorial, 1024 × 1024 |
| `riftvault-icon.png` | PNG 1024 × 1024 |
| `riftvault-icon-256.png` | PNG 256 × 256, usado na documentação |
| `riftvault-icon.ico` | 16, 24, 32, 48, 64, 128 e 256 px; executável e instalador |

Cores planejadas para a GUI (a implementação anterior usava estes tokens; **não há `src/gui/` no workspace atual**): fundo `#0D1117`/`#171D24`, aro `#3FB950`, aro interno `#2E8B3D`, texto `#E6EDF3`, borda `#29313A`.

Regenerar o PNG e o ICO (requer Pillow):

```powershell
python scripts/generate-app-icon.py
```

O SVG é a fonte visual; mantenha-o sincronizado com o desenho do script. O ícone de
interface e o pacote de 44 ícones lineares ficam em `assets/icons/` e foram gerados com a
skill [generate-icons](https://github.com/sergiobanhos/generate-icons), licença MIT; os
desenhos produzidos pertencem ao RiftVault.
