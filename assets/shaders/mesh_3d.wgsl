// RustForge Engine — 3D Cook-Torrance PBR, Texture Mapping, Multi-Light & PCF Soft Shadow Shader

const PI: f32 = 3.14159265359;

struct Camera3DUniform {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
};

struct LightingUniform {
    ambient_color: vec4<f32>,     // rgb = sky ambient color, w = intensity
    dir_direction: vec4<f32>,     // xyz = normalized light travel direction
    dir_color: vec4<f32>,         // rgb = color, w = intensity
    point_position: vec4<f32>,    // xyz = world position, w = range
    point_color: vec4<f32>,       // rgb = color, w = intensity
    spot_position: vec4<f32>,     // xyz = world position, w = range
    spot_direction: vec4<f32>,    // xyz = normalized aim direction, w = cos(outer_angle)
    spot_color: vec4<f32>,        // rgb = color, w = intensity
    spot_params: vec4<f32>,       // x = cos(inner_angle)
    light_view_proj: mat4x4<f32>, // directional shadow camera orthographic VP
    shadow_params: vec4<f32>,     // x = enabled (0/1), y = depth_bias, z = texel_size, w = strength
};

struct ObjectUniform {
    model: mat4x4<f32>,
    normal_matrix: mat4x4<f32>,
    base_color: vec4<f32>,
    material_params: vec4<f32>,   // x = roughness, y = metallic, z = ambient_strength
};

@group(0) @binding(0)
var<uniform> camera: Camera3DUniform;

@group(0) @binding(1)
var<uniform> lighting: LightingUniform;

@group(0) @binding(2)
var shadow_map: texture_depth_2d;

@group(0) @binding(3)
var shadow_sampler: sampler_comparison;

@group(1) @binding(0)
var<uniform> object: ObjectUniform;

@group(2) @binding(0)
var albedo_texture: texture_2d<f32>;

@group(2) @binding(1)
var albedo_sampler: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) vertex_color: vec4<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    let world_pos4 = object.model * vec4<f32>(input.position, 1.0);
    let world_normal = normalize((object.normal_matrix * vec4<f32>(input.normal, 0.0)).xyz);

    var out: VertexOutput;
    out.clip_position = camera.view_proj * world_pos4;
    out.world_pos = world_pos4.xyz;
    out.world_normal = world_normal;
    out.uv = input.uv;
    out.vertex_color = input.color;
    return out;
}

fn distribution_ggx(ndoth: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let denom = (ndoth * ndoth * (a2 - 1.0) + 1.0);
    return a2 / max(PI * denom * denom, 0.0001);
}

fn geometry_schlick_ggx(ndotv: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return ndotv / max(ndotv * (1.0 - k) + k, 0.0001);
}

fn geometry_smith(ndotv: f32, ndotl: f32, roughness: f32) -> f32 {
    return geometry_schlick_ggx(ndotv, roughness) * geometry_schlick_ggx(ndotl, roughness);
}

fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

fn evaluate_pbr_light(
    n: vec3<f32>,
    v: vec3<f32>,
    l: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    roughness: f32,
    metallic: f32,
    f0: vec3<f32>,
) -> vec3<f32> {
    let ndotl = max(dot(n, l), 0.0);
    if (ndotl <= 0.0001) {
        return vec3<f32>(0.0);
    }
    let ndotv = max(dot(n, v), 0.001);
    let h = normalize(v + l);
    let ndoth = max(dot(n, h), 0.0);
    let hdoth = max(dot(h, v), 0.0);

    let ndf = distribution_ggx(ndoth, roughness);
    let g = geometry_smith(ndotv, ndotl, roughness);
    let f = fresnel_schlick(hdoth, f0);

    let specular = (ndf * g * f) / max(4.0 * ndotv * ndotl, 0.001);
    let kd = (vec3<f32>(1.0) - f) * (1.0 - metallic);
    let diffuse = kd * albedo / PI;

    return (diffuse + specular) * radiance * ndotl;
}

/// Evaluates 3x3 hardware PCF directional shadow visibility in `[1.0 - strength, 1.0]`.
/// All `textureSampleCompare` calls execute in uniform control flow for WGSL validation.
fn sample_directional_shadow(world_pos: vec3<f32>, world_normal: vec3<f32>, dir_l: vec3<f32>) -> f32 {
    let normal_offset = world_normal * 0.032;
    let light_clip = lighting.light_view_proj * vec4<f32>(world_pos + normal_offset, 1.0);
    let ndc = light_clip.xyz / max(light_clip.w, 0.0001);
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);

    let ndotl = max(dot(world_normal, dir_l), 0.0);
    let bias = max(lighting.shadow_params.y * (1.0 - ndotl), lighting.shadow_params.y * 0.35);
    let depth_ref = clamp(ndc.z - bias, 0.0, 1.0);
    let texel = lighting.shadow_params.z;

    var pcf = 0.0;
    for (var oy: i32 = -1; oy <= 1; oy = oy + 1) {
        for (var ox: i32 = -1; ox <= 1; ox = ox + 1) {
            let offset = vec2<f32>(f32(ox) * texel, f32(oy) * texel);
            pcf = pcf + textureSampleCompare(shadow_map, shadow_sampler, uv + offset, depth_ref);
        }
    }
    pcf = pcf / 9.0;

    let in_bounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0 && ndc.z >= 0.0 && ndc.z <= 1.0;
    let raw_vis = select(1.0, pcf, in_bounds);
    let strength = lighting.shadow_params.w;
    let enabled = lighting.shadow_params.x;
    return mix(1.0, mix(1.0 - strength, 1.0, raw_vis), enabled);
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(input.world_normal);
    let v = normalize(camera.camera_pos.xyz - input.world_pos);

    let tex_color = textureSample(albedo_texture, albedo_sampler, input.uv);
    let albedo = tex_color.rgb * object.base_color.rgb * input.vertex_color.rgb;
    let alpha = tex_color.a * object.base_color.a * input.vertex_color.a;

    let roughness = clamp(object.material_params.x, 0.05, 1.0);
    let metallic = clamp(object.material_params.y, 0.0, 1.0);
    let ambient_strength = object.material_params.z;
    let f0 = mix(vec3<f32>(0.04, 0.04, 0.04), albedo, metallic);

    // Environment hemisphere IBL approximation (sky zenith -> horizon -> ground bounce)
    let hemi = n.y * 0.5 + 0.5;
    let sky_env = lighting.ambient_color.rgb;
    let ground_env = vec3<f32>(0.16, 0.18, 0.23);
    let env_diffuse = mix(ground_env, sky_env, hemi) * lighting.ambient_color.w;
    let r_vec = reflect(-v, n);
    let env_spec_tint = mix(ground_env, sky_env * 1.25, r_vec.y * 0.5 + 0.5);
    let fresnel_env = fresnel_schlick(max(dot(n, v), 0.0), f0);
    let ambient = (albedo * (1.0 - metallic * 0.65) * env_diffuse
        + fresnel_env * env_spec_tint * (1.0 - roughness * 0.75) * 0.45) * ambient_strength;

    var lo = vec3<f32>(0.0);

    // 1. Directional Key Light with real-time 3x3 PCF soft shadows
    let dir_l = normalize(-lighting.dir_direction.xyz);
    let shadow_vis = sample_directional_shadow(input.world_pos, n, dir_l);
    let dir_rad = lighting.dir_color.rgb * lighting.dir_color.w * shadow_vis;
    lo = lo + evaluate_pbr_light(n, v, dir_l, dir_rad, albedo, roughness, metallic, f0);

    // 2. Point Accent Light
    let to_point = lighting.point_position.xyz - input.world_pos;
    let point_dist = length(to_point);
    let point_range = max(lighting.point_position.w, 0.001);
    let point_norm = clamp(1.0 - point_dist / point_range, 0.0, 1.0);
    let point_atten = point_norm * point_norm;
    let point_l = to_point / max(point_dist, 0.0001);
    let point_rad = lighting.point_color.rgb * lighting.point_color.w * point_atten;
    lo = lo + evaluate_pbr_light(n, v, point_l, point_rad, albedo, roughness, metallic, f0);

    // 3. Spot Light with smooth cone falloff
    let to_spot = lighting.spot_position.xyz - input.world_pos;
    let spot_dist = length(to_spot);
    let spot_range = max(lighting.spot_position.w, 0.001);
    let spot_norm = clamp(1.0 - spot_dist / spot_range, 0.0, 1.0);
    let spot_atten = spot_norm * spot_norm;
    let spot_l = to_spot / max(spot_dist, 0.0001);
    let theta = dot(-spot_l, normalize(lighting.spot_direction.xyz));
    let outer_cos = lighting.spot_direction.w;
    let inner_cos = lighting.spot_params.x;
    let cone = clamp((theta - outer_cos) / max(inner_cos - outer_cos, 0.001), 0.0, 1.0);
    let spot_rad = lighting.spot_color.rgb * lighting.spot_color.w * spot_atten * cone;
    lo = lo + evaluate_pbr_light(n, v, spot_l, spot_rad, albedo, roughness, metallic, f0);

    // Gentle ACES-like filmic tone compression so bright highlights stay crisp
    let hdr = ambient + lo;
    let mapped = hdr / (hdr + vec3<f32>(0.85));
    let color = mix(hdr, mapped * 1.45, 0.35);
    return vec4<f32>(color, alpha);
}
