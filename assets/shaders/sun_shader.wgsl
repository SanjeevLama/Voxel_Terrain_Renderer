// vertex part
struct VertexInput {
    // vertex
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,

    // instance
    @location(3) m0 : vec4<f32>,
    @location(4) m1 : vec4<f32>,
    @location(5) m2 : vec4<f32>,
    @location(6) m3 : vec4<f32>,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) world_position: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct Camera{
    position: vec3<f32>,
    view_matrix: mat4x4<f32>,
    vp: mat4x4<f32>,
    fov: f32,
    aspect: f32,
}
@group(0) @binding(0)
var<uniform> camera: Camera;

struct Light {
    direction: vec3<f32>,
    color: vec3<f32>,
    ambient: vec3<f32>,
    diffuse: vec3<f32>,
    specular: vec3<f32>,
};
@group(1) @binding(0)
var<uniform> light: Light;

@group(2) @binding(0) var sun_sampler: sampler;
@group(2) @binding(1) var sun_texture: texture_2d<f32>;


@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;

    let model = mat4x4<f32>(
        input.m0,
        input.m1,
        input.m2,
        input.m3,
    );

    // Position → clip space
    output.position = camera.vp * model * vec4<f32>(input.position, 1.0);

    output.normal = (model * vec4<f32>(input.normal, 0.0)).xyz ;

    // World position (for lighting)
    let world = model * vec4<f32>(input.position, 1.0);
    output.world_position = world.xyz;

    output.uv = input.uv;
    return output;
}

// fragment part
struct FragmentInput {
    @location(0) normal: vec3<f32>,
    @location(1) world_position: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

@fragment
fn fs_main(input: FragmentInput) -> @location(0) vec4<f32> {
    let color = textureSample(sun_texture, sun_sampler, input.uv);
    return color;
}
