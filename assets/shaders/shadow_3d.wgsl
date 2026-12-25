// RustForge Engine — 3D Directional Shadow Map Depth Pass Shader (2048x2048 Depth32Float)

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

struct ObjectUniform {
    model: mat4x4<f32>,
    normal_matrix: mat4x4<f32>,
    base_color: vec4<f32>,
    material_params: vec4<f32>,
};

@group(0) @binding(1)
var<uniform> lighting: LightingUniform;

@group(1) @binding(0)
var<uniform> object: ObjectUniform;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> @builtin(position) vec4<f32> {
    let world_pos = object.model * vec4<f32>(input.position, 1.0);
    return lighting.light_view_proj * world_pos;
}
