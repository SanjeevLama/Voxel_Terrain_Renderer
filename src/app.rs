use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event::{DeviceEvent, DeviceId, ElementState};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{WindowAttributes, WindowId};

use crate::chunk_generator_thread::Task;
use crate::state::State;

#[derive(Default)]
pub struct App {
    state: Option<State>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // create window
        let window = Arc::new(
            event_loop
                .create_window(WindowAttributes::default().with_title("Engine"))
                .unwrap(),
        );

        // create state
        let state = pollster::block_on(State::new(window.clone()));
        self.state = Some(state);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let state = self.state.as_mut().unwrap();
        if id == state.window.id() {
            match event {
                WindowEvent::CloseRequested => {
                    println!("The close button was pressed; stopping");
                    state.main_sender.send(Task::Shutdown).unwrap();
                    event_loop.exit();
                }
                WindowEvent::Resized(new_size) => {
                    state.resize(new_size);
                }
                WindowEvent::RedrawRequested => {
                    state.update();
                    state.render().unwrap();
                    state.window.request_redraw();
                }
                WindowEvent::KeyboardInput { event, .. } => match event.physical_key {
                    PhysicalKey::Code(key) => {
                        let speed = 0.5;

                        // Calculate the forward vector from rotation (Yaw/Pitch)
                        let (yaw_sin, yaw_cos) = state.camera.yaw.sin_cos();
                        let (pitch_sin, pitch_cos) = state.camera.pitch.sin_cos();

                        let forward =
                            glam::Vec3::new(yaw_cos * pitch_cos, pitch_sin, yaw_sin * pitch_cos)
                                .normalize();

                        let right = forward.cross(state.camera.up).normalize();

                        match key {
                            KeyCode::KeyW => {
                                // Move both Eye and Target
                                state.camera.eye += forward * speed;
                                state.camera.target += forward * speed;
                            }
                            KeyCode::KeyS => {
                                // Move both Eye and Target
                                state.camera.eye -= forward * speed;
                                state.camera.target -= forward * speed;
                            }
                            KeyCode::KeyA => {
                                // Move both Eye and Target
                                state.camera.eye -= right * speed;
                                state.camera.target -= right * speed;
                            }
                            KeyCode::KeyD => {
                                // Move both Eye and Target
                                state.camera.eye += right * speed;
                                state.camera.target += right * speed;
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                },
                WindowEvent::MouseInput { button, state, .. } => match button {
                    winit::event::MouseButton::Left => match state {
                        ElementState::Pressed => {
                            self.state.as_mut().unwrap().camera.left_pressed = true;
                        }
                        ElementState::Released => {
                            self.state.as_mut().unwrap().camera.left_pressed = false;
                        }
                    },
                    _ => {}
                },
                _ => (),
            }
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        let state = self.state.as_mut().unwrap();
        match event {
            DeviceEvent::MouseMotion { delta } => {
                if state.camera.left_pressed == true {
                    state.camera.yaw += delta.0 as f32 * 0.002;
                    state.camera.pitch -= delta.1 as f32 * 0.002;
                    state.camera.pitch = state.camera.pitch.clamp(-1.55, 1.55);
                    let forward = glam::Vec3::new(
                        state.camera.yaw.cos() * state.camera.pitch.cos(),
                        state.camera.pitch.sin(),
                        state.camera.yaw.sin() * state.camera.pitch.cos(),
                    )
                    .normalize();
                    state.camera.target = state.camera.eye + forward;
                }
            }
            _ => {}
        }
    }
}
