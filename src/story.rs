//! Why the Bard is worth defending: shown before the first game, and again
//! from the title screen.

use crate::tower::Family;

/// What is shown over a page's text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    Standing,
    Pests,
    Towers,
    Walking,
}

pub struct Page {
    pub title: &'static str,
    pub scene: Scene,
    pub text: [&'static str; 2],
}

pub const PAGES: [Page; 4] = [
    Page {
        title: "The last song",
        scene: Scene::Standing,
        text: [
            "Before there were colours, there was a song. Its singers had bark for skin, vines for sinew and roots for feet, and they walked from one dimension to the next.",
            "Now only one is left. It has forgotten its name, so we call it the Bard.",
        ],
    },
    Page {
        title: "The gnawing",
        scene: Scene::Pests,
        text: [
            "Pests that plague old wood have followed it here. They come from every side, and they will not stop until the last song is silent.",
            "Each verse holds one colour in the world. When the song ends, the colours go with it.",
        ],
    },
    Page {
        title: "The stones that listen",
        scene: Scene::Towers,
        text: [
            "The Bard cannot fight. But stone remembers music, and it answers.",
            "Lay the stones, and the pests must take the long way round. Raise towers on them, and each will strike hardest when the Bard sings its colour.",
        ],
    },
    Page {
        title: "Twenty waves",
        scene: Scene::Walking,
        text: [
            "This place has more than one side, and it does not hold still. What is a wall today may be a gap tomorrow.",
            "Keep the Bard singing through twenty waves, and the colours will stay.",
        ],
    },
];

/// The towers on the third page.
pub const CHORUS: [Family; 3] = [Family::Blue, Family::Red, Family::Yellow];

/// The last words of a game.
pub fn ending(won: bool) -> &'static str {
    if won {
        "The pests are gone, and every colour stays."
    } else {
        "The song breaks off, and the colours fade."
    }
}

#[test]
fn the_bard_is_nobody_elses_character() {
    let mut words = PAGES.iter().flat_map(|p| p.text).chain([ending(true), ending(false)])
        .flat_map(|t| t.split(|c: char| !c.is_alphabetic())).map(str::to_lowercase);
    assert!(!words.any(|w| ["tree", "trees", "ent", "ents", "groot", "flora"].contains(&w.as_str())));
}
