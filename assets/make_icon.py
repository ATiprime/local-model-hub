"""生成启动器图标：app.ico（多尺寸）+ app.res（可直接交给 link.exe 的 Win32 资源）。

用法：python make_icon.py
产物：assets/app.ico, assets/app.res
"""
import os
import struct
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
SIZES = [16, 24, 32, 48, 64, 128, 256]
BG = (13, 14, 17, 255)
ACCENT = (120, 148, 255, 255)
ACCENT_DIM = (86, 108, 190, 255)


def draw(size: int) -> Image.Image:
    s = size * 4  # 4 倍超采样后缩小，边缘更干净
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    r = int(s * 0.20)
    d.rounded_rectangle([0, 0, s - 1, s - 1], radius=r, fill=BG)
    # 细边框
    d.rounded_rectangle([0, 0, s - 1, s - 1], radius=r, outline=(38, 40, 46, 255),
                        width=max(1, int(s * 0.012)))
    # 三根圆角竖条：中间高、两侧矮
    bar_w = int(s * 0.105)
    gap = int(s * 0.075)
    total = bar_w * 3 + gap * 2
    x0 = (s - total) // 2
    heights = [0.34, 0.52, 0.42]
    colors = [ACCENT_DIM, ACCENT, ACCENT_DIM]
    for i, (h, c) in enumerate(zip(heights, colors)):
        bw = bar_w
        bh = int(s * h)
        x = x0 + i * (bar_w + gap)
        y = (s - bh) // 2
        d.rounded_rectangle([x, y, x + bw, y + bh], radius=bw // 2, fill=c)
    return img.resize((size, size), Image.LANCZOS)


def build_ico(path: str):
    master = draw(256)
    master.save(path, format="ICO", sizes=[(n, n) for n in SIZES])


def build_res(ico_path: str, res_path: str):
    """按 Win32 .res 格式打包：若干 RT_ICON(3) + 一个 RT_GROUP_ICON(14)。"""
    data = open(ico_path, "rb").read()
    _, itype, count = struct.unpack_from("<HHH", data, 0)
    assert itype == 1, "not an ico"
    entries = []
    for i in range(count):
        w, h, colors, _, planes, bpp, size, offset = struct.unpack_from("<BBBBHHII", data, 6 + i * 16)
        entries.append({"w": w or 256, "h": h or 256, "colors": colors, "planes": planes,
                        "bpp": bpp, "size": size, "offset": offset})
    blobs = [data[e["offset"]: e["offset"] + e["size"]] for e in entries]

    grp = struct.pack("<HHH", 0, 1, count)
    for idx, e in enumerate(entries):
        grp += struct.pack("<BBBBHHIH",
                           e["w"] if e["w"] < 256 else 0,
                           e["h"] if e["h"] < 256 else 0,
                           e["colors"], 0, e["planes"], e["bpp"],
                           e["size"], idx + 1)  # 图标 id 从 1 开始

    def align(b):
        while len(b) % 4:
            b += b"\x00"
        return b

    def header(dsize: int, rtype: int, name_id: int) -> bytes:
        # DataSize, HeaderSize, Type, Name, DataVersion, MemoryFlags, LanguageId,
        # Version, Characteristics
        # 序号型资源：第一个 WORD 为 0xFFFF，第二个 WORD 才是序号
        return struct.pack("<IIIIIHHII", dsize, 0, (rtype << 16) | 0xFFFF, (name_id << 16) | 0xFFFF,
                           0, 0, 0, 0, 0)

    out = b"\x00" * 32  # .res 文件以一条空的资源头开始
    for idx, blob in enumerate(blobs):
        out += header(len(blob), 3, idx + 1) + align(blob)
    out += header(len(grp), 14, 100) + align(grp)
    open(res_path, "wb").write(out)


if __name__ == "__main__":
    os.makedirs(HERE, exist_ok=True)
    ico = os.path.join(HERE, "app.ico")
    res = os.path.join(HERE, "app.res")
    build_ico(ico)
    build_res(ico, res)
    print("ico %d bytes, res %d bytes" % (os.path.getsize(ico), os.path.getsize(res)))
