import math
import os
import struct
import zlib

S = 512
SS = 2  # 超采样倍数

BG_TOP = (0x28, 0x34, 0x52)
BG_BOT = (0x0c, 0x0f, 0x16)
ACCENT = (0x35, 0x84, 0xE4)
TOP = (0xFF, 0xFF, 0xFF)
LEFT = (0xC9, 0xDC, 0xF7)
RIGHT = (0x8F, 0xB6, 0xEC)
ARROW = (0x2B, 0x6F, 0xD6)


def lerp(a, b, t):
    return a + (b - a) * t


def clamp(v, lo, hi):
    return lo if v < lo else hi if v > hi else v


def sd_round_rect(px, py, cx, cy, hw, hh, r):
    qx = abs(px - cx) - (hw - r)
    qy = abs(py - cy) - (hh - r)
    ax = max(qx, 0.0)
    ay = max(qy, 0.0)
    return math.hypot(ax, ay) + min(max(qx, qy), 0.0) - r


def point_in_poly(x, y, poly):
    inside = False
    n = len(poly)
    j = n - 1
    for i in range(n):
        xi, yi = poly[i]
        xj, yj = poly[j]
        if ((yi > y) != (yj > y)) and (x < (xj - xi) * (y - yi) / (yj - yi) + xi):
            inside = not inside
        j = i
    return inside


CX = S * 0.5
CY = S * 0.505
W = S * 0.295
H = S * 0.150
DEP = S * 0.255
TOP_Y = CY - DEP

T = (CX, TOP_Y - H)
R = (CX + W, TOP_Y)
C = (CX, TOP_Y + H)
L = (CX - W, TOP_Y)
BOT = TOP_Y + H + DEP

TOP_FACE = [T, R, C, L]
LEFT_FACE = [L, C, (CX, BOT), (CX - W, TOP_Y + DEP)]
RIGHT_FACE = [R, C, (CX, BOT), (CX + W, TOP_Y + DEP)]

AW = S * 0.030
AH = S * 0.078
A_TOP = TOP_Y - S * 0.088
A_MID = TOP_Y + S * 0.012
ARROW_POLY = [
    (CX - AW, A_TOP),
    (CX + AW, A_TOP),
    (CX + AW, A_MID),
    (CX + AH, A_MID),
    (CX, A_MID + AH),
    (CX - AH, A_MID),
    (CX - AW, A_MID),
]


def sample(x, y):
    d = sd_round_rect(x, y, S / 2, S / 2, S / 2 - 6, S / 2 - 6, S * 0.225)
    if d > 0:
        return (0.0, 0.0, 0.0, 0.0)

    t = clamp(y / S, 0.0, 1.0)
    r = lerp(BG_TOP[0], BG_BOT[0], t)
    g = lerp(BG_TOP[1], BG_BOT[1], t)
    b = lerp(BG_TOP[2], BG_BOT[2], t)

    # 中心偏上的柔光
    dist = math.hypot(x - S * 0.5, y - S * 0.38)
    glow = math.exp(-((dist / (S * 0.44)) ** 2)) * 0.38
    r = lerp(r, ACCENT[0], glow)
    g = lerp(g, ACCENT[1], glow)
    b = lerp(b, ACCENT[2], glow)

    # 等距立方体
    if point_in_poly(x, y, TOP_FACE):
        r, g, b = TOP
    elif point_in_poly(x, y, LEFT_FACE):
        r, g, b = LEFT
    elif point_in_poly(x, y, RIGHT_FACE):
        r, g, b = RIGHT

    if point_in_poly(x, y, ARROW_POLY):
        r, g, b = ARROW

    # 边缘描边，避免深色背景直接切边
    if -2.0 < d <= 0.0:
        k = 0.18 * (1.0 + d / 2.0)
        r = lerp(r, 255, k)
        g = lerp(g, 255, k)
        b = lerp(b, 255, k)

    return (r, g, b, 255.0)


def render(size):
    img = []
    scale = size / S
    for py in range(size):
        row = []
        for px in range(size):
            acc = [0.0, 0.0, 0.0, 0.0]
            for sy in range(SS):
                for sx in range(SS):
                    x = (px + (sx + 0.5) / SS) / scale
                    y = (py + (sy + 0.5) / SS) / scale
                    c = sample(x, y)
                    acc[0] += c[0]
                    acc[1] += c[1]
                    acc[2] += c[2]
                    acc[3] += c[3]
            n = SS * SS
            row.append(
                (
                    int(clamp(acc[0] / n, 0, 255)),
                    int(clamp(acc[1] / n, 0, 255)),
                    int(clamp(acc[2] / n, 0, 255)),
                    int(clamp(acc[3] / n, 0, 255)),
                )
            )
        img.append(row)
    return img


def downscale(img, factor):
    h = len(img)
    w = len(img[0])
    nh = h // factor
    nw = w // factor
    out = []
    for y in range(nh):
        row = []
        for x in range(nw):
            r = g = b = a = 0
            for dy in range(factor):
                for dx in range(factor):
                    p = img[y * factor + dy][x * factor + dx]
                    r += p[0]
                    g += p[1]
                    b += p[2]
                    a += p[3]
            n = factor * factor
            row.append((r // n, g // n, b // n, a // n))
        out.append(row)
    return out


def write_png(path, img):
    h = len(img)
    w = len(img[0])
    raw = bytearray()
    for row in img:
        raw.append(0)
        for p in row:
            raw.extend(p)
    def chunk(tag, data):
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )
    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )
    with open(path, "wb") as f:
        f.write(png)


base = render(S)
out = os.path.join(os.path.dirname(__file__), "../app/src-tauri/icons")
os.makedirs(out, exist_ok=True)
write_png(os.path.join(out, "icon.png"), base)
write_png(os.path.join(out, "128x128.png"), downscale(base, 4))
write_png(os.path.join(out, "32x32.png"), downscale(base, 16))
print("icons written to", os.path.abspath(out))
