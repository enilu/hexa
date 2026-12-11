"""Render the Hexa shield/check vector as a multi-resolution Windows icon."""
from pathlib import Path
from PIL import Image, ImageDraw

root = Path(__file__).resolve().parents[1]
output = root / 'apps/windows/resources'
output.mkdir(parents=True, exist_ok=True)
scale = 4
image = Image.new('RGBA', (256 * scale, 256 * scale))
draw = ImageDraw.Draw(image)
def points(values): return [(x * scale, y * scale) for x, y in values]
draw.rounded_rectangle((8 * scale, 8 * scale, 248 * scale, 248 * scale), radius=54 * scale, fill='#27644E')
def curve(a, b, c, d):
    return [((1-t)**3*a[0]+3*(1-t)**2*t*b[0]+3*(1-t)*t*t*c[0]+t**3*d[0],
             (1-t)**3*a[1]+3*(1-t)**2*t*b[1]+3*(1-t)*t*t*c[1]+t**3*d[1]) for t in [n/40 for n in range(41)]]
shield = [(128, 57), (72, 82), (72, 127)]
shield += curve((72,127),(72,166),(128,198),(128,198))
shield += curve((128,198),(128,198),(184,166),(184,127))
shield += [(184,82),(128,57)]
draw.polygon(points(shield), fill='#F3F7EC')
inner = [(128,67),(81,88),(81,127)]
inner += curve((81,127),(81,158),(128,187),(128,187))
inner += curve((128,187),(128,187),(175,158),(175,127))
inner += [(175,88),(128,67)]
draw.polygon(points(inner), fill='#27644E')
check = [(104,128),(121,145),(154,109)]
draw.line(points(check), fill='#F3F7EC', width=10 * scale, joint='curve')
for x, y in [check[0],check[-1]]:
    draw.ellipse(((x-5)*scale,(y-5)*scale,(x+5)*scale,(y+5)*scale), fill='#F3F7EC')
image.resize((512,512), Image.Resampling.LANCZOS).save(output/'hexa.png')
image.resize((256,256), Image.Resampling.LANCZOS).save(output/'hexa.ico', sizes=[(s,s) for s in (16,20,24,32,40,48,64,128,256)])
print(output/'hexa.ico')
