// Fills the shapes from shapes.rs. The layouts here and there must match.
struct Hide { float4 at, right, down, along, toward, a, b, rule, origin; };
cbuffer Frame : register(b0) { float4 size; Hide hides[8]; }; // size: 2/width, 2/height

struct In  { float4 p01 : A; float4 p2r : B; float r2 : C; float4 color : D; uint kind : E; uint n : SV_VertexID; };
struct Mid { float4 at : SV_Position; nointerpolation float4 p01 : A; nointerpolation float4 p2r : B; nointerpolation float r2 : C; nointerpolation float4 color : D; nointerpolation uint kind : E; };

Mid vs(In i) {
    Mid o; float2 a = i.p01.xy, b = i.p01.zw, c = i.p2r.xy, p;
    if (i.kind & 1) {
        float2 q = i.n == 1 ? b : i.n == 2 ? c : a; p = (i.kind & 4) ? q : a + (q - a) * i.p2r.z;
    } else {
        float3 r = float3(i.p2r.zw, i.r2) + 1;
        float2 lo = min(a - r.x, min(b - r.y, c - r.z)), hi = max(a + r.x, max(b + r.y, c + r.z));
        uint n = i.n < 3 ? i.n : 6 - i.n; // 0 1 2, 3 2 1
        p = float2((n & 1) ? hi.x : lo.x, (n & 2) ? hi.y : lo.y);
        if (i.n == 3) p = hi;
    }
    o.at = float4(p.x * size.x - 1, 1 - p.y * size.y, 0, 1);
    o.p01 = i.p01; o.p2r = i.p2r; o.r2 = i.r2; o.color = i.color; o.kind = i.kind;
    return o;
}

// How far outside two balls with a skin over them.
float skin(float2 p, float2 a, float ra, float2 b, float rb) {
    float2 d = b - a; float h = length(d);
    if (h <= abs(ra - rb) + 1e-3) return ra > rb ? length(p - a) - ra : length(p - b) - rb;
    d /= h; p -= a; float2 q = float2(abs(p.x * d.y - p.y * d.x), dot(p, d));
    float s = (ra - rb) / h, c = sqrt(1 - s * s), k = dot(q, float2(-s, c));
    return k < 0 ? length(q) - ra : k > c * h ? length(q - float2(0, h)) - rb : dot(q, float2(c, s)) - ra;
}

// x: how far a pixel is inside the edge (below 0). y: by how much the part may cover it (above 0). See Hide::at_pixel.
float2 ground(Hide h, float2 p) {
    float3 a = h.along.xyz, b = h.at.xyz + h.right.xyz * p.x + h.down.xyz * p.y;
    float ab = dot(a, b), aa = h.along.w, near2 = dot(b, b) - ab * ab / aa;
    float3 d = b + a * (sqrt(max(1 - near2, 0) / aa) - ab / aa);
    float depth = h.toward.w + dot(h.toward.xyz, d), f;
    if (h.rule.x < 0.5) { float u = dot(d, h.a.xyz) - h.a.w, v = dot(d, h.b.xyz) - h.b.w, m = max(0.7 - abs(u - v), 0); f = min(u, v) - m * m * 0.357; }
    else if (h.rule.x < 1.5) f = h.rule.y - depth;
    else {
        float2 q = float2(p.x - h.origin.x, h.origin.y - p.y) / h.rule.z - h.a.xy, e = h.b.xy - h.a.xy;
        float t = saturate(dot(q, e) / max(dot(e, e), 0.01)), r = lerp(h.a.w, h.b.w, t); q -= e * t;
        f = lerp(h.a.z, h.b.z, t) + sqrt(max(r * r - dot(q, q), 0)) + 3 - depth;
    }
    return float2(sqrt(max(near2, 0)) - 1, f);
}
float shows(Hide h, float2 p, bool seam) {
    float2 here = ground(h, p); float wide = h.rule.w, far = wide + 1.5; bool foot = h.rule.x > 0.5 && h.rule.x < 1.5;
    float ex = ground(h, p + float2(1, 0)).x - here.x, ey = ground(h, p + float2(0, 1)).x - here.x;
    float outside = here.x < -0.2 ? 0 : saturate(here.x / max(sqrt(ex * ex + ey * ey), 0.002) + 0.5);
    // Look around for the nearest place where the part stops being allowed.
    float near = far;
    if (here.x < 0 || foot) {
        [loop] for (int i = 0; i < 16; i++) {
            float2 way = float2(cos(i * 0.39269908), sin(i * 0.39269908)), last = here; float from = 0;
            [loop] for (int j = 1; j <= 3; j++) {
                float to = far * j / 3; float2 there = ground(h, p + way * to);
                if (there.x >= 0 && !foot) break;
                if ((there.y > 0) != (last.y > 0)) { near = min(near, lerp(from, to, last.y / (last.y - there.y))); break; }
                last = there; from = to;
            }
        }
    }
    float ok = saturate(here.y > 0 ? near + 0.5 : 0.5 - near);
    return seam ? ok * saturate(wide + 0.5 - near) * (1 - outside) : foot ? ok : max(outside, ok);
}

// How far a point is from the line through a and b, on the side where c is.
float side(float2 p, float2 a, float2 b, float2 c) { float2 e = b - a, n = float2(-e.y, e.x) / max(length(e), 1e-4); return dot(p - a, n) * (dot(c - a, n) < 0 ? -1 : 1); }

// Twice the area between two arrows; below 0 if the second is on the other side of the first.
float turn(float2 a, float2 b) { return a.x * b.y - a.y * b.x; }

float4 ps(Mid i) : SV_Target {
    float2 p = i.at.xy, a = i.p01.xy, b = i.p01.zw, c = i.p2r.xy; float cover;
    if (i.kind & 4) {
        float3 r = float3(i.p2r.zw, i.r2), away = float3(side(p, a, b, c), side(p, b, c, a), side(p, c, a, b));
        away += (1 - r) * 9; cover = saturate(min(away.x, min(away.y, away.z)) + 0.5);
    } else if (i.kind & 1) cover = saturate(side(p, b, c, a) + 0.5);
    else {
        float d = skin(p, a, i.p2r.z, b, i.p2r.w);
        // Three balls: the skin also joins the last to the first, and fills what lies between all three. Two come with b == c.
        if (any(b != c)) {
            d = min(d, min(skin(p, b, i.p2r.w, c, i.r2), skin(p, c, i.r2, a, i.p2r.z)));
            // Balls in a row, like a feather's, have nothing between them, so a hair's breadth does not count: along the row it is rounding.
            float way = turn(b - a, c - a) < 0 ? -1 : 1;
            float3 inside = way * float3(turn(b - a, p - a), turn(c - b, p - b), turn(a - c, p - c)) / max(float3(length(b - a), length(c - b), length(a - c)), 1e-3);
            float deep = min(inside.x, min(inside.y, inside.z)); if (deep > 0.05) d = min(d, -deep);
        }
        cover = saturate(0.5 - d);
    }
    uint hide = i.kind >> 8; if (hide > 0 && cover > 0) cover *= shows(hides[hide - 1], p, (i.kind & 2) != 0);
    float alpha = i.color.a * cover; return float4(i.color.rgb * alpha, alpha);
}
