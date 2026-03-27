use winit::event_loop::{ControlFlow, EventLoop};

mod app;
mod camera;
mod chunk;
mod chunk_generator_thread;
mod face;
mod fog;
mod instance;
mod light;
mod matter;
mod sky;
mod state;
mod sun;
mod text;
mod vertex;

fn main() {
    // create event loop
    let event_loop = EventLoop::new().unwrap();

    // set control flow to poll
    event_loop.set_control_flow(ControlFlow::Poll);

    // create app
    let mut app = app::App::default();

    // run app
    event_loop.run_app(&mut app).unwrap();
}
