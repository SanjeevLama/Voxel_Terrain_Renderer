use glyphon::*;
use wgpu::{Device, MultisampleState, Queue, TextureFormat, wgt::SurfaceConfiguration};

pub struct TextRendererWrapper {
    pub font_system: FontSystem,
    pub swash_cache: SwashCache,
    pub atlas: TextAtlas,
    pub buffer: Buffer,
    pub text_renderer: TextRenderer,
    pub viewport: Viewport,
}

impl TextRendererWrapper {
    pub fn new(device: &Device, queue: &Queue, format: TextureFormat) -> Self {
        let mut font_system = FontSystem::new();
        let swash_cache = SwashCache::new();
        let cache = Cache::new(device);
        let mut atlas = TextAtlas::new(device, queue, &cache, format);
        let multisample_state = MultisampleState::default();
        let text_renderer = TextRenderer::new(&mut atlas, device, multisample_state, None);
        let buffer = Buffer::new(&mut font_system, Metrics::new(30.0, 42.0));
        let viewport = Viewport::new(device, &cache);

        Self {
            font_system,
            swash_cache,
            atlas,
            buffer,
            text_renderer,
            viewport,
        }
    }

    pub fn prepare(
        &mut self,
        device: &Device,
        queue: &Queue,
        surface_config: &SurfaceConfiguration<Vec<TextureFormat>>,
        fps: &f32,
    ) {
        self.buffer.set_size(
            &mut self.font_system,
            Some(surface_config.width as f32),
            Some(surface_config.height as f32),
        );

        self.viewport.update(
            queue,
            Resolution {
                width: surface_config.width,
                height: surface_config.height,
            },
        );

        // Layout text
        self.buffer.set_text(
            &mut self.font_system,
            &format!("FPS: {:.0}", *fps),
            &Attrs::new(),
            Shaping::Advanced,
            None,
        );
        self.buffer.shape_until_scroll(&mut self.font_system, false);

        // Create text area
        let text_area = TextArea {
            buffer: &self.buffer,
            left: 10.0,
            top: 10.0,
            scale: 1.0,
            bounds: TextBounds {
                left: 0,
                top: 0,
                right: surface_config.width as i32,
                bottom: surface_config.height as i32,
            },
            default_color: Color::rgb(255, 255, 255),
            custom_glyphs: &[],
        };

        // Prepare and render
        self.text_renderer
            .prepare(
                device,
                queue,
                &mut self.font_system,
                &mut self.atlas,
                &self.viewport,
                [text_area],
                &mut self.swash_cache,
            )
            .unwrap();
    }
}
