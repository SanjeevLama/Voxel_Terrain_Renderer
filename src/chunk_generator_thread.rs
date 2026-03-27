use crate::chunk::Chunk;

pub enum Task {
    GenerateChunks { chunk_ids: Vec<(i32, i32, i32)> },
    Shutdown,
}

pub enum Answer {
    TerrainGeneratedChunk { chunk: ((i32, i32, i32), Chunk) },
}
