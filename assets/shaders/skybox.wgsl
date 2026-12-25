// RustForge Engine — Procedural Atmospheric Studio Skybox Shader (Milestone 8)

struct Camera3DUniform {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
};

struct LightingUniform {
    ambient_color: vec4<f32>,
    dir_direction: vec4<f32>,
    dir_color: vec4<f32>,
    point_position: vec4<f32>,
    point_color: vec4<f32>,
    spot_position: vec4<f32>,
    spot_direction: vec4<f32>,
    spot_color: vec4<f32>,
    spot_params: vec4<f32>,
    light_view_proj: mat4x4<f32>,
    shadow_params: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: Camera3DUniform;

@group(0) @binding(1)
var<uniform> lighting: LightingUniform;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VertexOutput {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let p = positions[vid];
    var out: VertexOutput;
    // Depth z = 1.0 places skybox cleanly at the far clip plane behind all 3D geometry.
    out.clip_position = vec4<f32>(p, 1.0, 1.0);
    out.ndc = p;
    return out;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let near_world = camera.inv_view_proj * vec4<f32>(input.ndc, 0.0, 1.0);
    let far_world = camera.inv_view_proj * vec4<f32>(input.ndc, 1.0, 1.0);
    let ray_dir = normalize((far_world.xyz / far_world.w) - (near_world.xyz / near_world.w));

    let up = clamp(ray_dir.y, -1.0, 1.0);
    let zenith = vec3<f32>(0.045, 0.075, 0.145);
    let horizon = vec3<f32>(0.155, 0.215, 0.305);
    let ground = vec3<f32>(0.055, 0.062, 0.082);

    var sky = mix(horizon, zenith, pow(max(up, 0.0), 0.55));
    if (up < 0.0) {
        sky = mix(horizon * 0.72, ground, pow(min(-up, 1.0), 0.45));
    }

    // Subtle directional sun halo & disc aligned with the active DirectionalLight
    let sun_dir = normalize(-lighting.dir_direction.xyz);
    let sun_align = max(dot(ray_dir, sun_dir), 0.0);
    let halo = pow(sun_align, 24.0) * 0.28;
    let disc = smoothstep(0.9965, 0.9992, sun_align) * 0.95;
    let sun_color = lighting.dir_color.rgb;

    let final_color = sky + sun_color * (halo + disc);
    return vec4<f32>(final_color, 1.0);
}
