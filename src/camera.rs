use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct CameraUniform {
    pub position: [f32; 3],
    pub _padding1: u32,
    pub view_matrix: [[f32; 4]; 4],
    pub vp: [[f32; 4]; 4],
    pub fov: f32,
    pub aspect: f32,
    pub _padding2: [f32; 2],
}

pub struct Camera {
    pub eye: Vec3,
    pub up: Vec3,
    pub target: Vec3,
    pub fov: f32,
    pub aspect: f32,
    pub far: f32,
    pub near: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub left_pressed: bool,
}

impl Camera {
    pub fn projection_matrix(&self) -> Mat4 {
        Mat4::perspective_rh(self.fov, self.aspect, self.near, self.far)
    }
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.eye, self.target, self.up)
    }
}
