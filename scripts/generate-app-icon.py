#!/usr/bin/env python3
"""Gera o ícone do aplicativo RiftVault (PNG 1024 e ICO multi-resolução).

Requer Pillow. O desenho é original e usa a paleta de src/gui/theme.rs.
"""
from __future__ import annotations

import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'assets' / 'branding'
S = 2048


def sc(value: float) -> int:
    return round(value * S / 1024)


def rounded_mask(size: int, radius: int) -> Image.Image:
    mask = Image.new('L', (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size - 1, size - 1), radius=radius, fill=255)
    return mask


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    img = Image.new('RGBA', (S, S), (0, 0, 0, 0))

    # Fundo com gradiente vertical sutil, recortado por um quadrado arredondado.
    gradient = Image.new('RGBA', (S, S))
    gp = gradient.load()
    top = (23, 29, 36)
    bottom = (9, 13, 18)
    for y in range(S):
        t = y / (S - 1)
        color = tuple(round(top[i] * (1 - t) + bottom[i] * t) for i in range(3)) + (255,)
        for x in range(S):
            gp[x, y] = color
    mask = rounded_mask(S, sc(190))
    img.paste(gradient, (0, 0), mask)

    d = ImageDraw.Draw(img)
    # Brilho verde atrás do disco, sem borda dura.
    glow = Image.new('RGBA', (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(glow).ellipse(
        (sc(190), sc(220), sc(834), sc(864)), fill=(63, 185, 80, 48)
    )
    glow = glow.filter(ImageFilter.GaussianBlur(sc(90)))
    img.alpha_composite(Image.composite(glow, Image.new('RGBA', (S, S)), mask))
    d = ImageDraw.Draw(img)

    # Aro externo e aro interno do cofre.
    d.ellipse((sc(232), sc(232), sc(792), sc(792)), outline=(63, 185, 80, 255), width=sc(42))
    d.ellipse((sc(310), sc(310), sc(714), sc(714)), outline=(46, 139, 61, 235), width=sc(16))

    # Parafusos nos quatro diagonais.
    for angle in (45, 135, 225, 315):
        cx = 512 + 322 * math.cos(math.radians(angle))
        cy = 512 + 322 * math.sin(math.radians(angle))
        r = sc(17)
        d.ellipse((sc(cx) - r, sc(cy) - r, sc(cx) + r, sc(cy) + r), fill=(230, 237, 243, 255))

    # Três raios e o cubo central.
    for angle in (270, 30, 150):
        a = math.radians(angle)
        x1 = 512 + 96 * math.cos(a)
        y1 = 512 + 96 * math.sin(a)
        x2 = 512 + 286 * math.cos(a)
        y2 = 512 + 286 * math.sin(a)
        d.line((sc(x1), sc(y1), sc(x2), sc(y2)), fill=(63, 185, 80, 255), width=sc(34))
    d.ellipse((sc(426), sc(426), sc(598), sc(598)), fill=(13, 17, 23, 255), outline=(63, 185, 80, 255), width=sc(24))
    d.ellipse((sc(494), sc(494), sc(530), sc(530)), fill=(230, 237, 243, 255))

    # Borda discreta para separar o ícone de fundos escuros.
    d.rounded_rectangle((sc(28), sc(28), sc(996), sc(996)), radius=sc(166), outline=(41, 49, 58, 255), width=sc(12))

    master = img.resize((1024, 1024), Image.Resampling.LANCZOS)
    master.save(OUT / 'riftvault-icon.png')
    master.resize((256, 256), Image.Resampling.LANCZOS).save(OUT / 'riftvault-icon-256.png')
    master.save(
        OUT / 'riftvault-icon.ico',
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )


if __name__ == '__main__':
    main()
