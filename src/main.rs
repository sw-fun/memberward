mod app;
mod audio;
#[cfg(test)]
mod balance;
mod bot;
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
    // `?globe` in the address asks for the trial world with no edge. It is settled before any game is made.
    let asked = web_sys::window().and_then(|w| w.document()).and_then(|d| d.url().ok()).unwrap_or_default();
    grid::set_globe(asked.split_once('?').is_some_and(|q| q.1.split('&').any(|q| q == "globe")));
    yew::Renderer::<app::App>::new().render();
}
