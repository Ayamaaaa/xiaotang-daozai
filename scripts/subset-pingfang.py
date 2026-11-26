"""把苹方（PingFang SC）子集化为界面常用字，编进 exe 作为中文字体。

SF Pro 没有中文字形，界面正文全部回退到微软雅黑——那是 Windows 的默认观感，
看不出字体被换过。苹方是 Apple 的中文字体，和 SF Pro 是官方搭配。

子集只收 GB2312 全表 + 常用符号（约 7000 字）。生僻字由 theme.rs 里紧随其后的
系统微软雅黑兜底，所以不会出现豆腐块，只是那些字的风格会退回雅黑。
"""

from __future__ import annotations

import pathlib

from fontTools import subset

ROOT = pathlib.Path(__file__).resolve().parent.parent
# 项目自带一份苹方（苹方字体/），优先用它，保证换台机器也能重现同样的子集；
# 没放的话退回系统字体目录。
FONT_DIRS = [ROOT / "苹方字体", pathlib.Path("C:/Windows/Fonts")]
TARGET = ROOT / "assets" / "fonts"


def gb2312_chars() -> set[str]:
    """GB2312 全表：符号区、一级汉字 3755、二级汉字 3008。"""
    chars: set[str] = set()
    for hi in range(0xA1, 0xF8):
        for lo in range(0xA1, 0xFF):
            try:
                chars.add(bytes([hi, lo]).decode("gb2312"))
            except UnicodeDecodeError:
                continue
    return chars


def unicode_ranges() -> list[tuple[int, int]]:
    """字符集之外还要的区段：标点、货币、箭头、数学、几何、全角、温度。"""
    return [
        (0x0020, 0x007E),  # ASCII
        (0x00A0, 0x00FF),  # Latin-1：° ± × ÷ 等
        (0x2000, 0x206F),  # 通用标点：— … ‘ ’ “ ” •
        (0x20A0, 0x20CF),  # 货币：¥ €
        (0x2103, 0x2109),  # ℃ ℉
        (0x2190, 0x21FF),  # 箭头
        (0x2200, 0x22FF),  # 数学符号
        (0x2460, 0x24FF),  # 带圈数字与字母
        (0x2500, 0x257F),  # 制表符
        (0x25A0, 0x25FF),  # 几何图形：● ▸
        (0x2600, 0x27BF),  # 杂项符号：★ ✓ ♪
        (0x3000, 0x303F),  # CJK 标点：　、。《》【】
        (0xFF00, 0xFFEF),  # 全角形式：Ａ１：？！（）
    ]


FACES = [
    ("Regular", "PingFangSC-Regular.ttf"),
    ("Medium", "PingFangSC-Medium.ttf"),
    ("Bold", "PingFangSC-Bold.ttf"),
]


def find_face(weight: str) -> pathlib.Path:
    """按字重找源文件：项目目录里的名字带 `_0` 后缀（复制时重名加的）。"""
    for base in FONT_DIRS:
        if not base.exists():
            continue
        hits = sorted(base.glob(f"PingFang *{weight}*.ttf"))
        if hits:
            return hits[0]
    raise SystemExit(f"找不到苹方 {weight}：已查 {[str(d) for d in FONT_DIRS]}")


def main() -> None:
    TARGET.mkdir(parents=True, exist_ok=True)
    chars = gb2312_chars()
    unicodes: set[int] = {ord(c) for c in chars}
    for a, b in unicode_ranges():
        unicodes.update(range(a, b + 1))

    for weight, target_name in FACES:
        source = find_face(weight)
        options = subset.Options()
        options.layout_features = ["*"]
        options.name_IDs = ["*"]
        options.name_legacy = True
        options.notdef_outline = True
        options.recalc_bounds = True
        options.drop_tables += ["DSIG"]
        # 区段里有些码位苹方本来就没有（emoji 等），交给回退链，不要报错。
        options.ignore_missing_unicodes = True
        options.ignore_missing_glyphs = True
        font = subset.load_font(str(source), options)
        subsetter = subset.Subsetter(options=options)
        subsetter.populate(unicodes=sorted(unicodes))
        subsetter.subset(font)
        output = TARGET / target_name
        subset.save_font(font, str(output), options)
        kept = len(font.getBestCmap())
        font.close()
        print(f"{source.name} -> {output.name}  {output.stat().st_size / 1024 / 1024:.2f} MB  ({kept} 字形)")


if __name__ == "__main__":
    main()
