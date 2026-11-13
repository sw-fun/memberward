mod app;
mod cards;
mod creep;
mod game;
mod grid;
mod path;
mod render;
mod rng;
mod tower;
mod waves;

fn main() {
    yew::Renderer::<app::App>::new().render();
}
