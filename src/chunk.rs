use std::collections::HashMap;

use crate::face::Face;
use crate::matter::Matter;
use crate::vertex::Vertex;

pub const WORLD_SIZE: usize = 32;
pub const VOXEL_SIZE: f32 = 0.5;

#[derive(Clone)]
pub struct Chunk {
    pub world_data: [[[Matter; WORLD_SIZE]; WORLD_SIZE]; WORLD_SIZE],
    pub coordinate: (i32, i32, i32),
    pub vertex_buffer: Option<wgpu::Buffer>,
    pub index_buffer: Option<wgpu::Buffer>,
    pub position: Option<wgpu::Buffer>,
    pub indices_count: u32,
}

impl Chunk {
    pub fn new(coordinate: (i32, i32, i32)) -> Chunk {
        let world_data = [[[Matter::Solid; WORLD_SIZE]; WORLD_SIZE]; WORLD_SIZE];

        Self {
            world_data,
            coordinate,
            vertex_buffer: None,
            index_buffer: None,
            position: None,
            indices_count: 0,
        }
    }

    pub fn greedy_mesh(&mut self, vertices: &mut Vec<Vertex>, indices: &mut Vec<u32>) {
        for face in [
            Face::Top,
            Face::Bottom,
            Face::Left,
            Face::Right,
            Face::Front,
            Face::Back,
        ] {
            for layer in 0..WORLD_SIZE {
                let mut visited = [[false; WORLD_SIZE]; WORLD_SIZE];

                for a in 0..WORLD_SIZE {
                    for b in 0..WORLD_SIZE {
                        let (x, y, z) = face.coords_from_axes(layer, a, b);

                        if visited[a][b] || self.world_data[x][y][z] == Matter::Air {
                            continue;
                        }

                        if !face.is_exposed(x, y, z, &self.world_data) {
                            continue;
                        }

                        let material = self.world_data[x][y][z];

                        let mut width = 1;
                        while a + width < WORLD_SIZE && !visited[a + width][b] {
                            let (cx, cy, cz) = face.coords_from_axes(layer, a + width, b);

                            if self.world_data[cx][cy][cz] != material {
                                break;
                            }

                            if !face.is_exposed(cx, cy, cz, &self.world_data) {
                                break;
                            }

                            width += 1;
                        }

                        let mut breadth = 1;
                        'breadth_loop: while b + breadth < WORLD_SIZE {
                            for w in 0..width {
                                let (cx, cy, cz) = face.coords_from_axes(layer, a + w, b + breadth);

                                if visited[a + w][b + breadth] {
                                    break 'breadth_loop;
                                }
                                if self.world_data[cx][cy][cz] != material {
                                    break 'breadth_loop;
                                }
                                if !face.is_exposed(cx, cy, cz, &self.world_data) {
                                    break 'breadth_loop;
                                }
                            }
                            breadth += 1;
                        }

                        Self::create_greedy_quad(
                            x, y, z, width, breadth, material, face, vertices, indices,
                        );

                        for bd in 0..breadth {
                            for w in 0..width {
                                visited[a + w][b + bd] = true;
                            }
                        }
                    }
                }
            }
        }
    }

    fn create_greedy_quad(
        x: usize,
        y: usize,
        z: usize,
        width: usize,
        breadth: usize,
        material: Matter,
        face: Face,
        vertices: &mut Vec<Vertex>,
        indices: &mut Vec<u32>,
    ) {
        let half = VOXEL_SIZE / 2.0;
        let vx = x as f32 * VOXEL_SIZE;
        let vy = y as f32 * VOXEL_SIZE;
        let vz = z as f32 * VOXEL_SIZE;

        let w_size = width as f32 * VOXEL_SIZE;
        let b_size = breadth as f32 * VOXEL_SIZE;

        let color_code: u32 = material as u32;

        let corners = match face {
            Face::Top => [
                [vx - half, vy + half, vz - half],
                [vx - half, vy + half, vz + b_size - half],
                [vx + w_size - half, vy + half, vz + b_size - half],
                [vx + w_size - half, vy + half, vz - half],
            ],
            Face::Bottom => [
                [vx - half, vy - half, vz - half],
                [vx - half, vy - half, vz + b_size - half],
                [vx + w_size - half, vy - half, vz + b_size - half],
                [vx + w_size - half, vy - half, vz - half],
            ],
            Face::Front => [
                [vx - half, vy + b_size - half, vz + half],
                [vx - half, vy - half, vz + half],
                [vx + w_size - half, vy - half, vz + half],
                [vx + w_size - half, vy + b_size - half, vz + half],
            ],
            Face::Back => [
                [vx - half, vy + b_size - half, vz - half],
                [vx - half, vy - half, vz - half],
                [vx + w_size - half, vy - half, vz - half],
                [vx + w_size - half, vy + b_size - half, vz - half],
            ],
            Face::Right => [
                [vx + half, vy + w_size - half, vz + b_size - half],
                [vx + half, vy - half, vz + b_size - half],
                [vx + half, vy - half, vz - half],
                [vx + half, vy + w_size - half, vz - half],
            ],
            Face::Left => [
                [vx - half, vy + w_size - half, vz - half],
                [vx - half, vy - half, vz - half],
                [vx - half, vy - half, vz + b_size - half],
                [vx - half, vy + w_size - half, vz + b_size - half],
            ],
        };

        let base = vertices.len() as u32;

        match face {
            Face::Top => {
                for corner in corners.iter() {
                    vertices.push(Vertex {
                        position: *corner,
                        normal: face.normal(),
                        color: color_code,
                    });
                }

                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
            Face::Bottom => {
                for corner in corners.iter() {
                    vertices.push(Vertex {
                        position: *corner,
                        normal: face.normal(),
                        color: color_code,
                    });
                }

                indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
            }
            Face::Front => {
                for corner in corners.iter() {
                    vertices.push(Vertex {
                        position: *corner,
                        normal: face.normal(),
                        color: color_code,
                    });
                }

                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
            Face::Back => {
                for corner in corners.iter() {
                    vertices.push(Vertex {
                        position: *corner,
                        normal: face.normal(),
                        color: color_code,
                    });
                }

                indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
            }
            Face::Right => {
                for corner in corners.iter() {
                    vertices.push(Vertex {
                        position: *corner,
                        normal: face.normal(),
                        color: color_code,
                    });
                }

                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
            Face::Left => {
                for corner in corners.iter() {
                    vertices.push(Vertex {
                        position: *corner,
                        normal: face.normal(),
                        color: color_code,
                    });
                }

                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }
    }

    pub fn create_tree(
        &mut self,
        height_map: &HashMap<(i32, i32), i32>,
        chunk_y: i32,
        tree_position: i32,
    ) {
        // get lowest ground level for tree's trunk base
        let mut lowest_ground = 10000;
        for tx in tree_position..(tree_position + 2) {
            for tz in tree_position..(tree_position + 2) {
                if let Some(&h) = height_map.get(&(tx, tz)) {
                    lowest_ground = lowest_ground.min(h);
                }
            }
        }

        // tree's trunk
        for tx in tree_position..(tree_position + 2) {
            for tz in tree_position..(tree_position + 2) {
                for h in lowest_ground..(lowest_ground + 6) {
                    if h >= chunk_y * WORLD_SIZE as i32 && h < (chunk_y + 1) * WORLD_SIZE as i32 {
                        let local_y = h - chunk_y * WORLD_SIZE as i32;

                        self.world_data[tx as usize][local_y as usize][tz as usize] = Matter::Wood;
                    }
                }
            }
        }

        // tree's leaf
        let trunk_top = lowest_ground + 6;

        // main body
        for tx in (tree_position - 2)..(tree_position + 4) {
            for tz in (tree_position - 2)..(tree_position + 4) {
                for h in trunk_top..(trunk_top + 6) {
                    if h >= chunk_y * WORLD_SIZE as i32 && h < (chunk_y + 1) * WORLD_SIZE as i32 {
                        let local_y = h - chunk_y * WORLD_SIZE as i32;

                        self.world_data[tx as usize][local_y as usize][tz as usize] = Matter::Leaf;
                    }
                }
            }
        }

        // right wing
        for lx in (tree_position + 4)..(tree_position + 5) {
            for lz in (tree_position - 1)..(tree_position + 3) {
                for h in (trunk_top + 1)..(trunk_top + 6 - 1) {
                    if h >= chunk_y * WORLD_SIZE as i32 && h < (chunk_y + 1) * WORLD_SIZE as i32 {
                        let local_y = h - chunk_y * WORLD_SIZE as i32;

                        self.world_data[lx as usize][local_y as usize][lz as usize] = Matter::Leaf;
                    }
                }
            }
        }

        // left wing
        for lx in (tree_position - 3)..(tree_position - 2) {
            for lz in (tree_position - 1)..(tree_position + 3) {
                for h in (trunk_top + 1)..(trunk_top + 6 - 1) {
                    if h >= chunk_y * WORLD_SIZE as i32 && h < (chunk_y + 1) * WORLD_SIZE as i32 {
                        let local_y = h - chunk_y * WORLD_SIZE as i32;

                        self.world_data[lx as usize][local_y as usize][lz as usize] = Matter::Leaf;
                    }
                }
            }
        }

        // back wing
        for lx in (tree_position - 1)..(tree_position + 3) {
            for lz in (tree_position - 3)..(tree_position - 2) {
                for h in (trunk_top + 1)..(trunk_top + 6 - 1) {
                    if h >= chunk_y * WORLD_SIZE as i32 && h < (chunk_y + 1) * WORLD_SIZE as i32 {
                        let local_y = h - chunk_y * WORLD_SIZE as i32;

                        self.world_data[lx as usize][local_y as usize][lz as usize] = Matter::Leaf;
                    }
                }
            }
        }

        // front wing
        for lx in (tree_position - 1)..(tree_position + 3) {
            for lz in (tree_position + 4)..(tree_position + 5) {
                for h in (trunk_top + 1)..(trunk_top + 6 - 1) {
                    if h >= chunk_y * WORLD_SIZE as i32 && h < (chunk_y + 1) * WORLD_SIZE as i32 {
                        let local_y = h - chunk_y * WORLD_SIZE as i32;

                        self.world_data[lx as usize][local_y as usize][lz as usize] = Matter::Leaf;
                    }
                }
            }
        }

        // top wing
        for lx in (tree_position - 1)..(tree_position + 3) {
            for lz in (tree_position - 1)..(tree_position + 3) {
                for h in (trunk_top + 6)..(trunk_top + 6 + 1) {
                    if h >= chunk_y * WORLD_SIZE as i32 && h < (chunk_y + 1) * WORLD_SIZE as i32 {
                        let local_y = h - chunk_y * WORLD_SIZE as i32;

                        self.world_data[lx as usize][local_y as usize][lz as usize] = Matter::Leaf;
                    }
                }
            }
        }
    }
}
