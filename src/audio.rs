//! Plays the game's sounds through Web Audio.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{AudioBuffer, AudioBufferSourceNode, AudioContext, GainNode, Response};

use crate::sound::{bridge, Mixer, Sound, Sting, Track, COUNT, LOOP_PAD, SPECS, STINGS, TRACKS};

/// Seconds for music to fade in or out.
const FADE: f64 = 0.8;
/// The same when the game is lost: the music dies away as the bells come up.
const DYING: f64 = 4.0;
/// How long before a sting ends the next track comes in under it.
const UNDER: f64 = 1.2;

type Buffers = Rc<RefCell<Vec<Option<AudioBuffer>>>>;

#[derive(Default)]
pub struct Audio {
    out: RefCell<Option<Out>>,
    /// Filled in as the files arrive; a sound without one is skipped.
    buffers: Buffers,
    mixer: RefCell<Mixer>,
    stings: Buffers,
    /// Decoded music is large, so only the last two tracks are kept.
    loops: Buffers,
    asked: RefCell<Vec<bool>>,
    stings_asked: RefCell<Vec<bool>>,
    music: RefCell<Music>,
    music_volume: Cell<f32>,
}

struct Out {
    ctx: AudioContext,
    effects: GainNode,
    music: GainNode,
}

#[derive(Default)]
struct Music {
    want: Option<Track>,
    /// The one before, kept in memory: building and waves take turns.
    before: Option<Track>,
    /// Not before this, on the player's clock.
    start_at: f64,
    /// What leads into the next track, and until when to wait for its file.
    bridge: Option<(Sting, f64)>,
    /// Seconds the next track takes to come up.
    rise: f64,
    playing: Option<(AudioBufferSourceNode, GainNode)>,
    sting: Option<(AudioBufferSourceNode, GainNode)>,
}

impl Audio {
    /// Call from a click or key press, or the browser keeps it silent. The
    /// first call loads the files; later ones only wake a sleeping player.
    pub fn start(&self, effects: f32, music: f32) {
        if let Some(out) = self.out.borrow().as_ref() {
            let _ = out.ctx.resume();
            return;
        }
        let Ok(ctx) = AudioContext::new() else { return };
        let gain = |volume: f32| {
            let g = ctx.create_gain().ok()?;
            g.gain().set_value(volume);
            g.connect_with_audio_node(&ctx.destination()).ok()?;
            Some(g)
        };
        let (Some(effects), Some(music_out)) = (gain(effects), gain(music)) else { return };
        self.music_volume.set(music);
        let _ = ctx.resume();
        self.buffers.borrow_mut().resize(COUNT, None);
        self.stings.borrow_mut().resize(STINGS.len(), None);
        self.loops.borrow_mut().resize(TRACKS.len(), None);
        self.asked.borrow_mut().resize(TRACKS.len(), false);
        for (i, s) in SPECS.iter().enumerate() {
            fetch(&ctx, format!("sound/fx/{}.mp3", s.file), &self.buffers, i);
        }
        // The short ones now, so that they are there when their moment comes.
        let short: Vec<bool> = STINGS.iter().map(|s| s.1 < 20.0).collect();
        for (i, (file, _)) in STINGS.iter().enumerate().filter(|(i, _)| short[*i]) {
            fetch(&ctx, format!("sound/music/{file}.mp3"), &self.stings, i);
        }
        *self.stings_asked.borrow_mut() = short;
        // Frames stop in a hidden tab, and so must the music.
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            let (ctx, page) = (ctx.clone(), doc.clone());
            let hide = Closure::<dyn FnMut()>::new(move || {
                let _ = if page.hidden() { ctx.suspend() } else { ctx.resume() };
            });
            let _ = doc.add_event_listener_with_callback("visibilitychange", hide.as_ref().unchecked_ref());
            hide.forget();
        }
        *self.out.borrow_mut() = Some(Out { ctx, effects, music: music_out });
    }

    /// Whether a click or key has let it play yet.
    pub fn awake(&self) -> bool {
        self.out.borrow().as_ref().is_some_and(|o| o.ctx.state() == web_sys::AudioContextState::Running)
    }

    pub fn set_volume(&self, volume: f32) {
        if let Some(out) = self.out.borrow().as_ref() {
            out.effects.gain().set_value(volume);
        }
    }

    pub fn set_music(&self, volume: f32) {
        self.music_volume.set(volume);
        if let Some(out) = self.out.borrow().as_ref() {
            out.music.gain().set_value(volume);
        }
    }

    pub fn play(&self, sounds: &[Sound]) {
        let out = self.out.borrow();
        let Some(out) = out.as_ref() else { return };
        let buffers = self.buffers.borrow();
        // The music says these two itself.
        let sung = self.music.borrow().want.is_some() && self.music_volume.get() > 0.0;
        for &sound in sounds {
            if sung && matches!(sound, Sound::WaveStart | Sound::WaveClear) {
                continue;
            }
            let Some(buffer) = &buffers[sound.index()] else { continue };
            if self.mixer.borrow_mut().admit(sound, out.ctx.current_time(), buffer.duration()) {
                // Best effort: a sound that can't play is no reason to stop.
                let _ = begin(&out.ctx, &out.effects, buffer, SPECS[sound.index()].volume);
            }
        }
    }

    /// Call every frame with the music the moment asks for, or none.
    pub fn music(&self, want: Option<Track>) {
        let out = self.out.borrow();
        let Some(out) = out.as_ref() else { return };
        let now = out.ctx.current_time();
        let mut m = self.music.borrow_mut();
        if want != m.want {
            let from = std::mem::replace(&mut m.want, want);
            let same = from.zip(want).is_some_and(|(a, b)| TRACKS[a as usize].0 == TRACKS[b as usize].0);
            if same && m.playing.is_some() {
                return; // one piece for both: let it play on
            }
            m.before = from;
            let secs = if want == Some(Track::Lost) { DYING } else { FADE };
            for (source, level) in m.playing.take().into_iter().chain(m.sting.take()) {
                fade(&level, now, 0.0, secs);
                let _ = source.stop_with_when(now + secs + 0.1);
            }
            m.rise = secs;
            m.start_at = if secs > FADE { now } else { now + 0.3 };
            m.bridge = want.and_then(|to| bridge(from, to)).map(|s| (s, now + 4.0));
        }
        if let Some((sting, until)) = m.bridge {
            let s = sting as usize;
            let loaded = self.stings.borrow()[s].clone();
            if let Some(buffer) = loaded {
                m.bridge = None;
                if let Ok(voice) = voice(&out.ctx, &out.music, &buffer, 1.0) {
                    if voice.0.start().is_ok() {
                        m.start_at = now + (buffer.duration() - UNDER).max(0.3);
                        m.sting = Some(voice);
                    }
                }
            } else if now > until {
                m.bridge = None; // do without
            } else if !std::mem::replace(&mut self.stings_asked.borrow_mut()[s], true) {
                fetch(&out.ctx, format!("sound/music/{}.mp3", STINGS[s].0), &self.stings, s);
            }
        }
        let Some(to) = m.want.filter(|_| m.playing.is_none()) else { return };
        let i = to as usize;
        let Some(buffer) = self.loops.borrow()[i].clone() else {
            if !std::mem::replace(&mut self.asked.borrow_mut()[i], true) {
                fetch(&out.ctx, format!("sound/music/{}.mp3", TRACKS[i].0), &self.loops, i);
            }
            return;
        };
        if m.bridge.is_some() || now < m.start_at {
            return;
        }
        let Ok((source, level)) = voice(&out.ctx, &out.music, &buffer, 0.0) else { return };
        // Inside the padding, whatever the decoder did to the ends.
        let from = LOOP_PAD / 2.0;
        source.set_loop(true);
        source.set_loop_start(from);
        source.set_loop_end(from + TRACKS[i].1);
        if source.start_with_when_and_grain_offset(0.0, from).is_err() {
            return;
        }
        fade(&level, now, 1.0, m.rise);
        m.playing = Some((source, level));
        // Make room: keep this one and the one before.
        let keep = [Some(TRACKS[i].0), m.before.map(|t| TRACKS[t as usize].0)];
        for (k, slot) in self.loops.borrow_mut().iter_mut().enumerate() {
            if !keep.contains(&Some(TRACKS[k].0)) && slot.take().is_some() {
                self.asked.borrow_mut()[k] = false;
            }
        }
    }
}

fn fetch(ctx: &AudioContext, url: String, into: &Buffers, i: usize) {
    let (ctx, into) = (ctx.clone(), Rc::clone(into));
    spawn_local(async move {
        let loaded = load(&ctx, &url).await;
        into.borrow_mut()[i] = loaded;
    });
}

fn voice(ctx: &AudioContext, out: &GainNode, buffer: &AudioBuffer, volume: f32) -> Result<(AudioBufferSourceNode, GainNode), wasm_bindgen::JsValue> {
    let source = ctx.create_buffer_source()?;
    source.set_buffer(Some(buffer));
    let level = ctx.create_gain()?;
    level.gain().set_value(volume);
    source.connect_with_audio_node(&level)?;
    level.connect_with_audio_node(out)?;
    Ok((source, level))
}

fn fade(level: &GainNode, now: f64, to: f32, secs: f64) {
    let gain = level.gain();
    let _ = gain.cancel_scheduled_values(now);
    let _ = gain.set_value_at_time(gain.value(), now);
    let _ = gain.linear_ramp_to_value_at_time(to, now + secs);
}

fn begin(ctx: &AudioContext, out: &GainNode, buffer: &AudioBuffer, volume: f32) -> Result<(), wasm_bindgen::JsValue> {
    // A little different each time, so repeats don't grate.
    let vary = |by: f32| 1.0 + by * (2.0 * js_sys::Math::random() as f32 - 1.0);
    let (source, _) = voice(ctx, out, buffer, volume * vary(0.12))?;
    source.playback_rate().set_value(vary(0.06));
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
