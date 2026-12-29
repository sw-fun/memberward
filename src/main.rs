mod app;
#[cfg(test)]
mod balance;
mod cards;
mod colour;
mod creep;
mod game;
mod grid;
mod path;
mod profile;
mod render;
mod rng;
mod tower;
mod tune;
mod upgrades;
mod voice;
mod waves;

fn main() {
    yew::Renderer::<app::App>::new().render();
}
