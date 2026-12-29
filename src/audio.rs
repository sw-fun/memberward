//! Plays the game's sounds through Web Audio.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{AudioBuffer, AudioContext, GainNode, Response};

use crate::sound::{Mixer, Sound, COUNT, SPECS};

#[derive(Default)]
pub struct Audio {
    out: RefCell<Option<(AudioContext, GainNode)>>,
    /// Filled in as the files arrive; a sound without one is skipped.
    buffers: Rc<RefCell<Vec<Option<AudioBuffer>>>>,
    mixer: RefCell<Mixer>,
}

impl Audio {
    /// Call from a click or key press, or the browser keeps it silent. The
    /// first call loads the files; later ones only wake a sleeping player.
    pub fn start(&self, volume: f32) {
        if let Some((ctx, _)) = self.out.borrow().as_ref() {
            let _ = ctx.resume();
            return;
        }
        let Ok(ctx) = AudioContext::new() else { return };
        let Ok(gain) = ctx.create_gain() else { return };
        gain.gain().set_value(volume);
        if gain.connect_with_audio_node(&ctx.destination()).is_err() {
            return;
        }
        let _ = ctx.resume();
        self.buffers.borrow_mut().resize(COUNT, None);
        for (i, s) in SPECS.iter().enumerate() {
            let (ctx, buffers) = (ctx.clone(), Rc::clone(&self.buffers));
            spawn_local(async move {
                let loaded = load(&ctx, &format!("sound/fx/{}.mp3", s.file)).await;
                buffers.borrow_mut()[i] = loaded;
            });
        }
        *self.out.borrow_mut() = Some((ctx, gain));
    }

    pub fn set_volume(&self, volume: f32) {
        if let Some((_, gain)) = self.out.borrow().as_ref() {
            gain.gain().set_value(volume);
        }
    }

    pub fn play(&self, sounds: &[Sound]) {
        let out = self.out.borrow();
        let Some((ctx, gain)) = out.as_ref() else { return };
        let buffers = self.buffers.borrow();
        for &sound in sounds {
            let Some(buffer) = &buffers[sound.index()] else { continue };
            if self.mixer.borrow_mut().admit(sound, ctx.current_time(), buffer.duration()) {
                // Best effort: a sound that can't play is no reason to stop.
                let _ = begin(ctx, gain, buffer, SPECS[sound.index()].volume);
            }
        }
    }
}

fn begin(ctx: &AudioContext, out: &GainNode, buffer: &AudioBuffer, volume: f32) -> Result<(), wasm_bindgen::JsValue> {
    // A little different each time, so repeats don't grate.
    let vary = |by: f32| 1.0 + by * (2.0 * js_sys::Math::random() as f32 - 1.0);
    let source = ctx.create_buffer_source()?;
    source.set_buffer(Some(buffer));
    source.playback_rate().set_value(vary(0.06));
    let level = ctx.create_gain()?;
    level.gain().set_value(volume * vary(0.12));
    source.connect_with_audio_node(&level)?;
    level.connect_with_audio_node(out)?;
    source.start()
}

async fn load(ctx: &AudioContext, url: &str) -> Option<AudioBuffer> {
    let response = JsFuture::from(web_sys::window()?.fetch_with_str(url)).await.ok()?;
    let response: Response = response.dyn_into().ok()?;
    if !response.ok() {
        return None;
    }
    let bytes = JsFuture::from(response.array_buffer().ok()?).await.ok()?;
    let decoded = ctx.decode_audio_data(&bytes.dyn_into().ok()?).ok()?;
    JsFuture::from(decoded).await.ok()?.dyn_into().ok()
}
