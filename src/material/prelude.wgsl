struct Frame {
    capture : vec4<f32>,
    body : vec4<f32>,
    shape : vec4<f32>,
    notch : vec4<f32>,
    env : vec4<f32>,
    tint : vec4<f32>,
    tex : vec4<f32>,
    count : vec4<u32>,
    ctl_rect : array<vec4<f32>, 16>,
    ctl_shape : array<vec4<f32>, 16>,
    ctl_spring : array<vec4<f32>, 16>,
    params : array<vec4<f32>, 8>,
    motion : vec4<f32>,
};
@group(0) @binding(0) var<uniform> frame : Frame;
@group(0) @binding(1) var backdrop : texture_2d<f32>;
@group(0) @binding(2) var backdrop_sampler : sampler;

struct MaterialIn { px : vec2<f32>, uv : vec2<f32> };

fn param(i : u32) -> f32 {
    return frame.params[i / 4u][i % 4u];
}

fn rr_sdf(p : vec2<f32>, b : vec2<f32>, r : f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - r;
}

// 刘海轮廓的顶角 / 底角半径，限幅规则与宿主 shape::radii 一致，
// 保证 GPU 与宿主画出的轮廓是同一套形状。
fn notch_radii(b : vec2<f32>, tr : f32, br : f32) -> vec2<f32> {
    let cap = min(2.0 * b.y, b.x);
    let sum = tr + br;
    if (sum > cap && sum > 0.0) {
        let k = cap / sum;
        return vec2<f32>(tr * k, br * k);
    }
    return vec2<f32>(tr, br);
}

// 轮廓在高度 y 处的半宽。参考 boring.notch 的 NotchShape：
// 顶角是二次贝塞尔，x = b.x − tr·(2t − t²)、y = −b.y + tr·t²（从最外点向内收）；
// 底角是二次贝塞尔，x = b.x − tr − br·(1 − s)²、s = (b.y − y)/br。
// 两条曲线的 y 都关于参数单调，所以半宽可以直接解析求出，不用把曲线离散成折线：
// GPU 侧没有离散误差，宿主 shape::sections 把曲线采样成行表，直线段与真曲线的
// 最大偏差约 0.025pt（顶角 14 段、底角 16 段时），远小于一个物理像素。
fn notch_half_width(y : f32, b : vec2<f32>, tr : f32, br : f32) -> f32 {
    let hx = b.x - tr;
    if (tr > 0.0 && y <= -b.y + tr) {
        let t = sqrt(clamp((y + b.y) / tr, 0.0, 1.0));
        return b.x - tr * (2.0 * t - t * t);
    }
    if (br > 0.0 && y >= b.y - br) {
        let s = clamp((b.y - y) / br, 0.0, 1.0);
        let u = 1.0 - sqrt(s);
        return hx - br * u * u;
    }
    return hx;
}

fn daozai_notch_sdf(p : vec2<f32>, b : vec2<f32>, tr : f32, br : f32) -> f32 {
    let hw = notch_half_width(p.y, b, tr, br);
    // 轮廓由「半宽 + 上下边界」三个约束共同决定，取最大即得带符号距离；
    // 符号与宿主 shape::sections 完全一致，幅值在竖边与底角处就是真实距离。
    return max(abs(p.x) - hw, max(-b.y - p.y, p.y - b.y));
}

fn notch_sdf(p : vec2<f32>, b : vec2<f32>, tr : f32, br : f32) -> f32 {
    let r = notch_radii(b, max(tr, 0.0), max(br, 0.0));
    return daozai_notch_sdf(p, b, r.x, r.y);
}

fn daozai_body_sdf(p : vec2<f32>, inset : f32, minimum : f32) -> f32 {
    var half_size = max(frame.body.zw * 0.5 - vec2<f32>(inset), vec2<f32>(minimum));
    var local = p - frame.body.xy - frame.body.zw * 0.5;
    let radius = max(min(frame.shape.x - inset, min(half_size.x, half_size.y)), 0.0);
    if (frame.notch.z > 0.5) {
        // 侧边刘海先按 shape::EdgeMap 的逆变换换成贴顶轮廓。
        if (frame.count.y == 1u) {
            local = local.yx;
            half_size = half_size.yx;
        } else if (frame.count.y == 2u) {
            local = vec2<f32>(local.y, -local.x);
            half_size = half_size.yx;
        } else if (frame.count.y == 3u) {
            local.y = -local.y;
        }
        // 顶角与底角都按宿主 shape::radii 的规则限幅，两侧形状才能对齐。
        let r = notch_radii(half_size, max(frame.notch.x - inset, 0.0), max(frame.notch.y - inset, 0.0));
        return daozai_notch_sdf(local, half_size, r.x, r.y);
    }
    return rr_sdf(local, half_size, radius);
}

fn body_sdf(p : vec2<f32>) -> f32 {
    return daozai_body_sdf(p, 3.0, 2.0);
}

fn body_sdf_exact(p : vec2<f32>) -> f32 {
    return daozai_body_sdf(p, 0.0, 0.0);
}

fn sample_backdrop(px : vec2<f32>) -> vec3<f32> {
    let valid = frame.tex.zw;
    let scale = valid / frame.tex.xy;
    let uv = clamp(px / valid, vec2<f32>(0.001), vec2<f32>(0.999)) * scale;
    return textureSampleLevel(backdrop, backdrop_sampler, uv, 0.0).rgb;
}

struct DaozaiVertexOut {
    @builtin(position) position : vec4<f32>,
    @location(0) uv : vec2<f32>,
};

@vertex
fn daozai_vs(@builtin(vertex_index) i : u32) -> DaozaiVertexOut {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return DaozaiVertexOut(vec4<f32>(2.0 * uv.x - 1.0, 1.0 - 2.0 * uv.y, 0.0, 1.0), uv);
}

override daozai_srgb_target : bool = false;

@fragment
fn daozai_fs(i : DaozaiVertexOut) -> @location(0) vec4<f32> {
    let color = material(MaterialIn(i.uv * frame.capture.zw, i.uv));
    if (daozai_srgb_target) {
        // egui 的非 sRGB 目标直接接收 gamma 编码的颜色，sRGB 目标在写入时自行编码。
        let rgb = max(color.rgb, vec3<f32>(0.0));
        let linear = select(pow((rgb + 0.055) / 1.055, vec3<f32>(2.4)), rgb / 12.92, rgb < vec3<f32>(0.04045));
        return vec4<f32>(linear, color.a);
    }
    return color;
}
