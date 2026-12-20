"""Makes setup/scorpion.ico, the setup's icon, from logo/scorpion.webp.

Run it again only when the logo changes; it needs Pillow (pip install pillow), the setup does not.
"""

import pathlib

from PIL import Image

here = pathlib.Path(__file__).resolve().parent
picture = Image.open(here / "scorpion.webp").convert("RGB")
# Only the shield, without most of the black around it.
box = picture.convert("L").point(lambda v: 255 if v > 60 else 0).getbbox()
side = max(box[2] - box[0], box[3] - box[1]) + 24
x, y = (box[0] + box[2] - side) // 2, (box[1] + box[3] - side) // 2
picture = picture.crop((x, y, x + side, y + side))
picture = picture.resize((256, 256), Image.Resampling.LANCZOS)
picture.save(here.parent / "setup" / "scorpion.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
