"""YOUlauncher's icon (1.0.2): the grass-topped cube with its rocket, from assets/icons/logo-source.webp.

Crops the logo to a rounded square around the cube, then writes every size the launcher, its
installer, the engine and the site use. Needs Pillow (`pip install pillow`).
"""
import pathlib
from PIL import Image, ImageDraw

root = pathlib.Path(__file__).resolve().parent.parent
src = Image.open(root / "assets/icons/logo-source.webp").convert("RGBA")
w, h = src.size
# The cube fills about the middle 60 % of the picture: keep a margin of its own background.
side = int(min(w, h) * 0.74)
left, top = (w - side) // 2, (h - side) // 2
tile = src.crop((left, top, left + side, top + side))
mask = Image.new("L", tile.size, 0)
ImageDraw.Draw(mask).rounded_rectangle((0, 0, side - 1, side - 1), radius=int(side * 0.22), fill=255)
tile.putalpha(mask)


def sized(px):
    return tile.resize((px, px), Image.LANCZOS)


icons = root / "assets/icons"
for px in (32, 64, 128, 256, 512):
    sized(px).save(icons / f"youlauncher-{px}.png")
ico_sizes = [(s, s) for s in (16, 24, 32, 48, 64, 128, 256)]
sized(256).save(icons / "youlauncher.ico", sizes=ico_sizes)
sized(256).save(root / "engine/packaging/icons/youlauncher.ico", sizes=ico_sizes)
sized(64).save(root / "engine/crates/horizon-theme/icons/youlauncher-64.png")
sized(64).save(root / "site/img/youlauncher-64.png")
sized(256).save(root / "site/img/youlauncher-256.png")
print("icons written")
