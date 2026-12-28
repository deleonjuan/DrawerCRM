mod app;
mod components;
mod models;
mod modules;
mod routes;
#[cfg(feature = "server")]
mod server;
mod utils;

fn main() {
    utils::window::launch(app::App);
}
