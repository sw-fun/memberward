use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::{prelude::Closure, JsCast};
use web_sys::{HtmlCanvasElement, KeyboardEvent, MouseEvent};
use yew::prelude::*;

use crate::game::{Game, Phase};
use crate::grid::CANVAS_PX;
use crate::render;
use crate::tower::{tower_def, Path, ALL_FAMILIES};

pub enum Msg {
    Frame,
    Key(String),
}

pub struct App {
    link: yew::html::Scope<Self>,
    game: Rc<RefCell<Game>>,
    canvas: NodeRef,
    raf: Rc<RefCell<Option<Closure<dyn FnMut()>>>>,
    prev_time: Rc<Cell<f64>>,
    _keys: Closure<dyn FnMut(KeyboardEvent)>,
}

fn ctx_from(canvas: &HtmlCanvasElement) -> Option<web_sys::CanvasRenderingContext2d> {
    canvas
        .get_context("2d")
        .ok()
        .flatten()
        .map(|o| o.unchecked_into::<web_sys::CanvasRenderingContext2d>())
}

impl Component for App {
    type Message = Msg;
    type Properties = ();

    fn create(ctx: &Context<Self>) -> Self {
        let link = ctx.link().clone();
        let game: Rc<RefCell<Game>> = Rc::new(RefCell::new(Game::new(
            (js_sys::Date::now() as u64) | 1,
        )));
        let raf: Rc<RefCell<Option<Closure<dyn FnMut()>>>> = Rc::new(RefCell::new(None));
        let prev: Rc<Cell<f64>> = Rc::new(Cell::new(0.0));

        let key_link = ctx.link().clone();
        let keys: Closure<dyn FnMut(KeyboardEvent)> = Closure::wrap(Box::new(
            move |e: KeyboardEvent| {
                key_link.send_message(Msg::Key(e.key()));
            },
        ));
        web_sys::window()
            .unwrap()
            .add_event_listener_with_callback("keydown", keys.as_ref().unchecked_ref())
            .unwrap();

        App {
            link: ctx.link().clone(),
            game,
            canvas: NodeRef::default(),
            raf,
            prev_time: prev,
            _keys: keys,
        }
    }

    fn rendered(&mut self, _ctx: &Context<Self>, first: bool) {
        if first {
            let link = self.link.clone();
            let raf = Rc::clone(&self.raf);
            let f: Closure<dyn FnMut()> = Closure::wrap(Box::new(move || {
                link.send_message(Msg::Frame);
            }));
            *raf.borrow_mut() = Some(f);
            self.schedule();
        }
    }

    fn update(&mut self, _ctx: &Context<Self>, msg: Msg) -> bool {
        match msg {
            Msg::Frame => {
                let win = web_sys::window().unwrap();
                let now = win.performance().unwrap().now();
                let dt = ((now - self.prev_time.get()) / 1000.0).min(0.05) as f32;
                self.prev_time.set(now);
                {
                    let mut g = self.game.borrow_mut();
                    g.update(dt);
                    if let Some(canvas) = self.canvas.cast::<HtmlCanvasElement>() {
                        if let Some(ctx) = ctx_from(&canvas) {
                            render::draw(&g, &ctx);
                        }
                    }
                }
                self.schedule();
                true
            }
            Msg::Key(k) => {
                let mut g = self.game.borrow_mut();
                match k.as_str() {
                    "r" | "R" => g.rotate_hand(),
                    "Escape" => g.cancel_modes(),
                    " " => g.next_wave(),
                    _ => {}
                }
                false
            }
        }
    }

    fn view(&self, _ctx: &Context<Self>) -> Html {
        let g = self.game.borrow();
        let game = Rc::clone(&self.game);

        let on_mouse_down = {
            let game = Rc::clone(&game);
            Callback::from(move |e: MouseEvent| {
                let x = e.offset_x() as f32;
                let y = e.offset_y() as f32;
                let mut g = game.borrow_mut();
                // Right-click rotation is handled by oncontextmenu.
                if e.button() == 0 {
                    g.click(x, y);
                }
            })
        };
        let on_mouse_move = {
            let game = Rc::clone(&game);
            Callback::from(move |e: MouseEvent| {
                game.borrow_mut().hover(e.offset_x() as f32, e.offset_y() as f32);
            })
        };
        let on_ctx = {
            let game = Rc::clone(&game);
            Callback::from(move |e: MouseEvent| {
                e.prevent_default();
                game.borrow_mut().rotate_hand();
            })
        };

        let mut tower_buttons = Vec::new();
        for f in ALL_FAMILIES {
            let d = tower_def(f);
            let game = Rc::clone(&game);
            let selected = g.pending_family == Some(f);
            tower_buttons.push(html! {
                <button
                    class={if selected { "btn tower sel" } else { "btn tower" }}
                    style={format!("border-color:{}", d.family.color())}
                    disabled={g.gold < d.cost && !selected}
                    onclick={Callback::from(move |_| {
                        game.borrow_mut().toggle_pending_family(f);
                    })}
                >
                    {format!("{} {} ({}g) {}", f.letter(), f.name(), d.cost, d.desc)}
                </button>
            });
        }

        let mut card_buttons = Vec::new();
        for (i, card) in g.hand_cards.iter().enumerate() {
            let game = Rc::clone(&game);
            let c = *card;
            let targeting = g.card_targeting == Some(c);
            card_buttons.push(html! {
                <button
                    class={if targeting { "btn card sel" } else { "btn card" }}
                    style={format!("border-color:{}", c.color())}
                    key={i}
                    onclick={Callback::from(move |_| {
                        game.borrow_mut().start_card(c);
                    })}
                >
                    <b>{c.name()}</b>
                    <small>{c.desc()}</small>
                    {if c.needs_tower() { html! { <small>{" → tower"}</small> } } else { html! {} }}
                </button>
            });
        }

        let tower_panel = g.selected_tower.and_then(|i| g.towers[i].clone()).map(|t| {
            let d = tower_def(t.family);
            let (dmg, rate, range) = g.tower_stats_ref(&t);
            let cost = t.upgrade_cost();
            let red_ok = (t.path == Path::None || t.path == Path::Red) && t.levels < 3;
            let blue_ok = (t.path == Path::None || t.path == Path::Blue) && t.levels < 3;
            let (path_name, path_color) = match t.path {
                Path::None => ("unlocked", "#888"),
                Path::Red => ("RED (damage)", "#e53935"),
                Path::Blue => ("BLUE (range/rate)", "#1e88e5"),
            };
            html! {
                <div class="panel">
                    <b style={format!("color:{}", d.family.color())}>{format!("{} tower", t.family.name())}</b>
                    <span>{format!("dmg {:.1} | {:.1}/s | range {:.1}", dmg, rate, range)}</span>
                    <span style={format!("color:{}", path_color)}>{format!("path: {} lv{}", path_name, t.levels)}</span>
                    <div class="row">
                        <button class="btn red" disabled={!red_ok || g.gold < cost}
                            onclick={Callback::from({
                                let game = Rc::clone(&game);
                                move |_| {
                                    game.borrow_mut().upgrade_tower(Path::Red);
                                }
                            })}
                        >{format!("▲ Red +60% dmg ({})", cost)}</button>
                        <button class="btn blue" disabled={!blue_ok || g.gold < cost}
                            onclick={Callback::from({
                                let game = Rc::clone(&game);
                                move |_| {
                                    game.borrow_mut().upgrade_tower(Path::Blue);
                                }
                            })}
                        >{format!("▲ Blue +range/rate ({})", cost)}</button>
                        <button class="btn"
                            onclick={Callback::from({
                                let game = Rc::clone(&game);
                                move |_| {
                                    game.borrow_mut().sell_tower();
                                }
                            })}
                        >{"Sell"}</button>
                    </div>
                </div>
            }
        });

        let piece_in_hand = g.hand.as_ref().map(|p| {
            let game = Rc::clone(&game);
            let cost = p.cost();
            html! {
                <button class="btn warn"
                    onclick={Callback::from(move |_| { game.borrow_mut().rotate_hand(); })}
                >{format!("⤾ rotate piece ({} cells, {}g)", p.size(), cost)}</button>
            }
        });

        let over_btn = g.over.map(|won| {
            let game = Rc::clone(&game);
            html! {
                <div class="overlay-row">
                    <span>{if won { "You win!" } else { "You lose." }}</span>
                    <button class="btn warn big"
                        onclick={Callback::from(move |_| {
                            *game.borrow_mut() = Game::new((js_sys::Date::now() as u64) | 1);
                        })}
                    >{"Play again"}</button>
                </div>
            }
        });

        html! {
            <div id="app">
                <div class="hud">
                    <span class="flame">{format!("🔥 {}", g.flame_hp)}</span>
                    <span class="gold">{format!("⛏ {}", g.gold)}</span>
                    <span class="wave">{format!("🌊 {}/{}", g.wave.max(1), crate::waves::WIN_WAVE)}</span>
                    <span>{format!("💀 {}", g.kills)}</span>
                    <span>{if g.phase == Phase::Build { "BUILD" } else { "COMBAT" }}</span>
                    <button class="btn accent" disabled={g.phase != Phase::Build || g.over.is_some()}
                        onclick={Callback::from({
                            let game = Rc::clone(&game);
                            move |_| { game.borrow_mut().next_wave(); }
                        })}
                    >{"▶ Next wave"}</button>
                    <button class="btn" disabled={g.gold < 40 || g.flame_hp >= 40}
                        onclick={Callback::from({
                            let game = Rc::clone(&game);
                            move |_| { game.borrow_mut().repair_flame(); }
                        })}
                    >{"🔥 +5 (40g)"}</button>
                </div>
                <canvas
                    ref={self.canvas.clone()}
                    width={format!("{}", CANVAS_PX as i32)}
                    height={format!("{}", CANVAS_PX as i32)}
                    onmousedown={on_mouse_down}
                    onmousemove={on_mouse_move}
                    oncontextmenu={on_ctx}
                ></canvas>
                <div class="shop">
                    <div class="row">
                        <b>{"Offer:"}</b>
                        <span>{format!("{} cells — {}g", g.offer.size(), g.offer.cost())}</span>
                        <button class="btn accent" disabled={g.gold < g.offer.cost() || g.hand.is_some()}
                            onclick={Callback::from({
                                let game = Rc::clone(&game);
                                move |_| { game.borrow_mut().buy_offer(); }
                            })}
                        >{"Buy piece"}</button>
                        <button class="btn" disabled={g.gold < 6}
                            onclick={Callback::from({
                                let game = Rc::clone(&game);
                                move |_| { game.borrow_mut().reroll_offer(); }
                            })}
                        >{"⟳ reroll (6g)"}</button>
                        {piece_in_hand.unwrap_or_default()}
                        <span class="hint">{"[R] rotate · [Esc] cancel · [Space] wave"}</span>
                    </div>
                    <div class="row wrap">{tower_buttons}</div>
                    {tower_panel.unwrap_or_default()}
                </div>
                <div class="hand">{card_buttons}</div>
                {over_btn.unwrap_or_default()}
            </div>
        }
    }
}

impl App {
    fn schedule(&self) {
        if let Some(cb) = self.raf.borrow().as_ref() {
            let func = cb.as_ref().unchecked_ref::<js_sys::Function>();
            web_sys::window().unwrap().request_animation_frame(func).unwrap();
        }
    }
}
