//! 配色、字体与字号。
//!
//! 字体：拉丁/数字用 SF Pro（Text 三档 + Display 三档，编进 exe），
//! 维语连写回退到 Segoe UI（它独占阿拉伯字母的「表现形式」字形，SF Pro 没有阿拉伯字形），
//! 中文回退到微软雅黑 UI，韩文回退到 Malgun Gothic，藏文回退到微软喜马拉雅体。
//! 三档字重：常规 / 半粗 / 粗。
//! 数字形状两套：Text 档是等宽数字（顶栏秒数不抖动），Display 档是比例数字（大数字更窄）。
//! 非 Windows（开发机、录屏）按 `DAOZAI_FONT_DIR` → 常见系统路径依次查找
//! 度量兼容的 Selawik 与 Noto Sans SC。

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId};
use std::path::{Path, PathBuf};
use std::sync::Arc;

// ---------- 颜色（原版逐像素取色，少量为审美微调） ----------
pub const RED: Color32 = Color32::from_rgb(242, 48, 70);
pub const RED_TOP: Color32 = Color32::from_rgb(253, 104, 92);
pub const BLUE: Color32 = Color32::from_rgb(62, 172, 248);
/// “已连接”蓝：蓝牙连接提醒和无电量设备的连接环共用，不在电量的绿黄橙红里。
pub const LINK: Color32 = Color32::from_rgb(10, 132, 255);
pub const LINK_SOFT: Color32 = Color32::from_rgb(90, 169, 255);
pub const BLUE_DEEP: Color32 = Color32::from_rgb(13, 69, 128);
pub const CYAN: Color32 = Color32::from_rgb(102, 219, 255);
pub const SOFT_GREEN: Color32 = Color32::from_rgb(118, 196, 151);
pub const GREEN: Color32 = Color32::from_rgb(48, 209, 88);
/// 健康页「久坐」模式的主色（与喝水的蓝成对）。
pub const SIT_GREEN: Color32 = Color32::from_rgb(70, 200, 125);
pub const CHARGE: Color32 = Color32::from_rgb(33, 235, 84);
pub const WHITE: Color32 = Color32::WHITE;
pub const GRAY: Color32 = Color32::from_rgb(178, 178, 186);
pub const DIM: Color32 = Color32::from_rgb(142, 142, 153);
pub const BTN: Color32 = Color32::from_rgb(40, 40, 43);
pub const BTN_HOVER: Color32 = Color32::from_rgb(56, 56, 60);
pub const CARD: Color32 = Color32::from_rgb(22, 22, 24);
pub const TRACK: Color32 = Color32::from_rgb(36, 36, 39);
pub const ARROW_BG: Color32 = Color32::from_rgb(48, 48, 51);
pub const WATER_TRACK: Color32 = Color32::from_rgb(15, 38, 64);
pub const YELLOW: Color32 = Color32::from_rgb(255, 196, 61);
/// 无线设备电量 10–19%：介于黄色“一般”和红色“即将耗尽”之间。
pub const ORANGE: Color32 = Color32::from_rgb(255, 138, 61);

pub fn alpha_blue(a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(BLUE.r(), BLUE.g(), BLUE.b(), (255.0 * a) as u8)
}

/// 字重档位。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum W {
    Regular,
    Semibold,
    Bold,
}

/// 大字号用 SF Pro Display：SF Pro 按光学尺寸分 Text / Display 两套，
/// Display 的字面更大更饱满，只给大字号用。
/// 阈值卡在 15.6 是三处排版约束挤出来的，改动前先想清楚：
/// - 药丸时钟 15.5pt 必须留在 Text 档：Text 的数字做了等宽处理，顶栏秒数才不会每秒改变占位宽度；
/// - 额度环的「100%」在 22pt：Display 的比例数字比 Text 的等宽数字窄约 15%，用 Text 会顶到环上；
/// - 邮件验证码在 23pt 量宽、缩到约 15.7pt 绘制：缩完必须还在 Display 档，换成 Text 字会变宽、挤进邮件列表。
/// 所以阈值只能落在 15.5 与 15.7 之间。
const DISPLAY_MIN_SIZE: f32 = 15.6;

pub fn font(size: f32, w: W) -> FontId {
    if size >= DISPLAY_MIN_SIZE {
        return match w {
            W::Regular => FontId::new(size, FontFamily::Name("display".into())),
            W::Semibold => FontId::new(size, FontFamily::Name("display-semibold".into())),
            W::Bold => FontId::new(size, FontFamily::Name("display-bold".into())),
        };
    }
    match w {
        W::Regular => FontId::proportional(size),
        W::Semibold => FontId::new(size, FontFamily::Name("semibold".into())),
        W::Bold => FontId::new(size, FontFamily::Name("bold".into())),
    }
}

/// 字号表（逻辑点）。汉字天然比拉丁字母「显大」，中文字号单独一套，
/// 让两种文字的视觉重量一致，而不是硬把墨高压到拉丁大写高度。
pub mod size {
    pub const TITLE: f32 = 14.5; // 页标题（中文）
    pub const DATE: f32 = 11.0; // 顶栏日期
    pub const CLOCK: f32 = 12.5; // 顶栏时钟
    pub const PILL_CLOCK: f32 = 15.5; // 药丸时钟
    pub const HERO: f32 = 29.0; // 大数字（25:00 / 0.1 / 0/0）
    pub const BODY: f32 = 11.5; // 正文、按钮
    pub const SMALL: f32 = 11.0; // 说明
    pub const TINY: f32 = 10.0; // 脚注、坐标轴
}

struct Face {
    path: PathBuf,
    index: u32,
}

fn find(cands: &[(&str, u32)], dirs: &[PathBuf]) -> Option<Face> {
    for (name, index) in cands {
        let p = Path::new(name);
        if p.is_absolute() && p.exists() {
            return Some(Face { path: p.to_path_buf(), index: *index });
        }
        for d in dirs {
            let q = d.join(name);
            if q.exists() {
                return Some(Face { path: q, index: *index });
            }
        }
    }
    None
}

fn font_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(d) = std::env::var("DAOZAI_FONT_DIR") {
        v.push(PathBuf::from(d));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            v.push(d.join("fonts"));
        }
    }
    v.push(PathBuf::from("assets/fonts"));
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    v.push(PathBuf::from(windir).join("Fonts"));
    for d in [
        "/usr/share/fonts/google-noto-cjk",
        "/usr/share/fonts/opentype/noto",
        "/usr/share/fonts/noto-cjk",
        "/usr/share/fonts/truetype",
    ] {
        v.push(PathBuf::from(d));
    }
    v
}

/// 装载三档字重。每档 = 拉丁字体 + 中文回退 + 韩文回退；缺哪个就跳过，最后兜底 egui 内置字体。
pub fn load_fonts(ctx: &egui::Context) {
    ctx.set_fonts(shared_fonts().clone());
}

#[cfg(feature = "sdk-js")]
pub(crate) fn sync_canvas_fonts(
    ctx: &egui::Context,
    active: std::collections::BTreeMap<String, Arc<FontData>>,
) {
    let changed = ctx.data_mut(|data| {
        let previous = data.get_temp_mut_or_default::<std::collections::BTreeMap<String, Arc<FontData>>>(
            egui::Id::new("canvas-fonts-active"),
        );
        if previous.len() == active.len() && active.iter().all(|(name, font)| {
            previous.get(name).is_some_and(|installed| Arc::ptr_eq(installed, font))
        }) {
            return false;
        }
        *previous = active.clone();
        true
    });
    if changed {
        let mut definitions = ctx.fonts(|fonts| fonts.lock().fonts.definitions().clone());
        definitions.font_data.retain(|name, _| !name.starts_with("plugin:"));
        definitions.families.retain(|family, _| !canvas_font_family(family));
        let fallback = definitions.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        for (name, font) in active {
            let mut family = vec![name.clone()];
            family.extend(fallback.iter().cloned());
            definitions.families.insert(FontFamily::Name(name.clone().into()), family);
            definitions.font_data.insert(name, font);
        }
        ctx.set_fonts(definitions);
    }
}

#[cfg(feature = "sdk-js")]
pub(crate) fn canvas_font_family(family: &FontFamily) -> bool {
    matches!(family, FontFamily::Name(name) if name.starts_with("plugin:"))
}

#[cfg(feature = "sdk-js")]
pub(crate) fn canvas_font(
    size: f32,
    weight: W,
    name: Option<&str>,
    installed: &[FontFamily],
) -> FontId {
    if let Some(name) = name {
        let family = FontFamily::Name(format!("plugin:{name}").into());
        if installed.contains(&family) {
            return FontId::new(size, family);
        }
    }
    font(size, weight)
}

/// 测试导出「修复前」对照图：去掉藏文字体后的字体表。
#[cfg(test)]
pub(crate) fn fonts_without_tibetan()->FontDefinitions {
    let mut fonts=shared_fonts().clone();
    for list in fonts.families.values_mut() {list.retain(|key|key!="tibetan");}
    fonts
}

fn shared_fonts()->&'static FontDefinitions {
    static FONTS:std::sync::OnceLock<FontDefinitions>=std::sync::OnceLock::new();
    FONTS.get_or_init(build_fonts)
}

#[cfg(windows)]
struct MappedFont {
    _source:std::fs::File,
    bytes:memmap2::Mmap,
}

#[cfg(windows)]
impl MappedFont {
    fn open(path:&Path)->std::io::Result<Self>{
        use std::os::windows::fs::OpenOptionsExt;
        // 保留文件句柄并禁止原地写入；允许系统以替换文件的方式更新字体。
        let source=std::fs::OpenOptions::new().read(true).share_mode(0x1|0x4).open(path)?;
        let bytes=unsafe{memmap2::Mmap::map(&source)?};
        Ok(Self{_source:source,bytes})
    }
}

fn font_bytes(path:&Path)->Option<&'static [u8]>{
    #[cfg(windows)]
    if let Ok(mapped)=MappedFont::open(path){
        // 所有字体由进程级 OnceLock 持有，映射和只读句柄与排版器同寿命。
        let mapped=Box::leak(Box::new(mapped));return Some(&mapped.bytes);
    }
    Some(Box::leak(std::fs::read(path).ok()?.into_boxed_slice()))
}

/// 微软喜马拉雅体的字形比同字号的中文小一圈，放大后藏文与中文、英文大致等高。
const TIBETAN_SCALE: f32 = 1.35;

/// SF Pro 文本档（常规 / 半粗 / 粗）：拉丁字母与数字的主力字体。
/// 整进 exe 而不是运行时读盘：应用内更新只替换 exe，从磁盘读会丢字体。
const SF_PRO_TEXT: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/SFPro-Text-Regular.otf"),
    include_bytes!("../assets/fonts/SFPro-Text-Semibold.otf"),
    include_bytes!("../assets/fonts/SFPro-Text-Bold.otf"),
];
/// SF Pro 展示档：字面更大更饱满，只给超大字号用。
const SF_PRO_DISPLAY: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/SFPro-Display-Regular.otf"),
    include_bytes!("../assets/fonts/SFPro-Display-Semibold.otf"),
    include_bytes!("../assets/fonts/SFPro-Display-Bold.otf"),
];

/// 苹方：中文主力。SF Pro 没有汉字，界面九成是中文，只换拉丁等于没换，
/// 所以中文也换成 Apple 自家的苹方，和 SF Pro 同气质。
/// 只收 GB2312 常用字（scripts/subset-pingfang.py），生僻字由链后面的系统雅黑兜底。
const PINGFANG: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/PingFangSC-Regular.ttf"),
    include_bytes!("../assets/fonts/PingFangSC-Medium.ttf"),
    include_bytes!("../assets/fonts/PingFangSC-Bold.ttf"),
];

/// 把编进 exe 的字体字节挂进字体表。`from_static` 让字节数保持借用，
/// 多个排版上下文共用同一份，不会各自复制一份。
fn embed_static(fonts:&mut FontDefinitions, key:&str, bytes:&'static [u8]) {
    let mut d = FontData::from_static(bytes);
    d.index = 0;
    d.tweak.scale = 1.0;
    fonts.font_data.insert(key.to_owned(), Arc::new(d));
}

fn build_fonts()->FontDefinitions {
    let dirs = font_dirs();
    // Segoe UI 仍要留在链里：维语的阿拉伯字母「表现形式」（U+FE80–U+FEFF）只有它提供，
    // SF Pro 完全没有阿拉伯字形，链里少了它维语会变成方框。
    let segoe = [
        find(&[("segoeui.ttf", 0), ("selawk.ttf", 0)], &dirs),
        find(&[("seguisb.ttf", 0), ("selawksb.ttf", 0), ("segoeuib.ttf", 0)], &dirs),
        find(&[("segoeuib.ttf", 0), ("selawkb.ttf", 0)], &dirs),
    ];
    let cjk = [
        find(&[("msyh.ttc", 1), ("NotoSansSC-Regular.otf", 0), ("NotoSansCJK-Regular.ttc", 2)], &dirs),
        find(&[("msyhbd.ttc", 1), ("NotoSansSC-Medium.otf", 0), ("NotoSansCJK-Medium.ttc", 2)], &dirs),
        find(&[("msyhbd.ttc", 1), ("NotoSansSC-Bold.otf", 0), ("NotoSansCJK-Bold.ttc", 2)], &dirs),
    ];

    let korean = [
        find(&[("malgun.ttf", 0), ("NotoSansKR-Regular.otf", 0), ("NotoSansCJK-Regular.ttc", 1)], &dirs),
        find(&[("malgunbd.ttf", 0), ("malgun.ttf", 0), ("NotoSansKR-Bold.otf", 0), ("NotoSansCJK-Bold.ttc", 1)], &dirs),
    ];

    // 藏文：前面几种字体都没有藏文字形（#200）。微软喜马拉雅体的下加字、元音符号本身不占宽度、叠在前一个字上，
    // 不做复杂排版也能拼出常见的叠字；它的字形偏小，放大到与中文大致等高。只有一档字重，三档共用。
    let tibetan = find(&[("himalaya.ttf", 0), ("NotoSerifTibetan-Regular.ttf", 0), ("NotoSansTibetan-Regular.ttf", 0)], &dirs);

    let mut fonts = FontDefinitions::default();
    let mut cache: Vec<(PathBuf, u32, String)> = Vec::new();
    let mut add = |fonts: &mut FontDefinitions, face: &Option<Face>, key: String| -> Option<String> {
        let face = face.as_ref()?;
        if let Some((_, _, k)) = cache.iter().find(|(p, i, _)| *p == face.path && *i == face.index) {
            return Some(k.clone());
        }
        let mut d = FontData::from_static(font_bytes(&face.path)?);
        d.index = face.index;
        fonts.font_data.insert(key.clone(), Arc::new(d));
        cache.push((face.path.clone(), face.index, key.clone()));
        Some(key)
    };

    // 这些字体都是静态字节：Arc 共享给所有排版上下文，不会每个上下文复制一份。
    for (i, bytes) in SF_PRO_TEXT.iter().enumerate() {
        embed_static(&mut fonts, &format!("sfpro{i}"), bytes);
    }
    for (i, bytes) in SF_PRO_DISPLAY.iter().enumerate() {
        embed_static(&mut fonts, &format!("sfpro-display{i}"), bytes);
    }
    for (i, bytes) in PINGFANG.iter().enumerate() {
        embed_static(&mut fonts, &format!("pingfang{i}"), bytes);
    }

    let builtin = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    // 家族 = (名字, 字重档, 是否展示档)。展示档在最前面多挂一档 SF Pro Display，
    // 其余回退顺序与常规档一致：中文 / 韩文 / 藏文 / 框架内置。
    let families: [(FontFamily, usize, bool); 6] = [
        (FontFamily::Proportional, 0, false),
        (FontFamily::Name("semibold".into()), 1, false),
        (FontFamily::Name("bold".into()), 2, false),
        (FontFamily::Name("display".into()), 0, true),
        (FontFamily::Name("display-semibold".into()), 1, true),
        (FontFamily::Name("display-bold".into()), 2, true),
    ];
    for (fam, weight, display) in families {
        let mut list = Vec::new();
        if display {
            list.push(format!("sfpro-display{weight}"));
            list.push(format!("sfpro{weight}"));
        } else {
            list.push(format!("sfpro{weight}"));
        }
        if let Some(k) = add(&mut fonts, &segoe[weight], format!("segoe{weight}")) {
            list.push(k);
        }
        // 中文：苹方在前给出 Apple 观感，系统雅黑在后兜住苹方子集没有的生僻字。
        list.push(format!("pingfang{weight}"));
        if let Some(k) = add(&mut fonts, &cjk[weight], format!("cjk{weight}")) {
            list.push(k);
        }
        if let Some(k) = add(&mut fonts, &korean[usize::from(weight > 0)], format!("korean{weight}")) {
            list.push(k);
        }
        if let Some(k) = add(&mut fonts, &tibetan, "tibetan".into()) {
            if let Some(data) = fonts.font_data.get_mut(&k) {
                if data.tweak.scale == 1.0 { Arc::make_mut(data).tweak.scale = TIBETAN_SCALE; }
            }
            list.push(k);
        }
        list.extend(builtin.iter().cloned());
        fonts.families.insert(fam, list);
    }
    fonts
}

/// 各个原生窗口统一使用岛仔品牌图标，避免回落到框架默认图标。
pub fn app_icon()->std::sync::Arc<eframe::egui::IconData>{
    static ICON:std::sync::OnceLock<std::sync::Arc<eframe::egui::IconData>>=std::sync::OnceLock::new();
    ICON.get_or_init(||{
        let image=image::load_from_memory(include_bytes!("../assets/daozai-logo.png")).expect("岛仔图标资源应有效").thumbnail(128,128).to_rgba8();
        std::sync::Arc::new(eframe::egui::IconData{width:image.width(),height:image.height(),rgba:image.into_raw()})
    }).clone()
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    #[test]
    fn korean_titles_and_lyrics_have_glyphs_in_all_weights(){
        let ctx=eframe::egui::Context::default();
        super::load_fonts(&ctx);
        let _=ctx.run(Default::default(),|ctx|{
            for weight in [super::W::Regular,super::W::Semibold,super::W::Bold]{
                let font=super::font(14.0,weight);
                for ch in "눈, 코, 입 향기로운 숨을 담은 너의 코 사랑해 眼鼻嘴 TAEYANG ㄱㄴㅏ".chars().filter(|c|!c.is_whitespace()){
                    assert!(ctx.fonts(|f|f.has_glyph(&font,ch)),"缺少字形：{ch}，字体：{font:?}");
                }
            }
        });
    }

    /// #200：维语歌词转换后用到的连写字形、藏文歌词，在三档字重下都要有字形（不能显示成方框）。
    #[cfg(windows)]
    #[test]
    fn uyghur_and_tibetan_lyrics_have_glyphs_in_all_weights(){
        let ctx=eframe::egui::Context::default();
        super::load_fonts(&ctx);
        // 覆盖维语全部字母：每个字母在词首、词中、词尾、独立各出现一次。
        let uyghur="سوي گۈ دىگەن شۇنداق بولامدۇ يايرىم سېنى سېغىندىم شۇنچە ئا ئە ب پ ت ج چ خ د ر ز ژ س ش غ ف ق ك گ ڭ ل م ن ھ و ۇ ۆ ۈ ۋ ې ى ي ئ لا بلا بەبە بۆبۆ بڭب بھب بېب بىب";
        let shown=crate::rtl_text::display(uyghur).into_owned();
        let tibetan="བཀྲ་ཤིས་བདེ་ལེགས། སྐྱིད་པོ། གྲོགས་པོ། ཁྱེད་རང་།";
        let _=ctx.run(Default::default(),|ctx|{
            for weight in [super::W::Regular,super::W::Semibold,super::W::Bold]{
                let font=super::font(14.0,weight);
                for ch in shown.chars().chain(tibetan.chars()).filter(|c|!c.is_whitespace()){
                    assert!(ctx.fonts(|f|f.has_glyph(&font,ch)),"缺少字形：U+{:04X}，字体：{font:?}",ch as u32);
                }
            }
        });
    }

    /// 中文必须先命中内嵌苹方：汉字都是全角同宽，宽度比对分不出来，
    /// 但 egui 按家族顺序取第一个有字形的字体，所以「苹方在雅黑之前 + 苹方有该字形」
    /// 就等价于「中文一定用苹方」。少了这一步，界面九成中文仍是雅黑，换字体等于没换。
    #[cfg(windows)]
    #[test]
    fn chinese_prefers_embedded_pingfang_over_system_yahei(){
        let fonts=super::shared_fonts();
        for key in ["pingfang0","pingfang1","pingfang2"]{
            assert!(fonts.font_data.contains_key(key),"缺少苹方字面：{key}");
        }
        for family in [eframe::egui::FontFamily::Proportional,eframe::egui::FontFamily::Name("bold".into())]{
            let chain=fonts.families.get(&family).unwrap();
            let pingfang=chain.iter().position(|k|k.starts_with("pingfang")).expect("链里缺少苹方");
            let yahei=chain.iter().position(|k|k.starts_with("cjk")).expect("链里缺少雅黑兜底");
            assert!(pingfang<yahei,"苹方必须排在雅黑之前，否则中文仍走雅黑：苹方={pingfang} 雅黑={yahei}");
        }
        let ctx=eframe::egui::Context::default();
        ctx.set_fonts(fonts.clone());
        let _=ctx.run(Default::default(),|ctx|{
            let font=super::font(14.0,super::W::Regular);
            for ch in "通用外观位置页面管理音乐岛仔设置天气系统性能剪贴板待办与置物消息提醒邮箱日程无线设备关于跟随主屏顶部底部左侧右侧恢复居中".chars(){
                assert!(ctx.fonts(|f|f.has_glyph(&font,ch)),"苹方子集缺字，会掉回雅黑：{ch}");
            }
        });
    }

    /// 拉丁字母必须先命中 SF Pro 而不是系统 Segoe UI：两者字宽不同，
    /// 用同一字符在两套字体表里的排版宽度做对比，确认 SF Pro 真的排在链首。
    #[cfg(windows)]
    #[test]
    fn sf_pro_is_loaded_and_latin_glyphs_prefer_it_over_segoe_ui(){
        let fonts=super::shared_fonts();
        for key in ["sfpro0","sfpro1","sfpro2","sfpro-display0","sfpro-display1","sfpro-display2"]{
            assert!(fonts.font_data.contains_key(key),"缺少 SF Pro 字面：{key}");
        }
        // Proportional（egui 内置家族）首位必须是 SF Pro Text Regular，维语的 Segoe UI 紧随其后。
        let proportional=fonts.families.get(&eframe::egui::FontFamily::Proportional).unwrap();
        assert_eq!(proportional.first().map(String::as_str),Some("sfpro0"),"Proportional 家族应先放 SF Pro");
        assert!(proportional.iter().any(|k|k.starts_with("segoe")),"Segoe UI 必须留在链里给维语兜底");
        // 只留 Segoe UI 的对照家族：拉丁字母的宽度应与正式字体表不同，说明正式表用的是 SF Pro。
        let mut segoe_only=fonts.clone();
        segoe_only.families.insert(eframe::egui::FontFamily::Proportional,vec!["segoe0".to_owned()]);
        let ctx=eframe::egui::Context::default();
        ctx.set_fonts(fonts.clone());
        let ctx_segoe=eframe::egui::Context::default();
        ctx_segoe.set_fonts(segoe_only);
        let _=ctx.run(Default::default(),|ctx|{
            let _=ctx_segoe.run(Default::default(),|ctx_segoe|{
                let font=eframe::egui::FontId::new(40.0,eframe::egui::FontFamily::Proportional);
                let width=ctx.fonts(|f|f.glyph_width(&font,'A'));
                let width_segoe=ctx_segoe.fonts(|f|f.glyph_width(&font,'A'));
                assert!(width>0.0&&width_segoe>0.0,"两个家族都应能排出字母");
                assert!((width-width_segoe).abs()>0.01,"拉丁字母宽度与纯 Segoe UI 相同，说明没有优先命中 SF Pro：{width} vs {width_segoe}");
            });
        });
    }

    #[cfg(windows)]
    #[test]
    fn mapped_fonts_prevent_in_place_writes_and_keep_shared_reads(){
        let path=std::env::temp_dir().join(format!("daozai-font-map-{}-{}.bin",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::write(&path,b"readonly font fixture").unwrap();
        let mapped=super::MappedFont::open(&path).unwrap();
        assert_eq!(&mapped.bytes[..],b"readonly font fixture");
        assert_eq!(std::fs::read(&path).unwrap(),b"readonly font fixture");
        assert!(std::fs::OpenOptions::new().write(true).open(&path).is_err(),"映射存活期间不能允许原地改写字体");
        drop(mapped);std::fs::remove_file(path).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn system_font_bytes_use_read_only_file_mapping(){
        #[link(name="kernel32")]
        unsafe extern "system"{
            fn K32GetMappedFileNameW(process:*mut core::ffi::c_void,address:*const core::ffi::c_void,buffer:*mut u16,size:u32)->u32;
        }
        let fonts=super::shared_fonts();let font=&fonts.font_data["cjk0"];
        let mut name=[0u16;1024];
        let count=unsafe{K32GetMappedFileNameW(windows::Win32::System::Threading::GetCurrentProcess().0,font.font.as_ptr().cast(),name.as_mut_ptr(),name.len()as u32)};
        assert!(count>0,"中文字体仍占用完整的私有堆副本，没有复用系统字体文件页");
        let name=String::from_utf16_lossy(&name[..count as usize]).to_lowercase();
        assert!([".ttc",".ttf",".otf"].iter().any(|suffix|name.ends_with(suffix)),"映射必须来自实际字体文件");
    }

    #[test]
    fn font_data_is_shared_across_contexts_without_owned_byte_copies(){
        let fonts=super::shared_fonts();
        assert!(fonts.font_data.values().all(|font|matches!(font.font,std::borrow::Cow::Borrowed(_))),"字体不能在每个排版上下文中产生完整副本");
        let cloned=fonts.clone();
        for (name,font) in &fonts.font_data {assert!(std::sync::Arc::ptr_eq(font,&cloned.font_data[name]));}
    }
}
