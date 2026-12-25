"""Crea le icone PNG e ICO dall'SVG: python3 tools/icone.py (servono cairosvg e pillow)."""
import io, cairosvg
from PIL import Image
r = lambda n: Image.open(io.BytesIO(cairosvg.svg2png(url="assets/boxmisura.svg", output_width=n, output_height=n)))
r(256).save("assets/boxmisura.png"); r(512).save("assets/boxmisura-512.png")
r(256).save("assets/boxmisura.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
