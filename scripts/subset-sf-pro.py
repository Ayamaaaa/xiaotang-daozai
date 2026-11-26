#!/usr/bin/env python3
"""把 SF Pro 子集化成拉丁 + 符号子集，输出到 assets/fonts/。

岛仔的界面文字以中文为主，中日韩藏维文字形由系统字体回退链提供，
SF Pro 只负责拉丁字母、数字与符号。原文件每档约 6 MB，
子集化后每档约 100 KB，六个字重合计不到 1 MB。

用法：python scripts/subset-sf-pro.py
"""
from __future__ import annotations

import pathlib

from fontTools import subset
from fontTools.ttLib import TTFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
SOURCE = ROOT / "SF Pro Fonts"
TARGET = ROOT / "assets" / "fonts"

# 界面里实际用到的拉丁与符号范围。
# 中文/韩文/藏文/阿拉伯文/emoji 不在子集内，由 theme.rs 的回退链提供。
UNICODES = [
    (0x0020, 0x007E),  # ASCII
    (0x00A0, 0x00FF),  # Latin-1 Supplement：¥ § © « ® ° ² ³ · ¹ » × ÷ à ì ù
    (0x0100, 0x017F),  # Latin Extended-A：İ
    (0x2000, 0x206F),  # 通用标点：– — ‘ ’ “ ” • … ‹ › ′
    (0x20A0, 0x20CF),  # 货币：€
    (0x2100, 0x214F),  # 类字母：™
    (0x2190, 0x21FF),  # 箭头：← ↑ → ↓ ↔ ↗
    (0x2200, 0x22FF),  # 数学：− ≈ ≤ ≥
    (0x2460, 0x24FF),  # 带圈字母：ⓘ
    (0x2500, 0x257F),  # 制表符：│
    (0x25A0, 0x25FF),  # 几何图形：▦ ▾ ●
    (0x2600, 0x27BF),  # 杂项符号与装饰：⚠ ✓
]

FACES = [
    ("SF-Pro-Text-Regular.otf", "SFPro-Text-Regular.otf"),
    ("SF-Pro-Text-Semibold.otf", "SFPro-Text-Semibold.otf"),
    ("SF-Pro-Text-Bold.otf", "SFPro-Text-Bold.otf"),
    ("SF-Pro-Display-Regular.otf", "SFPro-Display-Regular.otf"),
    ("SF-Pro-Display-Semibold.otf", "SFPro-Display-Semibold.otf"),
    ("SF-Pro-Display-Bold.otf", "SFPro-Display-Bold.otf"),
]

# 小号正文用等宽数字（tnum），大号展示用比例数字。
# egui 的排版不做 OpenType 特性替换，GSUB 里的 tnum 永远不会生效，
# 所以等宽字形必须在这里直接替换进 cmap：
# - Text 档换成等宽数字后，时钟的秒数不再改变占位宽度（否则顶栏宽度逐秒抖动）。
# - Display 档保留比例数字（比等宽窄），额度环里的数字才不会挤出圆环。
TABULAR_FIGURES = {"SFPro-Text-Regular.otf", "SFPro-Text-Semibold.otf", "SFPro-Text-Bold.otf"}


def wanted_codepoints(cmap: dict[int, str]) -> list[int]:
    """请求范围与字体实际 cmap 的交集。

    SF Pro 不含 ⓘ ▦ ▾ 等字形，交集会把它们剔除，由回退链里的系统字体提供。
    """
    out: list[int] = []
    for start, end in UNICODES:
        for codepoint in range(start, end + 1):
            if codepoint in cmap:
                out.append(codepoint)
    return out


def use_tabular_figures(font: TTFont) -> int:
    """把数字改指向 tnum（等宽）字形，直接改 cmap 里的字形名。

    ab_glyph 只按 cmap 取字形、不跑 GSUB，字体自带的 tnum 特性用不上；
    这里把等价替换固化进 cmap，渲染层就能拿到等宽数字。
    """
    gsub = font["GSUB"].table
    mapping: dict[str, str] = {}
    for record in gsub.FeatureList.FeatureRecord:
        if record.FeatureTag != "tnum":
            continue
        for index in record.Feature.LookupListIndex:
            for subtable in gsub.LookupList.Lookup[index].SubTable:
                mapping.update(getattr(subtable, "mapping", {}))
    if not mapping:
        return 0
    glyphs = set(font.getGlyphOrder())
    cmap = font.getBestCmap()
    changed = 0
    for codepoint in range(0x30, 0x3A):  # 0-9
        glyph = cmap.get(codepoint)
        tabular = mapping.get(glyph) if glyph else None
        if tabular and tabular in glyphs:
            cmap[codepoint] = tabular
            changed += 1
    return changed


def main() -> None:
    TARGET.mkdir(parents=True, exist_ok=True)
    for source_name, target_name in FACES:
        source = SOURCE / source_name
        if not source.exists():
            raise SystemExit(f"缺少源字体：{source}")
        with TTFont(source, lazy=True) as probe:
            codepoints = wanted_codepoints(probe.getBestCmap())
        options = subset.Options()
        options.layout_features = ["*"]
        options.name_IDs = ["*"]
        options.name_legacy = True
        options.notdef_outline = True
        options.recalc_bounds = True
        options.drop_tables += ["DSIG"]
        font = subset.load_font(str(source), options)
        subsetter = subset.Subsetter(options=options)
        subsetter.populate(unicodes=codepoints)
        subsetter.subset(font)
        tabular = 0
        if target_name in TABULAR_FIGURES:
            tabular = use_tabular_figures(font)
        output = TARGET / target_name
        subset.save_font(font, str(output), options)
        font.close()
        print(
            f"{source_name} -> {output.name}  "
            f"{output.stat().st_size / 1024:.1f} KB  {len(codepoints)} 个字形"
            + (f"  {tabular} 个等宽数字" if tabular else "")
        )


if __name__ == "__main__":
    main()
