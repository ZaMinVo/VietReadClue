"""20 ảnh giả lập trang sách, 4 nhóm điều kiện, mỗi nhóm 5 ảnh. Hạt giống cố định."""
import json, random, sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter, ImageFont

FONTS = ["Times New Roman", "Arial", "Georgia", "Verdana", "Tahoma"]
GROUPS = ["scan", "nghieng-bong", "mo-nhieu", "xa-meo"]


def page(text, font):
    image = Image.new("L", (1600, 2000), 246)
    draw, lines, line = ImageDraw.Draw(image), [], ""
    for word in text.split():
        candidate = f"{line} {word}".strip()
        if draw.textlength(candidate, font=font) > 1360:
            lines.append(line)
            line = word
        else:
            line = candidate
    lines.append(line)
    for index, value in enumerate(lines):
        draw.text((120, 140 + index * 66), value, font=font, fill=28)
    # Cắt sát phần có chữ như khi chụp một đoạn trong sách.
    return image.crop((0, 0, 1600, min(2000, 140 + len(lines) * 66 + 140)))


def require_glyphs(font, text):
    """Phông thiếu chữ sẽ vẽ ô vuông: khi đó ảnh hỏng, không phải OCR sai."""
    missing = bytes(font.getmask("\uffff"))
    for char in sorted(set(text) - {" "}):
        mask = font.getmask(char)
        if bytes(mask) == missing:
            raise SystemExit(f"{font.getname()[0]} thiếu chữ {char!r}")


def degrade(image, group, rng):
    width, height = image.size
    if group != "scan":
        shade = Image.linear_gradient("L").resize((height, width)).rotate(90, expand=True)
        image = Image.composite(image, ImageEnhance.Brightness(image).enhance(0.6), shade)
        angle = rng.uniform(1.0, 3.5) * rng.choice([-1, 1])
        image = image.rotate(angle, resample=Image.BICUBIC, expand=True, fillcolor=110)
    if group == "xa-meo":
        width, height = image.size
        dx, dy = width * 0.05, height * 0.03
        quad = (0, 0, dx, height, width - dx, height - dy, width, dy)
        image = image.transform(image.size, Image.QUAD, quad, resample=Image.BICUBIC, fillcolor=110)
        image = image.resize((int(width * 0.55), int(height * 0.55)), Image.BILINEAR)
    if group == "mo-nhieu":
        image = image.filter(ImageFilter.GaussianBlur(1.6))
        noise = Image.effect_noise(image.size, 28)
        image = Image.blend(image, noise, 0.14)
        image = ImageEnhance.Contrast(image).enhance(1.05)
    return image


def main(out):
    out.mkdir(parents=True, exist_ok=True)
    passages = json.loads(Path(__file__).with_name("corpus").joinpath("passages.json").read_text())
    truth = {}
    for index in range(20):
        rng = random.Random(1000 + index)
        random.seed(2000 + index)
        group = GROUPS[index // 5]
        text = passages[index % 10]
        name = FONTS[index % len(FONTS)]
        font = ImageFont.truetype(f"/System/Library/Fonts/Supplemental/{name}.ttf", 40)
        require_glyphs(font, text)
        file = f"img{index + 1:02d}-{group}.jpg"
        degrade(page(text, font), group, rng).save(out / file, quality=92 if group == "scan" else 60)
        truth[file] = text
    out.joinpath("truth-images.json").write_text(json.dumps(truth, ensure_ascii=False, indent=1))


main(Path(sys.argv[1]))
