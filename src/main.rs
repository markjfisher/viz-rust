mod app;
mod appearance;
mod board;
mod camera;
mod camera_path;
mod path;
mod renderer;
mod simulation;
mod simulations;
mod surface;
mod transition;
mod transparency;

fn main() -> anyhow::Result<()> {
    env_logger::init();
    let event_loop = winit::event_loop::EventLoop::new()?;
    let mut app = app::App::default();
    event_loop.run_app(&mut app)?;
    if let Some(error) = app.error {
        return Err(error);
    }
    Ok(())
}
