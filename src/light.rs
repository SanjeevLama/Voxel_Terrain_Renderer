#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Light {
    pub direction: [f32; 3],
    pub _padding1: u32,
    pub color: [f32; 3],
    pub _padding2: u32,
    pub ambient: [f32; 3],
    pub _padding3: u32,
    pub diffuse: [f32; 3],
    pub _padding4: u32,
    pub specular: [f32; 3],
    pub _padding5: u32,
}
