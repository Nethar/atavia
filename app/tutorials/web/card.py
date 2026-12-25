"""Obrázek, který ukáže Facebook a chat při sdílení odkazu na web (site/img/sdileni.jpg).

Použití: python3 card.py <složka site>     skládá se z img/vejir.webp, spouští ho shoot.sh
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H = 1200, 630
INTER = "/usr/share/fonts/opentype/inter/Inter-{}.otf"
site = Path(sys.argv[1])


def font(weight, size):
    return ImageFont.truetype(INTER.format(weight), size)


# pozadí: přechod jako na úvodní stránce webu
card = Image.linear_gradient("L").rotate(90).resize((W, H))
card = Image.composite(Image.new("RGB", (W, H), "#dcf3f4"), Image.new("RGB", (W, H), "#e6eeff"), card)

shot = Image.open(site / "img/vejir.webp").convert("RGB")
shot = shot.resize((830, round(830 * shot.height / shot.width)), Image.LANCZOS)
mask = Image.new("L", shot.size)
ImageDraw.Draw(mask).rounded_rectangle((0, 0, *shot.size), 16, fill=255)
at = (530, (H - shot.height) // 2)
shadow = Image.new("L", (W, H))
shadow.paste(mask.point(lambda v: v // 4), (at[0], at[1] + 18))
card.paste("#1b2a55", (0, 0), shadow.filter(ImageFilter.GaussianBlur(24)))
card.paste(shot, at, mask)

# ikona má tmavé rohy, proto se kousek ořízne a zaoblí znovu
logo = Image.open(site / "apple-touch-icon.png").convert("RGB")
cut = round(logo.width * 0.05)
logo = logo.crop((cut, cut, logo.width - cut, logo.height - cut)).resize((84, 84), Image.LANCZOS)
round_logo = Image.new("L", (336, 336))
ImageDraw.Draw(round_logo).rounded_rectangle((0, 0, 335, 335), 88, fill=255)
card.paste(logo, (60, 66), round_logo.resize((84, 84), Image.LANCZOS))

draw = ImageDraw.Draw(card)
draw.multiline_text((60, 176), "Rodokmen\nvaší rodiny,\nzdarma", font=font("ExtraBold", 60), fill="#161b26", spacing=10)
draw.text((60, 424), "Windows, Mac a Linux", font=font("Medium", 30), fill="#4b5565")
draw.text((60, 508), "atavia.nethar.cz", font=font("Bold", 30), fill="#2f6fde")
card.save(site / "img/sdileni.jpg", quality=88, optimize=True)
