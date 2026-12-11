import sys
from PIL import Image
src, dst = sys.argv[1], sys.argv[2]
def page(p): return Image.open(f"{src}/page{p}.png").convert("RGB")
def x2(p, h): return page(p).crop((0, 0, 640, h)).resize((1280, 2 * h), Image.NEAREST)
panels = {
    "1_gun_view_dusk": x2(0, 360),
    "2_range_ladder": page(3),
    "3_range_ladder_far_x3": page(3).crop((470, 588, 870, 662)).resize((1200, 222), Image.NEAREST),
    "4_deck_view": x2(2, 360),
    "5_kit_guns_crew_ships": x2(4, 480),
    "6_kit_effects": x2(5, 400),
    "7_gun_view_night": x2(1, 360),
}
gap = 12
H = sum(im.height for im in panels.values()) + gap * (len(panels) + 1)
sheet = Image.new("RGB", (1280, H), (13, 14, 24))
y = gap
for name, im in panels.items():
    sheet.paste(im, ((1280 - im.width) // 2, y))
    y += im.height + gap
    im.save(f"{dst}/{name}.png")
sheet.save(f"{dst}/preview.png", optimize=True)
print(sheet.size)
