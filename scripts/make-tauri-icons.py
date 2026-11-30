from pathlib import Path
from PIL import Image

root = Path(__file__).resolve().parent.parent
source = Image.open(root / 'assets' / 'branding' / 'riftvault-icon.png').convert('RGBA')
out = root / 'src-tauri' / 'icons'
out.mkdir(parents=True, exist_ok=True)
for name, size in [('32x32.png', 32), ('128x128.png', 128), ('128x128@2x.png', 256), ('icon.png', 512)]:
    image = source.resize((size, size), Image.Resampling.LANCZOS)
    image.save(out / name)
source.save(out / 'icon.ico', sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
print('icons:', ', '.join(sorted(p.name for p in out.iterdir())))
