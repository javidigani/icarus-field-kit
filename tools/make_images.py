"""Makes the app's small pictures from the 1280 x 640 repo images: make_images.py <folder with the PNG files>"""
import pathlib, sys
from PIL import Image

out = pathlib.Path(__file__).parent.parent / "ui" / "images"
out.mkdir(exist_ok=True)
for png in pathlib.Path(sys.argv[1]).glob("*.png"):
    size = (1280, 640) if png.stem == "mod-manager" else (432, 216)  # three times the size in the list
    Image.open(png).convert("RGB").resize(size, Image.LANCZOS).save(out / f"{png.stem}.jpg", quality=88, optimize=True)
