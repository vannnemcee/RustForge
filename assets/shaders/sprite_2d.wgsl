// RustForge Engine — 2D Batched Sprite & Dynamic 2D Lighting Shader (Milestones 4 & 7)

struct Camera2DUniform {
    view_proj: mat4x4<f32>,
};

struct Lighting2DUniform {
    ambient: vec4<f32>,                       // rgb = ambient color, w = intensity
    light_count: vec4<u32>,                   // x = active light count (0..=8)
    light_pos_radius: array<vec4<f32>, 8>,    // xy = world pos, z = radius, w = unused
    light_color_intensity: array<vec4<f32>, 8>, // rgb = color, w = intensity
};

@group(0) @binding(0)
var<uniform> camera: Camera2DUniform;

@group(0) @binding(1)
var<uniform> lighting: Lighting2DUniform;

@group(1) @binding(0)
var sprite_texture: texture_2d<f32>;

@group(1) @binding(1)
var sprite_sampler: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) world_pos: vec2<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(input.position, 1.0);
    out.uv = input.uv;
    out.color = input.color;
    out.world_pos = input.position.xy;
    return out;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let sampled = textureSample(sprite_texture, sprite_sampler, input.uv);
    let tinted = sampled * input.color;
    if (tinted.a <= 0.001) {
        discard;
    }

    var light_accum = lighting.ambient.rgb * lighting.ambient.w;
    let count = min(lighting.light_count.x, 8u);
    for (var i = 0u; i < count; i = i + 1u) {
        let lp = lighting.light_pos_radius[i];
        let lc = lighting.light_color_intensity[i];
        let dist = distance(input.world_pos, lp.xy);
        let radius = max(lp.z, 1.0);
        let atten = clamp(1.0 - dist / radius, 0.0, 1.0);
        let smooth_atten = atten * atten;
        light_accum = light_accum + lc.rgb * (lc.w * smooth_atten);
    }

    return vec4<f32>(tinted.rgb * light_accum, tinted.a);
}
