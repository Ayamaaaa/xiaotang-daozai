//! 刘海面板轮廓：上下不对称的圆角矩形（形状参考 boring.notch 的 NotchShape）。
//!
//! 顶角从外接矩形的**最外点**向内收：二次贝塞尔的控制点落在顶边上，
//! 所以顶角是圆润内收而不是方角；底角是标准圆角，底边比竖边再窄 `bottom_r`，
//! 底边相对外接矩形的总内缩量是 `top_r + bottom_r`。
//! 轮廓左右对称，且每个高度只对应一组左右边界（两条贝塞尔曲线的 y 都关于参数单调），
//! 所以仍可按行切成梯形条填充，再沿外轮廓补一圈 1 物理像素的羽化带做抗锯齿。

use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use crate::model::Dock;

/// 左右停靠时，轮廓先在「贴顶」坐标系里生成：x 沿屏幕边缘（= 屏幕 y），
/// y 是离开边缘的距离（0 = 贴边）；再映射回屏幕。顶部停靠为恒等映射。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeMap { dock: Dock, edge: f32 }

impl EdgeMap {
    pub const TOP: EdgeMap = EdgeMap { dock: Dock::Top, edge: 0.0 };
    /// `rect` 为屏幕坐标里的岛体外接矩形，返回映射与对应的贴顶矩形。
    pub fn of(rect: Rect, dock: Dock) -> (EdgeMap, Rect) {
        match dock {
            Dock::Top => (Self::TOP, rect),
            Dock::Bottom => (EdgeMap { dock, edge: rect.bottom() }, Rect::from_min_size(Pos2::new(rect.left(), 0.0), rect.size())),
            Dock::Left => (EdgeMap { dock, edge: rect.left() }, Rect::from_min_max(Pos2::new(rect.top(), 0.0), Pos2::new(rect.bottom(), rect.width()))),
            Dock::Right => (EdgeMap { dock, edge: rect.right() }, Rect::from_min_max(Pos2::new(rect.top(), 0.0), Pos2::new(rect.bottom(), rect.width()))),
        }
    }
    pub fn apply(self, p: Pos2) -> Pos2 {
        match self.dock {
            Dock::Top => p,
            Dock::Bottom => Pos2::new(p.x, self.edge - p.y),
            Dock::Left => Pos2::new(self.edge + p.y, p.x),
            Dock::Right => Pos2::new(self.edge - p.y, p.x),
        }
    }
    fn code(self) -> f32 { match self.dock { Dock::Top => 0.0, Dock::Bottom => 3.0, Dock::Left => 1.0, Dock::Right => 2.0 } }
}

/// 贴着 `dock` 边缘的轮廓（屏幕坐标）。
pub fn outline_docked(rect: Rect, dock: Dock, top_r: f32, bottom_r: f32) -> Vec<Pos2> {
    let (map, frame) = EdgeMap::of(rect, dock);
    outline(frame, top_r, bottom_r).into_iter().map(|p| map.apply(p)).collect()
}

/// 贴着 `dock` 边缘的抗锯齿填充。
pub fn fill_docked(painter: &egui::Painter, rect: Rect, dock: Dock, top_r: f32, bottom_r: f32, color: Color32, feather: f32) {
    let (map, frame) = EdgeMap::of(rect, dock);
    fill_mapped(painter, frame, map, top_r, bottom_r, color, color, frame.height(), feather);
}

/// 从贴边处向外的渐变（毛玻璃柔光）。
pub fn fill_gradient_docked(painter: &egui::Painter, rect: Rect, dock: Dock, top_r: f32, bottom_r: f32, top: Color32, bottom: Color32, span: f32, feather: f32) {
    let (map, frame) = EdgeMap::of(rect, dock);
    fill_mapped(painter, frame, map, top_r, bottom_r, top, bottom, span, feather);
}

/// 贴着 `dock` 边缘的柔和落影。
pub fn shadow_docked(painter: &egui::Painter, rect: Rect, dock: Dock, top_r: f32, bottom_r: f32, strength: f32) {
    let (map, frame) = EdgeMap::of(rect, dock);
    shadow_mapped(painter, frame, map, top_r, bottom_r, strength);
}

/// 轮廓真正采用的顶角 / 底角半径。
///
/// 两个角加起来不能超过高度（否则竖边消失），也不能超过半宽（否则底边被挤没）；
/// 超了就等比缩小。宿主绘制与毛玻璃拆块共用这一份，避免两边形状对不上。
pub fn radii(rect: Rect, top_r: f32, bottom_r: f32) -> (f32, f32) {
    let cap = rect.height().min(rect.width() * 0.5);
    let (mut tr, mut br) = (top_r.max(0.0), bottom_r.max(0.0));
    let sum = tr + br;
    if sum > cap && sum > 0.0 {
        let k = cap / sum;
        tr *= k;
        br *= k;
    }
    (tr, br)
}

/// (y, 左 x, 右 x) 轮廓采样行。
///
/// `rect` 是轮廓的外接矩形（顶边就是矩形上沿，左右竖边内缩 `top_r`）。
/// 顶角曲线为 `x = x0 + top_r·(2t − t²)`、`y = y0 + top_r·t²`，y 关于 t 单调递增；
/// 底角曲线为 `x = x0 + top_r + bottom_r·t²`、`y = y1 − bottom_r·(1 − t)²`，y 单调递减，
/// 因此都能按参数采样后直接分桶成行表。
pub fn sections(rect: Rect, top_r: f32, bottom_r: f32) -> Vec<(f32, f32, f32)> {
    let (x0, y0, x1, y1) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let (tr, br) = radii(rect, top_r, bottom_r);
    let mut rows = Vec::with_capacity(40);
    // 顶角：从最外点 (x0, y0) 沿顶边方向拉出的二次贝塞尔，向内收到竖边。
    const N_TOP: usize = 14;
    if tr > 0.0 {
        for i in 0..=N_TOP {
            let t = i as f32 / N_TOP as f32;
            let inset = tr * (2.0 * t - t * t);
            rows.push((y0 + tr * t * t, x0 + inset, x1 - inset));
        }
    } else {
        rows.push((y0, x0, x1));
    }
    // 竖边与底角：底角从竖边往内收，底边落在 x0 + top_r + bottom_r。
    const N_BOTTOM: usize = 16;
    if br > 0.0 {
        if y1 - br > y0 + tr {
            rows.push((y1 - br, x0 + tr, x1 - tr));
        }
        for i in 1..=N_BOTTOM {
            let t = i as f32 / N_BOTTOM as f32;
            let inset = br * t * t;
            rows.push((y1 - br * (1.0 - t) * (1.0 - t), x0 + tr + inset, x1 - tr - inset));
        }
    } else {
        rows.push((y1, x0 + tr, x1 - tr));
    }
    rows
}

/// 闭合外轮廓（顺时针：右侧自上而下，再左侧自下而上）。
pub fn outline(rect: Rect, top_r: f32, bottom_r: f32) -> Vec<Pos2> {
    let rows = sections(rect, top_r, bottom_r);
    rows.iter()
        .map(|&(y, _, r)| Pos2::new(r, y))
        .chain(rows.iter().rev().map(|&(y, l, _)| Pos2::new(l, y)))
        .collect()
}

// 顶边不参与羽化；端点只取相邻段切线，避免整条顶边扭曲法线。
fn edge_normal(pts: &[Pos2], i: usize) -> Vec2 {
    let normal = |a: Pos2, b: Pos2| {
        let d = (b - a).normalized();
        Vec2::new(d.y, -d.x)
    };
    if i == 0 {
        return normal(pts[0], pts[1]);
    }
    if i == pts.len() - 1 {
        return normal(pts[i - 1], pts[i]);
    }
    let prev = normal(pts[i - 1], pts[i]);
    let next = normal(pts[i], pts[i + 1]);
    // 相邻单位法线的交点补偿，保持两段的垂直羽化宽度一致。
    (prev + next) / (1.0 + prev.dot(next))
}

/// 抗锯齿填充。`feather` 是羽化宽度（逻辑点，通常 = 1 / ppp）。
pub fn fill(painter: &egui::Painter, rect: Rect, top_r: f32, bottom_r: f32, color: Color32, feather: f32) {
    fill_gradient(painter, rect, top_r, bottom_r, color, color, rect.height(), feather);
}

/// 自上而下的渐变填充：顶边为 `top`，向下 `span` 逻辑点处过渡到 `bottom`，此后保持 `bottom`。
/// 毛玻璃皮肤用它画顶部柔光。
pub fn fill_gradient(painter: &egui::Painter, rect: Rect, top_r: f32, bottom_r: f32, top: Color32, bottom: Color32, span: f32, feather: f32) {
    fill_mapped(painter, rect, EdgeMap::TOP, top_r, bottom_r, top, bottom, span, feather);
}

fn fill_mapped(painter: &egui::Painter, rect: Rect, map: EdgeMap, top_r: f32, bottom_r: f32, top: Color32, bottom: Color32, span: f32, feather: f32) {
    let span=if top==bottom {0.0} else {span};
    let key=([rect.min.x,rect.min.y,rect.max.x,rect.max.y,top_r,bottom_r,feather,span,map.code(),map.edge].map(f32::to_bits),top,bottom);
    let mesh=painter.ctx().memory_mut(|memory|memory.caches.cache::<FillCache>().get(key));
    painter.add(egui::Shape::Mesh(mesh));
}

type FillKey=([u32;10],Color32,Color32);
type FillCache=egui::cache::FrameCache<std::sync::Arc<egui::Mesh>,FillComputer>;
#[derive(Default)]
struct FillComputer;
impl egui::cache::ComputerMut<FillKey,std::sync::Arc<egui::Mesh>> for FillComputer {
    fn compute(&mut self,(bits,top,bottom):FillKey)->std::sync::Arc<egui::Mesh>{
        let [x0,y0,x1,y1,top_r,bottom_r,feather,span,dock,edge]=bits.map(f32::from_bits);
        let mut mesh=gradient_mesh(Rect::from_min_max(Pos2::new(x0,y0),Pos2::new(x1,y1)),top_r,bottom_r,top,bottom,span,feather);
        if dock!=0.0 {
            let map=EdgeMap{dock:if dock==1.0{Dock::Left}else if dock==2.0{Dock::Right}else{Dock::Bottom},edge};
            for v in &mut mesh.vertices {v.pos=map.apply(v.pos);}
        }
        std::sync::Arc::new(mesh)
    }
}

/// 预乘颜色的线性插值。
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()), ch(a.a(), b.a()))
}

// 仅保留当前帧仍使用的轮廓；尺寸、透明度或 DPI 改变时重新生成，动画不复用旧形状。
#[cfg(test)]
fn fill_mesh(rect:Rect,top_r:f32,bottom_r:f32,color:Color32,feather:f32)->egui::Mesh {
    gradient_mesh(rect,top_r,bottom_r,color,color,0.0,feather)
}

fn gradient_mesh(rect:Rect,top_r:f32,bottom_r:f32,top:Color32,bottom:Color32,span:f32,feather:f32)->egui::Mesh {
    let at=|y:f32| if span<=0.0 {top} else {lerp_color(top,bottom,(y-rect.top())/span)};
    let rows = sections(rect, top_r, bottom_r);
    let mut mesh = egui::Mesh::default();
    mesh.vertices.reserve((rows.len()*3-2)*4);
    mesh.indices.reserve((rows.len()*3-2)*6);
    // 1) 实心梯形条
    for w in rows.windows(2) {
        let (ya, la, ra) = w[0];
        let (yb, lb, rb) = w[1];
        let i = mesh.vertices.len() as u32;
        mesh.colored_vertex(Pos2::new(la, ya), at(ya));
        mesh.colored_vertex(Pos2::new(ra, ya), at(ya));
        mesh.colored_vertex(Pos2::new(rb, yb), at(yb));
        mesh.colored_vertex(Pos2::new(lb, yb), at(yb));
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    }
    // 2) 外轮廓羽化带（不含顶边：贴着屏幕顶）
    let pts: Vec<Pos2> = rows
        .iter()
        .map(|&(y, _, r)| Pos2::new(r, y))
        .chain(rows.iter().rev().map(|&(y, l, _)| Pos2::new(l, y)))
        .collect();
    let n = pts.len();
    let clear = Color32::TRANSPARENT;
    for i in 0..n - 1 {
        let (a, b) = (pts[i], pts[i + 1]);
        // 顶边两端（右上角 → 左上角那条闭合边）不羽化
        if a.y <= rect.top() + 0.01 && b.y <= rect.top() + 0.01 {
            continue;
        }
        let (na, nb) = (edge_normal(&pts, i), edge_normal(&pts, i + 1));
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(a, at(a.y));
        mesh.colored_vertex(b, at(b.y));
        mesh.colored_vertex(b + nb * feather, clear);
        mesh.colored_vertex(a + na * feather, clear);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    mesh
}

/// 柔和的落影：多层半透明轮廓叠加，近似高斯模糊（不依赖 GPU 模糊）。
pub fn shadow(painter: &egui::Painter, rect: Rect, top_r: f32, bottom_r: f32, strength: f32) {
    shadow_mapped(painter, rect, EdgeMap::TOP, top_r, bottom_r, strength);
}

fn shadow_mapped(painter: &egui::Painter, rect: Rect, map: EdgeMap, top_r: f32, bottom_r: f32, strength: f32) {
    if strength <= 0.01 {
        return;
    }
    for (grow, a) in [(10.0f32, 0.035f32), (6.5, 0.05), (3.5, 0.07), (1.5, 0.09)] {
        let r = Rect::from_min_max(
            Pos2::new(rect.left() - grow * 0.6, rect.top()),
            Pos2::new(rect.right() + grow * 0.6, rect.bottom() + grow),
        );
        let c = Color32::from_black_alpha((255.0 * a * strength) as u8);
        fill_mapped(painter, r, map, top_r, bottom_r + grow * 0.8, c, c, r.height(), grow * 0.9);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(points: &[Pos2], p: Pos2) -> bool {
        let mut inside = false;
        let mut prev = *points.last().unwrap();
        for &next in points {
            if (next.y > p.y) != (prev.y > p.y)
                && p.x < (prev.x - next.x) * (p.y - next.y) / (prev.y - next.y) + next.x
            {
                inside = !inside;
            }
            prev = next;
        }
        inside
    }

    #[test]
    fn shoulder_feather_keeps_one_pixel_perpendicular_to_edge() {
        for (width, height, top_r, bottom_r) in [
            (143.0, 25.0, 5.0, 10.0),
            (419.0, 140.0, 14.0, 17.7),
        ] {
            let pts = outline(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height)), top_r, bottom_r);
            for ppp in [1.0, 1.25, 1.5, 2.0] {
                for i in 0..pts.len() - 1 {
                    let d = (pts[i + 1] - pts[i]).normalized();
                    let normal = Vec2::new(d.y, -d.x);
                    for j in [i, i + 1] {
                        let offset = edge_normal(&pts, j) / ppp;
                        assert!((offset.dot(normal) * ppp - 1.0).abs() < 0.001,
                            "羽化必须沿每段轮廓保持一物理像素：边 {i}，顶点 {j}，缩放 {ppp}");
                    }
                }
            }
        }
    }

    /// 新形状没有外翻肩：顶角从最外点向内收，底角是标准圆角，
    /// 底边相对外接矩形内缩 `top_r + bottom_r`。
    #[test]
    fn notch_corners_pinch_at_top_and_round_at_bottom() {
        let rect = Rect::from_min_size(Pos2::new(110.0, 0.0), Vec2::new(419.0, 140.0));
        let (top_r, bottom_r) = (14.0, 17.7);
        let pts = outline(rect, top_r, bottom_r);
        // 顶边撑满外接矩形：最外点就在矩形角上。
        assert!(pts.iter().any(|p| p.x <= rect.left() + 0.01 && p.y <= rect.top() + 0.01));
        assert!(pts.iter().any(|p| p.x >= rect.right() - 0.01 && p.y <= rect.top() + 0.01));
        // 竖边内缩 top_r，底角再往里收 bottom_r。
        assert!(inside(&pts, Pos2::new(rect.left() + top_r + 0.5, 70.0)));
        assert!(!inside(&pts, Pos2::new(rect.left() + top_r - 0.5, 70.0)));
        assert!(inside(&pts, Pos2::new(rect.center().x, rect.bottom() - 0.5)));
        // 底边相对外接矩形内缩 top_r + bottom_r。
        let rows = sections(rect, top_r, bottom_r);
        let (y, l, r) = *rows.last().unwrap();
        assert!((y - rect.bottom()).abs() < 0.01, "{rows:?}");
        assert!((l - (rect.left() + top_r + bottom_r)).abs() < 0.01, "{rows:?}");
        assert!((r - (rect.right() - top_r - bottom_r)).abs() < 0.01, "{rows:?}");
        // 顶角是内收的：矩形角上那一点在轮廓之外。
        assert!(!inside(&pts, Pos2::new(rect.left() + 0.5, rect.top() + 0.5)));
    }

    /// 与参考实现（boring.notch 的 NotchShape.path(in:)）逐点核对：
    /// 我们的轮廓顶点必须落在参考路径上（容差 0.01pt）。
    #[test]
    fn outline_matches_the_reference_notch_path() {
        for (rect, top_r, bottom_r) in [
            (Rect::from_min_size(Pos2::new(20.0, 5.0), Vec2::new(185.0, 32.0)), 6.0, 14.0),
            (Rect::from_min_size(Pos2::new(20.0, 5.0), Vec2::new(640.0, 190.0)), 19.0, 24.0),
            (Rect::from_min_size(Pos2::new(110.0, 0.0), Vec2::new(419.0, 140.0)), 14.0, 17.7),
            (Rect::from_min_size(Pos2::ZERO, Vec2::new(163.0, 30.0)), 5.6, 13.1),
        ] {
            let reference = reference_path(rect, top_r, bottom_r);
            for p in outline(rect, top_r, bottom_r) {
                let d = distance_to_path(&reference, p);
                assert!(d < 0.01, "轮廓偏离参考路径 {d}pt：{p:?}，rect={rect:?}");
            }
        }
    }

    /// GPU 侧的半宽公式（prelude.wgsl 的 `notch_half_width`）照抄一遍，逐点核对它与宿主轮廓
    /// 的内外判定一致。宿主把贝塞尔按参数采样成行表，直线段与真曲线的最大偏差约 0.025pt，
    /// 远小于一个像素，所以两边只在贴着边界的地方才可能不一致。
    #[test]
    fn gpu_half_width_agrees_with_the_host_outline() {
        for (rect, top_r, bottom_r) in [
            (Rect::from_min_size(Pos2::new(20.0, 5.0), Vec2::new(185.0, 32.0)), 6.0, 14.0),
            (Rect::from_min_size(Pos2::ZERO, Vec2::new(419.0, 140.0)), 14.0, 17.7),
            (Rect::from_min_size(Pos2::ZERO, Vec2::new(163.0, 30.0)), 5.6, 13.1),
        ] {
            let (tr, br) = radii(rect, top_r, bottom_r);
            let pts = outline(rect, top_r, bottom_r);
            let b = Vec2::new(rect.width() * 0.5, rect.height() * 0.5);
            let half_width = |y: f32| {
                if tr > 0.0 && y <= -b.y + tr {
                    let t = ((y + b.y) / tr).clamp(0.0, 1.0).sqrt();
                    return b.x - tr * (2.0 * t - t * t);
                }
                if br > 0.0 && y >= b.y - br {
                    let s = ((b.y - y) / br).clamp(0.0, 1.0);
                    let u = 1.0 - s.sqrt();
                    return b.x - tr - br * u * u;
                }
                b.x - tr
            };
            let mut checked = 0;
            let mut iy = 0;
            while iy < 120 {
                let ly = -b.y + (iy as f32 + 0.5) * (2.0 * b.y / 120.0);
                let mut ix = 0;
                while ix < 200 {
                    let lx = -b.x + (ix as f32 + 0.5) * (2.0 * b.x / 200.0);
                    let p = Pos2::new(rect.center().x + lx, rect.center().y + ly);
                    let host = inside(&pts, p);
                    let gpu = ly >= -b.y && ly <= b.y && lx.abs() <= half_width(ly);
                    if distance_to_path(&pts, p) > 0.1 {
                        assert_eq!(host, gpu, "宿主与 GPU 的内外判定不一致：{p:?} rect={rect:?}");
                        checked += 1;
                    }
                    ix += 1;
                }
                iy += 1;
            }
            assert!(checked > 1000, "采样点太少：{checked}");
        }
    }

    /// 参考实现的 8 段路径：顶角与底角都是二次贝塞尔，这里按同样的公式离散成点。
    fn reference_path(rect: Rect, top_r: f32, bottom_r: f32) -> Vec<Pos2> {
        let (x0, y0, x1, y1) = (rect.left(), rect.top(), rect.right(), rect.bottom());
        let quad = |p0: Pos2, c: Pos2, p1: Pos2, n: usize| {
            (0..=n).map(|i| {
                let t = i as f32 / n as f32;
                let u = 1.0 - t;
                Pos2::new(u * u * p0.x + 2.0 * u * t * c.x + t * t * p1.x,
                          u * u * p0.y + 2.0 * u * t * c.y + t * t * p1.y)
            }).collect::<Vec<_>>()
        };
        let mut pts = Vec::new();
        // 1. 顶角（左）：从最外点向内收到竖边。
        pts.extend(quad(Pos2::new(x0, y0), Pos2::new(x0 + top_r, y0), Pos2::new(x0 + top_r, y0 + top_r), 64));
        // 2. 左侧竖边。
        pts.push(Pos2::new(x0 + top_r, y1 - bottom_r));
        // 3. 底角（左）：底边落在 x0 + top_r + bottom_r。
        pts.extend(quad(Pos2::new(x0 + top_r, y1 - bottom_r), Pos2::new(x0 + top_r, y1), Pos2::new(x0 + top_r + bottom_r, y1), 64));
        // 4. 底边。
        pts.push(Pos2::new(x1 - top_r - bottom_r, y1));
        // 5. 底角（右）。
        pts.extend(quad(Pos2::new(x1 - top_r - bottom_r, y1), Pos2::new(x1 - top_r, y1), Pos2::new(x1 - top_r, y1 - bottom_r), 64));
        // 6. 右侧竖边。
        pts.push(Pos2::new(x1 - top_r, y0 + top_r));
        // 7. 顶角（右）。
        pts.extend(quad(Pos2::new(x1 - top_r, y0 + top_r), Pos2::new(x1 - top_r, y0), Pos2::new(x1, y0), 64));
        // 8. 顶边闭合。
        pts.push(Pos2::new(x0, y0));
        pts
    }

    fn distance_to_path(pts: &[Pos2], p: Pos2) -> f32 {
        let mut best = f32::INFINITY;
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let e = b - a;
            let t = ((p - a).dot(e) / e.length_sq().max(1e-12)).clamp(0.0, 1.0);
            best = best.min((p - (a + e * t)).length());
        }
        best
    }
}

#[cfg(test)]
mod dock_tests {
    use super::*;
    #[test]
    fn side_outlines_hug_the_screen_edge() {
        let rect = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(419.0, 140.0));
        let left = outline_docked(rect, Dock::Left, 14.0, 17.7);
        let b = Rect::from_points(&left);
        assert!((b.left() - 0.0).abs() < 0.01 && (b.right() - 419.0).abs() < 0.01, "{b:?}");
        // 轮廓不再外扩：贴边方向就是外接矩形本身。
        assert!((b.top() - 100.0).abs() < 0.01 && (b.bottom() - 240.0).abs() < 0.01, "{b:?}");
        // 竖边内缩 top_r：贴顶坐标系里的竖边落在 x = 100 + top_r，映射回屏幕就是 y = 114。
        let side = left.windows(2).find(|w| (w[0].y - w[1].y).abs() < 0.01 && (w[0].x - w[1].x).abs() > 50.0);
        assert!(side.is_some(), "竖边应落在 y = 114：{left:?}");
        let right_rect = Rect::from_min_size(Pos2::new(81.0, 100.0), Vec2::new(419.0, 140.0));
        let right = outline_docked(right_rect, Dock::Right, 14.0, 17.7);
        let b = Rect::from_points(&right);
        assert!((b.right() - 500.0).abs() < 0.01 && (b.left() - 81.0).abs() < 0.01, "{b:?}");
        assert_eq!(outline_docked(rect, Dock::Top, 14.0, 17.7), outline(rect, 14.0, 17.7));
    }
}


#[cfg(test)]
mod cache_tests {
    use super::*;
    fn frame(ctx:&egui::Context,width:f32,feather:f32)->std::sync::Arc<egui::Mesh>{
        let out=ctx.run(egui::RawInput::default(),|ctx|{
            fill(&ctx.layer_painter(egui::LayerId::background()),Rect::from_min_size(Pos2::ZERO,Vec2::new(width,30.0)),5.6,13.1,Color32::BLACK,feather);
        });
        out.shapes.into_iter().find_map(|s|if let egui::Shape::Mesh(m)=s.shape{Some(m)}else{None}).unwrap()
    }
    #[test]
    fn unchanged_outline_reuses_geometry_across_frames(){
        let ctx=egui::Context::default();let first=frame(&ctx,300.0,1.0);let second=frame(&ctx,300.0,1.0);
        assert!(std::sync::Arc::ptr_eq(&first,&second),"稳定轮廓不能每帧重新分配网格");
        let changed=frame(&ctx,320.0,1.0);assert_ne!(first.vertices,changed.vertices);
        let scaled=frame(&ctx,320.0,0.5);assert_ne!(changed.vertices,scaled.vertices);
    }

    #[test]
    fn animated_outlines_do_not_accumulate_old_meshes(){
        let ctx=egui::Context::default();
        for i in 0..300 {
            let mesh=frame(&ctx,300.0+i as f32/10.0,1.0);
            let expected=fill_mesh(Rect::from_min_size(Pos2::ZERO,Vec2::new(300.0+i as f32/10.0,30.0)),5.6,13.1,Color32::BLACK,1.0);
            assert_eq!(mesh.vertices,expected.vertices);assert_eq!(mesh.indices,expected.indices);
            let count=ctx.memory_mut(|m|egui::cache::CacheTrait::len(m.caches.cache::<FillCache>()));
            assert!(count<=2,"动画不能累积历史轮廓：{count}");
        }
    }
}

const ROW_STEP: f32 = 6.0;
const COL_STEP: f32 = 9.0;
const COLS_MIN: usize = 10;
const COLS_MAX: usize = 64;

/// 把行表补密：相邻两行之间按需插入等距行，左右边界线性插值。
fn densify(rows: Vec<(f32, f32, f32)>) -> Vec<(f32, f32, f32)> {
    let mut out = Vec::with_capacity(rows.len() * 3);
    for w in rows.windows(2) {
        let (ya, la, ra) = w[0];
        let (yb, lb, rb) = w[1];
        out.push(w[0]);
        let n = ((yb - ya) / ROW_STEP).ceil() as usize;
        for i in 1..n {
            let t = i as f32 / n as f32;
            out.push((ya + (yb - ya) * t, la + (lb - la) * t, ra + (rb - ra) * t));
        }
    }
    if let Some(last) = rows.last() {
        out.push(*last);
    }
    out
}

pub(crate) fn shade_mesh(
    rect: Rect,
    rows: Vec<(f32,f32,f32)>,
    feather: f32,
    shade: &dyn Fn(f32, f32) -> Color32,
) -> egui::Mesh {
    let rows = densify(rows);
    let cols = ((rect.width() / COL_STEP).ceil() as usize).clamp(COLS_MIN, COLS_MAX);
    let mut mesh = egui::Mesh::default();
    mesh.vertices.reserve(rows.len() * cols * 4);
    mesh.indices.reserve(rows.len() * cols * 6);
    // 1. 二维网格：每行横向切 cols 段，四个角各自取色，光斑才不会跨行被抹平
    for w in rows.windows(2) {
        let (ya, la, ra) = w[0];
        let (yb, lb, rb) = w[1];
        for i in 0..cols {
            let t0 = i as f32 / cols as f32;
            let t1 = (i + 1) as f32 / cols as f32;
            let ax0 = la + (ra - la) * t0;
            let ax1 = la + (ra - la) * t1;
            let bx0 = lb + (rb - lb) * t0;
            let bx1 = lb + (rb - lb) * t1;
            let id = mesh.vertices.len() as u32;
            mesh.colored_vertex(Pos2::new(ax0, ya), shade(ax0, ya));
            mesh.colored_vertex(Pos2::new(ax1, ya), shade(ax1, ya));
            mesh.colored_vertex(Pos2::new(bx1, yb), shade(bx1, yb));
            mesh.colored_vertex(Pos2::new(bx0, yb), shade(bx0, yb));
            mesh.add_triangle(id, id + 1, id + 2);
            mesh.add_triangle(id, id + 2, id + 3);
        }
    }
    // 2. 外轮廓羽化带（不含顶边）：外沿保持同色但完全透明
    let pts: Vec<Pos2> = rows
        .iter()
        .map(|&(y, _, r)| Pos2::new(r, y))
        .chain(rows.iter().rev().map(|&(y, l, _)| Pos2::new(l, y)))
        .collect();
    let n = pts.len();
    for i in 0..n - 1 {
        let (a, b) = (pts[i], pts[i + 1]);
        if a.y <= rect.top() + 0.01 && b.y <= rect.top() + 0.01 {
            continue;
        }
        let (na, nb) = (edge_normal(&pts, i), edge_normal(&pts, i + 1));
        let clear = |p: Pos2| {
            let c = shade(p.x, p.y);
            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 0)
        };
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(a, shade(a.x, a.y));
        mesh.colored_vertex(b, shade(b.x, b.y));
        mesh.colored_vertex(b + nb * feather, clear(b + nb * feather));
        mesh.colored_vertex(a + na * feather, clear(a + na * feather));
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    mesh
}
