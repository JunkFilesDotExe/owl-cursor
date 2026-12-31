// The same sums as src/owl.hlsl in the main program. The layouts here and in shapes.rs must match.
struct Hide { at: vec4f, right: vec4f, down: vec4f, along: vec4f, toward: vec4f, a: vec4f, b: vec4f, rule: vec4f, origin: vec4f }
struct Frame { size: vec4f, hides: array<Hide, 8> } // size: 2/width, 2/height
@group(0) @binding(0) var<uniform> frame: Frame;

struct In { @location(0) p01: vec4f, @location(1) p2r: vec4f, @location(2) r2: f32, @location(3) color: vec4f, @location(4) kind: u32, @builtin(vertex_index) n: u32 }
struct Mid { @builtin(position) at: vec4f, @location(0) @interpolate(flat) p01: vec4f, @location(1) @interpolate(flat) p2r: vec4f, @location(2) @interpolate(flat) r2: f32, @location(3) @interpolate(flat) color: vec4f, @location(4) @interpolate(flat) kind: u32 }

@vertex fn vs(i: In) -> Mid {
    let a = i.p01.xy; let b = i.p01.zw; let c = i.p2r.xy; var p: vec2f;
    if (i.kind & 1u) != 0u {
        var q = a; if i.n == 1u { q = b; } else if i.n == 2u { q = c; }
        if (i.kind & 4u) != 0u { p = q; } else { p = a + (q - a) * i.p2r.z; }
    } else {
        let r = vec3f(i.p2r.zw, i.r2) + 1.0;
        let lo = min(a - r.x, min(b - r.y, c - r.z)); let hi = max(a + r.x, max(b + r.y, c + r.z));
        var n = i.n; if n >= 3u { n = 6u - n; }
        p = vec2f(select(lo.x, hi.x, (n & 1u) != 0u), select(lo.y, hi.y, (n & 2u) != 0u));
        if i.n == 3u { p = hi; }
    }
    return Mid(vec4f(p.x * frame.size.x - 1.0, 1.0 - p.y * frame.size.y, 0.0, 1.0), i.p01, i.p2r, i.r2, i.color, i.kind);
}

// How far outside two balls with a skin over them.
fn skin(at: vec2f, a: vec2f, ra: f32, b: vec2f, rb: f32) -> f32 {
    var d = b - a; let h = length(d);
    if h <= abs(ra - rb) + 1e-3 { if ra > rb { return length(at - a) - ra; } return length(at - b) - rb; }
    d /= h; let p = at - a; let q = vec2f(abs(p.x * d.y - p.y * d.x), dot(p, d));
    let s = (ra - rb) / h; let c = sqrt(1.0 - s * s); let k = dot(q, vec2f(-s, c));
    if k < 0.0 { return length(q) - ra; } if k > c * h { return length(q - vec2f(0.0, h)) - rb; } return dot(q, vec2f(c, s)) - ra;
}
// x: how far a pixel is inside the edge (below 0). y: by how much the part may cover it (above 0). See Hide::at_pixel.
fn ground(n: u32, p: vec2f) -> vec2f {
    let rule = frame.hides[n].rule; let along = frame.hides[n].along; let toward = frame.hides[n].toward; let ha = frame.hides[n].a; let hb = frame.hides[n].b;
    let a = along.xyz; let b = frame.hides[n].at.xyz + frame.hides[n].right.xyz * p.x + frame.hides[n].down.xyz * p.y;
    let ab = dot(a, b); let aa = along.w; let near2 = dot(b, b) - ab * ab / aa;
    let d = b + a * (sqrt(max(1.0 - near2, 0.0) / aa) - ab / aa); let depth = toward.w + dot(toward.xyz, d); var f: f32;
    if rule.x < 0.5 { let u = dot(d, ha.xyz) - ha.w; let v = dot(d, hb.xyz) - hb.w; let m = max(0.7 - abs(u - v), 0.0); f = min(u, v) - m * m * 0.357; }
    else if rule.x < 1.5 { f = rule.y - depth; }
    else {
        let o = frame.hides[n].origin; var q = vec2f(p.x - o.x, o.y - p.y) / rule.z - ha.xy; let e = hb.xy - ha.xy;
        let t = saturate(dot(q, e) / max(dot(e, e), 0.01)); let r = mix(ha.w, hb.w, t); q -= e * t;
        f = mix(ha.z, hb.z, t) + sqrt(max(r * r - dot(q, q), 0.0)) + 3.0 - depth;
    }
    return vec2f(sqrt(max(near2, 0.0)) - 1.0, f);
}
fn shows(n: u32, p: vec2f, seam: bool) -> f32 {
    let rule = frame.hides[n].rule; let here = ground(n, p); let wide = rule.w; let far = wide + 1.5; let foot = rule.x > 0.5 && rule.x < 1.5;
    let ex = ground(n, p + vec2f(1.0, 0.0)).x - here.x; let ey = ground(n, p + vec2f(0.0, 1.0)).x - here.x;
    var outside = 0.0; if here.x >= -0.2 { outside = saturate(here.x / max(sqrt(ex * ex + ey * ey), 0.002) + 0.5); }
    // Look around for the nearest place where the part stops being allowed.
    var near = far;
    if here.x < 0.0 || foot {
        for (var i = 0; i < 16; i++) {
            let way = vec2f(cos(f32(i) * 0.39269908), sin(f32(i) * 0.39269908)); var last = here; var start = 0.0;
            for (var j = 1; j <= 3; j++) {
                let to = far * f32(j) / 3.0; let there = ground(n, p + way * to);
                if there.x >= 0.0 && !foot { break; }
                if (there.y > 0.0) != (last.y > 0.0) { near = min(near, mix(start, to, last.y / (last.y - there.y))); break; }
                last = there; start = to;
            }
        }
    }
    let ok = saturate(select(0.5 - near, near + 0.5, here.y > 0.0));
    if seam { return ok * saturate(wide + 0.5 - near) * (1.0 - outside); } if foot { return ok; } return max(outside, ok);
}
// How far a point is from the line through a and b, on the side where c is.
fn side(p: vec2f, a: vec2f, b: vec2f, c: vec2f) -> f32 { let e = b - a; let n = vec2f(-e.y, e.x) / max(length(e), 1e-4); return dot(p - a, n) * select(1.0, -1.0, dot(c - a, n) < 0.0); }

@fragment fn ps(i: Mid) -> @location(0) vec4f {
    let p = i.at.xy; let a = i.p01.xy; let b = i.p01.zw; let c = i.p2r.xy; var cover: f32;
    if (i.kind & 4u) != 0u {
        let r = vec3f(i.p2r.zw, i.r2); let away = vec3f(side(p, a, b, c), side(p, b, c, a), side(p, c, a, b)) + (1.0 - r) * 9.0;
        cover = saturate(min(away.x, min(away.y, away.z)) + 0.5);
    } else if (i.kind & 1u) != 0u { cover = saturate(side(p, b, c, a) + 0.5); }
    else { cover = saturate(0.5 - min(skin(p, a, i.p2r.z, b, i.p2r.w), skin(p, b, i.p2r.w, c, i.r2))); }
    let hide = i.kind >> 8u; if hide > 0u && cover > 0.0 { cover *= shows(hide - 1u, p, (i.kind & 2u) != 0u); }
    let alpha = i.color.a * cover; return vec4f(i.color.rgb * alpha, alpha);
}
