struct Camera { view_projection: mat4x4<f32> }
@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var cell_texture: texture_2d<f32>;
@group(1) @binding(1) var cell_sampler: sampler;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) texture_strength: f32,
}

@vertex
fn vs_main(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>,
           @location(2) color: vec4<f32>, @location(3) uv: vec2<f32>,
           @location(4) texture_strength: f32) -> VertexOutput {
    var out: VertexOutput;
    out.position = camera.view_projection * vec4<f32>(position, 1.0);
    out.normal = normal;
    out.color = color;
    out.uv = uv;
    out.texture_strength = texture_strength;
    return out;
}

@fragment
fn fs_main(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let normal = select(-normalize(in.normal), normalize(in.normal), front);
    let light = normalize(vec3<f32>(0.4, 0.9, 0.5));
    let diffuse = 0.35 + 0.65 * max(dot(normal, light), 0.0);
    let pattern = textureSample(cell_texture, cell_sampler, in.uv).r;
    let textured = mix(in.color.rgb * 0.25, vec3<f32>(0.95), pattern);
    let color = mix(in.color.rgb, textured, in.texture_strength);
    return vec4<f32>(color * diffuse, in.color.a);
}
