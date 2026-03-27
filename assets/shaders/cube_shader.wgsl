// vertex input
struct VertexInput {
    // vertex
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: u32,

    // instance
    @location(3) m0 : vec4<f32>,
    @location(4) m1 : vec4<f32>,
    @location(5) m2 : vec4<f32>,
    @location(6) m3 : vec4<f32>,
};
// vertex output
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) world_position: vec3<f32>,
    @location(2) color: u32,
};
// camera
struct Camera{
    position: vec3<f32>,
    view_matrix: mat4x4<f32>,
    vp: mat4x4<f32>,
    fov: f32,
    aspect: f32,
}
@group(0) @binding(0)
var<uniform> camera: Camera;
// light
struct Light {
    direction: vec3<f32>,
    color: vec3<f32>,
    ambient: vec3<f32>,
    diffuse: vec3<f32>,
    specular: vec3<f32>,
};
@group(1) @binding(0)
var<uniform> light: Light;
// fog
struct Fog{
    color: vec3<f32>,
    density: f32,
}
@group(2) @binding(0)
var<uniform> fog: Fog;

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

    output.color = input.color;
    return output;
}

// fragment part
struct FragmentInput {
    @location(0) normal: vec3<f32>,
    @location(1) world_position: vec3<f32>,
    @location(2) color: u32,
};

@fragment
fn fs_main(input: FragmentInput) -> @location(0) vec4<f32> {
    let colors = array<vec3<f32>, 5>(
        vec3<f32>(0.0,0.0,0.0),
        vec3<f32>(0.4824, 0.7882, 0.4196),
        vec3<f32>(0.36,0.22,0.12),
        vec3<f32>(0.22,0.48,0.20),
        vec3<f32>(1.0,0.0,0.0),
    );

    let object_color = colors[input.color];

    let normal = input.normal;

    // light calculation
    let light_dir = normalize(-light.direction);

    // ambient
    let ambient = light.ambient * object_color * vec3<f32>(0.4784, 0.6118, 0.7765); // ambient shadow color value

    // diffuse
    let diffuse_strength = max(dot(normal, light_dir), 0.0);
    let diffuse = object_color * light.color * light.diffuse * diffuse_strength;

    // final color
    let color_after_light = (ambient + diffuse);

    // fog calculation
    let to_camera = input.world_position - camera.position;

    let distance = length(to_camera);

    let fog_density = fog.density;

    let fog_factor = exp(-(distance * fog_density) * (distance * fog_density));

    let clamped_fog = clamp(fog_factor, 0.0, 1.0);

    let view_dir = normalize(to_camera);

    // Match sky gradient math
    let t = clamp(view_dir.y * 0.5 + 0.5, 0.0, 1.0);

    let zenith_color = vec3<f32>(0.3098, 0.6431, 0.9569);
    let horizon_color = vec3<f32>(0.6588, 0.8471, 0.9176);

    let fog_color = mix(horizon_color, zenith_color, t);

    let final_color = mix(fog_color, color_after_light, clamped_fog);

    return vec4<f32>(final_color, 1.0);
}
