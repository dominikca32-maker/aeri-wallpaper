// Aeri's now-playing background in one pass, ported from its src/shader.rs (GPL-3.0; after
// Kawarp, MIT (c) 2026 Better Lyrics): the blurred cover, warped by simplex noise worked out
// on a 64x64 grid, zoomed, vignetted, saturated, with the scrim, the bars and dithering.

cbuffer U : register(b0) {
  float blend, time, intensity, zoom;
  float saturation, dim_a, dim_b, alpha;
  float2 resolution; float dither, bars_alpha;
  float gap, bar_w, bar_bottom, bar_max;
  float3 accent; float radius;
  float4 bars[6];
  float4 place_a;     // the covers: left, top, side, corner radius
  float4 place_b;
  float4 text;        // left, top, width, height
  float4 note;
  float cover_alpha_a, cover_alpha_b, shade_a, shade_b;
  float text_alpha_a, text_alpha_b, note_alpha, before_on_top;
};
Texture2D tex_a : register(t0);
Texture2D tex_b : register(t1);
Texture2D cover_a : register(t2);
Texture2D cover_b : register(t3);
Texture2D text_a : register(t4);
Texture2D text_b : register(t5);
Texture2D note_a : register(t6);
SamplerState samp : register(s0);

static const uint GRID = 64;

float3 mod289(float3 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
float2 mod289(float2 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
float3 permute(float3 x) { return mod289(((x * 34.0) + 1.0) * x); }
float snoise(float2 v) {
  const float4 C = float4(0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439);
  float2 i = floor(v + dot(v, C.yy));
  float2 x0 = v - i + dot(i, C.xx);
  float2 i1 = (x0.x > x0.y) ? float2(1, 0) : float2(0, 1);
  float4 x12 = x0.xyxy + C.xxzz;
  x12.xy -= i1;
  i = mod289(i);
  float3 p = permute(permute(i.y + float3(0, i1.y, 1)) + i.x + float3(0, i1.x, 1));
  float3 m = max(0.5 - float3(dot(x0, x0), dot(x12.xy, x12.xy), dot(x12.zw, x12.zw)), 0.0);
  m = m * m; m = m * m;
  float3 x = 2.0 * frac(p * C.www) - 1.0;
  float3 h = abs(x) - 0.5;
  float3 a0 = x - floor(x + 0.5);
  m *= 1.79284291400159 - 0.85373472095314 * (a0 * a0 + h * h);
  float3 g;
  g.x = a0.x * x0.x + h.x * x0.y;
  g.yz = a0.yz * x12.xz + h.yz * x12.yw;
  return 130.0 * dot(m, g);
}

struct V { float4 pos : SV_Position; float2 uv : UV; float2 warped : WARP; };

V vs(uint id : SV_VertexID) {
  float2 p = float2(id % (GRID + 1), id / (GRID + 1)) / GRID;
  V o;
  o.uv = float2(p.x, 1.0 - p.y);
  float2 uv = (o.uv - 0.5) / zoom + 0.5;
  float t = time * 0.05;
  float centre = 1.0 - smoothstep(0.0, 0.7, length(uv - 0.5));
  float n1 = snoise(uv * 0.35 + float2(t, t * 0.7));
  float n2 = snoise(uv * 0.35 + float2(-t * 0.8, t * 0.5) + 50.0);
  float n3 = snoise(uv * 0.9 + float2(t * 1.2, -t) + float2(100, 0));
  float n4 = snoise(uv * 0.9 + float2(-t, t * 1.1) + float2(0, 100));
  o.warped = uv + float2(n1 * 0.65 + n3 * 0.35, n2 * 0.65 + n4 * 0.35) * centre * intensity;
  o.pos = float4(p * 2.0 - 1.0, 0, 1);
  return o;
}

float hash(float3 p) {
  p = frac(p * 0.1031);
  p += dot(p, p.zyx + 31.32);
  return frac((p.x + p.y) * p.z);
}

float3 grade(float3 c) {
  float gray = dot(c, float3(0.299, 0.587, 0.114));
  return lerp(gray.xxx, c, saturation);
}

float box(float2 p, float2 mid, float2 half_size, float r) {
  float2 q = abs(p - mid) - half_size + r;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

float3 put(Texture2D cover, float4 place, float strength, float shadow, float3 color, float2 pos) {
  float side = place.z;
  float2 at = (pos - place.xy) / max(side, 1.0);
  [branch] if (strength + shadow > 0.0 && all(at > -0.25) && all(at < 1.25)) {
    float4 c = cover.SampleLevel(samp, saturate(at), max(log2(512.0 / max(side, 1.0)) - 0.3, 0.0));
    float2 mid = place.xy + side * 0.5;
    float shade = saturate(1.0 - box(pos, mid + float2(0, side * 0.03), side * 0.5, place.w) / (side * 0.16));
    color *= 1.0 - 0.45 * shade * shade * c.a * shadow;
    float a = saturate(0.5 - box(pos, mid, side * 0.5, place.w)) * strength;
    color = color * (1.0 - c.a * a) + c.rgb * a;
  }
  return color;
}

float4 ps(V i) : SV_Target {
  float2 w = saturate(i.warped);
  float3 color = grade(tex_a.SampleLevel(samp, w, 0).rgb) * dim_a;
  [branch] if (blend < 1.0) color = lerp(grade(tex_b.SampleLevel(samp, w, 0).rgb) * dim_b, color, blend);
  float2 c = i.uv - 0.5;
  // The vignette, then the scrim: black, 18 % at the top to 42 % at the bottom.
  color = saturate(color * (1.0 - dot(c, c) * 0.3)) * (1.0 - lerp(0.18, 0.42, i.uv.y));

  [branch] if (bars_alpha > 0.0 && i.pos.y < bar_bottom && i.pos.y > bar_bottom - bar_max - 1.0) {
    float step = bar_w + gap;
    int n = clamp((int)floor((i.pos.x - gap * 0.5) / step), 0, 23);
    float high = max(bars[n >> 2][n & 3] * bar_max, radius);
    float2 half_size = float2(bar_w, high) * 0.5;
    float2 mid = float2(gap + n * step + half_size.x, bar_bottom - half_size.y);
    float r = min(radius, half_size.y);
    float d = box(i.pos.xy, mid, half_size, r);
    color = lerp(color, accent, 0.35 * bars_alpha * saturate(0.5 - d));
  }
  // The covers, each with a soft shadow, and the title and artist under them.
  if (before_on_top > 0.5) {
    color = put(cover_a, place_a, cover_alpha_a, shade_a, color, i.pos.xy);
    color = put(cover_b, place_b, cover_alpha_b, shade_b, color, i.pos.xy);
  } else {
    color = put(cover_b, place_b, cover_alpha_b, shade_b, color, i.pos.xy);
    color = put(cover_a, place_a, cover_alpha_a, shade_a, color, i.pos.xy);
  }
  float2 t = (i.pos.xy - text.xy) / max(text.zw, 1.0);
  [branch] if (text_alpha_a + text_alpha_b > 0.0 && all(t > 0.0) && all(t < 1.0))
    color = lerp(color, 1.0, saturate(text_b.SampleLevel(samp, t, 0).r * text_alpha_b + text_a.SampleLevel(samp, t, 0).r * text_alpha_a));
  t = (i.pos.xy - note.xy) / max(note.zw, 1.0);
  [branch] if (note_alpha > 0.0 && all(t > 0.0) && all(t < 1.0)) color = lerp(color, 1.0, note_a.SampleLevel(samp, t, 0).r * note_alpha);
  color += (hash(float3(floor(i.pos.xy), floor(time * 30.0))) - 0.5) * dither;
  return float4(saturate(color) * alpha, alpha);
}
