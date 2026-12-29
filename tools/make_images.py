"""Makes the app's small pictures from the 1280 x 640 repo images: make_images.py <folder with the PNG files>"""
import pathlib, sys
from PIL import Image

out = pathlib.Path(__file__).parent.parent / "ui" / "images"
out.mkdir(exist_ok=True)
for png in pathlib.Path(sys.argv[1]).glob("*.png"):
    size = (1280, 640) if png.stem == "mod-manager" else (432, 216)  # three times the size in the list
    Image.open(png).convert("RGB").resize(size, Image.LANCZOS).save(out / f"{png.stem}.jpg", quality=88, optimize=True)


def installer_pictures(whole):
    """The installer's two pictures, in the sizes Windows installers use, put together from the manager's image."""
    def part(box, width):
        piece = whole.crop(box)
        return piece.resize((width, round(piece.height * width / piece.width)), Image.LANCZOS)
    title, back = (76, 160, 540, 384), whole.getpixel((20, 600))
    tiles = [(x, y, x + 136, y + 136) for y in (178, 326) for x in (620, 768, 916, 1064)]
    folder = out.parent.parent / "app" / "installer"
    side = Image.new("RGB", (164, 314), back)
    side.paste(part(title, 136), (14, 16))
    for i, tile in enumerate(tiles):
        side.paste(part(tile, 46), (32 + i % 2 * 54, 92 + i // 2 * 54))
    side.save(folder / "sidebar.bmp")
    head = Image.new("RGB", (150, 57), back)
    head.paste(part(title, 92), (6, 7))
    head.paste(part(tiles[-1], 40), (104, 8))
    head.save(folder / "header.bmp")


manager = pathlib.Path(sys.argv[1]) / "mod-manager.png"
if manager.exists():
    installer_pictures(Image.open(manager).convert("RGB"))
