use crate::chunk::WORLD_SIZE;
use crate::matter::Matter;

#[derive(Clone, Copy)]
pub enum Face {
    Top,
    Bottom,
    Left,
    Right,
    Front,
    Back,
}

impl Face {
    // return normal value based on the face
    pub fn normal(&self) -> [f32; 3] {
        match self {
            Face::Top => [0.0, 1.0, 0.0],
            Face::Bottom => [0.0, -1.0, 0.0],
            Face::Right => [1.0, 0.0, 0.0],
            Face::Left => [-1.0, 0.0, 0.0],
            Face::Front => [0.0, 0.0, 1.0],
            Face::Back => [0.0, 0.0, -1.0],
        }
    }

    pub fn is_exposed(
        &self,
        x: usize,
        y: usize,
        z: usize,
        world: &[[[Matter; WORLD_SIZE]; WORLD_SIZE]; WORLD_SIZE],
    ) -> bool {
        match self {
            Face::Top => y + 1 == WORLD_SIZE || world[x][y + 1][z] == Matter::Air,
            Face::Bottom => y == 0 || world[x][y - 1][z] == Matter::Air,
            Face::Front => z + 1 == WORLD_SIZE || world[x][y][z + 1] == Matter::Air,
            Face::Back => z == 0 || world[x][y][z - 1] == Matter::Air,
            Face::Right => x + 1 == WORLD_SIZE || world[x + 1][y][z] == Matter::Air,
            Face::Left => x == 0 || world[x - 1][y][z] == Matter::Air,
        }
    }

    pub fn coords_from_axes(&self, layer: usize, a: usize, b: usize) -> (usize, usize, usize) {
        match self {
            Face::Top | Face::Bottom => (a, layer, b),
            Face::Front | Face::Back => (a, b, layer),
            Face::Right | Face::Left => (layer, a, b),
        }
    }
}
