mod app;
mod audio;
#[cfg(test)]
mod balance;
mod cards;
mod colour;
mod creep;
mod crescendo;
mod game;
mod grid;
mod grimoire;
mod iso;
mod hints;
#[cfg(test)]
mod icons;
mod path;
mod profile;
mod render;
mod rng;
mod sound;
mod story;
mod tutorial;
mod touch;
mod tower;
mod tune;
mod upgrades;
mod voice;
mod waves;

fn main() {
    yew::Renderer::<app::App>::new().render();
}
