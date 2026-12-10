pub const SHADER: &str = r#"
struct Uniforms {
    angle: f32,
    _pad: vec3<f32>,
};

@group(0) @binding(0) var paper_tex: texture_2d<f32>;
@group(0) @binding(1) var crayon_tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var<uniform> u: Uniforms;

struct VSOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) facing: f32,
};

// A quad that rotates around the vertical axis through the centre of the
// page. At angle 0 it fills the viewport; at PI it shows the back. The
// depth term gives a simple perspective divide so the page narrows as it
// turns instead of flattening linearly.
@vertex
fn vs_main(@location(0) pos: vec2<f32>, @location(1) uv: vec2<f32>) -> VSOut {
    let s = sin(u.angle);
    let c = cos(u.angle);
    let z = pos.x * s;
    let depth = 2.6 - z;
    var out: VSOut;
    out.position = vec4<f32>(pos.x * c, pos.y, 0.0, depth / 2.6);
    out.uv = uv;
    out.facing = c;
    return out;
}

@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    // The back of the page is viewed mirrored, so mirror the horizontal
    // texture coordinate to keep the editor reading left to right.
    var uv = in.uv;
    if in.facing < 0.0 {
        uv.x = 1.0 - uv.x;
    }
    let paper = textureSample(paper_tex, samp, uv).rgb;
    let ink = textureSample(crayon_tex, samp, uv).rgb;
    return vec4<f32>(paper * ink, 1.0);
}
"#;
