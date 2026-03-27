struct VertexInput {
    @location(0) position: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) view_dir: vec3<f32>,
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

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    output.clip_position = vec4<f32>(input.position, 0.0, 1.0);

    let camera_dir = normalize(vec3<f32>(
            input.position.x * tan(camera.fov * 0.5) * camera.aspect,
            input.position.y * tan(camera.fov * 0.5),
            -1.0, // Looking forward
        ));

    let view_rot = mat3x3<f32>(
        camera.view_matrix[0].xyz,
        camera.view_matrix[1].xyz,
        camera.view_matrix[2].xyz,
    );
    let world_rot = transpose(view_rot);

    output.view_dir = world_rot * camera_dir;

    return output;
}

struct FragmentInput {
    @location(0) view_dir: vec3<f32>,
};
@fragment
fn fs_main(input: FragmentInput) -> @location(0) vec4<f32> {
    let zenith_color = vec3<f32>(0.3098, 0.6431, 0.9569);
    let horizon_color = vec3<f32>(0.6588, 0.8471, 0.9176);

    let t = clamp(input.view_dir.y * 0.5 + 0.5, 0.0, 1.0);

    let color = mix(horizon_color, zenith_color, t);

    return vec4<f32>(color, 1.0);
}
