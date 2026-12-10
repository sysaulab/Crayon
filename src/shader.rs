pub const SHADER: &str = r#"
struct VSOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}
@group(0) @binding(0) var paper_tex: texture_2d<f32>;
@group(0) @binding(1) var crayon_tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VSOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0),
    );
    var out: VSOut;
    out.position = vec4<f32>(pos[idx], 0.0, 1.0);
    let uv = (pos[idx] + vec2<f32>(1.0)) * 0.5;
    out.uv = vec2<f32>(uv.x, 1.0 - uv.y);
    return out;
}

@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    let paper = textureSample(paper_tex, samp, in.uv).rgb;
    let crayon = textureSample(crayon_tex, samp, in.uv).rgb;
    return vec4<f32>(paper * crayon, 1.0);
}
"#;
