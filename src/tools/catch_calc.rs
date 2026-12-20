use crate::api::{self, Pokemon, Species};
use crate::data::catch::{self, Ball, Input, Status};
use crate::data::gen_roman;
use crate::data::pretty;
use crate::ui::widgets::*;
use iced::widget::image::Handle;
use iced::widget::{checkbox, column, container, row, scrollable, slider, text};
use iced::{Alignment, Element, Length, Task};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Num {
    Rate,
    Level,
    PlayerLevel,
    HpMax,
    HpCur,
    Turn,
    Caught,
    Weight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    Charm,
    WaterBug,
    Night,
    Fishing,
    Underwater,
    Love,
    Repeat,
    Moon,
    Fast,
    Beast,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Query(String),
    Search(String),
    Loaded(Result<(Arc<Pokemon>, Arc<Species>), String>),
    Gen(u8),
    Num(Num, String),
    HpPercent(f32),
    Status(Status),
    Ball(Ball),
    Flag(Flag, bool),
    Sprite(u32, Option<Handle>),
}

pub struct CatchCalc {
    query: String,
    input: Input,
    strs: [String; 8],
    hp_pct: f32,
    species: Option<(u32, String)>,
    error: Option<String>,
    sprites: Sprites,
}

impl CatchCalc {
    pub fn new() -> Self {
        let input = Input::default();
        let mut s = Self {
            query: String::new(),
            strs: Default::default(),
            input,
            hp_pct: 100.0,
            species: None,
            error: None,
            sprites: Sprites::default(),
        };
        s.sync_strs();
        s
    }

    fn sync_strs(&mut self) {
        let i = &self.input;
        self.strs = [
            i.rate.to_string(),
            i.level.to_string(),
            i.player_level.to_string(),
            i.hp_max.to_string(),
            i.hp_cur.to_string(),
            i.turn.to_string(),
            i.caught_count.to_string(),
            format!("{}", i.weight_kg),
        ];
    }

    pub fn update(&mut self, msg: Msg, _sh: &Shared) -> Task<Msg> {
        match msg {
            Msg::Query(q) => self.query = q,
            Msg::Search(n) => {
                self.query = pretty(&n);
                self.error = None;
                return Task::perform(
                    async move {
                        let p = api::fetch_pokemon(n).await?;
                        let s = api::fetch_species(p.species.clone()).await?;
                        Ok((p, s))
                    },
                    Msg::Loaded,
                );
            }
            Msg::Loaded(Ok((p, s))) => {
                let gen = self.input.gen;
                let tys = p.types(gen);
                self.input.rate = s.capture_rate;
                self.input.water_or_bug = tys.iter().any(|t| t == "water" || t == "bug");
                self.input.weight_kg = p.weight as f32 / 10.0;
                self.input.fast_target = p.base_stats(gen)[5] >= 100;
                self.species = Some((p.id, pretty(&p.name)));
                self.sync_strs();
                return self.sprites.request(p.id, Msg::Sprite);
            }
            Msg::Loaded(Err(e)) => self.error = Some(e),
            Msg::Gen(g) => {
                self.input.gen = g;
                if !Ball::available(g).contains(&self.input.ball) {
                    self.input.ball = Ball::Poke;
                }
            }
            Msg::Num(n, s) => {
                let idx = n as usize;
                self.strs[idx] = s.clone();
                if let Ok(v) = s.trim().parse::<f32>() {
                    let u = v.max(0.0) as u32;
                    match n {
                        Num::Rate => self.input.rate = u.min(255),
                        Num::Level => self.input.level = u.clamp(1, 100),
                        Num::PlayerLevel => self.input.player_level = u.clamp(1, 100),
                        Num::HpMax => {
                            self.input.hp_max = u.max(1);
                            self.apply_pct();
                        }
                        Num::HpCur => self.input.hp_cur = u,
                        Num::Turn => self.input.turn = u.max(1),
                        Num::Caught => self.input.caught_count = u,
                        Num::Weight => self.input.weight_kg = v,
                    }
                }
            }
            Msg::HpPercent(p) => {
                self.hp_pct = p;
                self.apply_pct();
                self.strs[Num::HpCur as usize] = self.input.hp_cur.to_string();
            }
            Msg::Status(s) => self.input.status = s,
            Msg::Ball(b) => self.input.ball = b,
            Msg::Flag(f, v) => match f {
                Flag::Charm => self.input.charm = v,
                Flag::WaterBug => self.input.water_or_bug = v,
                Flag::Night => self.input.night_or_cave = v,
                Flag::Fishing => self.input.fishing = v,
                Flag::Underwater => self.input.underwater = v,
                Flag::Love => self.input.same_species_opposite_gender = v,
                Flag::Repeat => self.input.already_caught = v,
                Flag::Moon => self.input.moon_family = v,
                Flag::Fast => self.input.fast_target = v,
                Flag::Beast => self.input.ultra_beast = v,
            },
            Msg::Sprite(id, h) => self.sprites.insert(id, h),
        }
        Task::none()
    }

    fn apply_pct(&mut self) {
        self.input.hp_cur = ((self.input.hp_max as f32 * self.hp_pct / 100.0).round() as u32).max(1);
    }

    pub fn view<'a>(&'a self, sh: &'a Shared) -> Element<'a, Msg> {
        let th = sh.th;
        let i = &self.input;
        let out = catch::calculate(i);
        let gens = row((1..=9u8).map(|g| btn_sel(th, gen_roman(g), g == i.gen, Msg::Gen(g)).into())).spacing(4);

        let num = |label: &'static str, n: Num| {
            field_row(label, th, input(th, "", &self.strs[n as usize], move |s| Msg::Num(n, s)).width(90))
        };
        let flag = |label: &'static str, f: Flag, v: bool| -> Element<'a, Msg> {
            checkbox(v).label(label).on_toggle(move |b| Msg::Flag(f, b)).size(16).text_size(13).into()
        };

        let species_row = row![
            sprite(self.species.as_ref().and_then(|s| self.sprites.get(s.0)), 56.0),
            column![
                row![
                    input(th, "Pokémon (optional, fills catch rate)…", &self.query, Msg::Query)
                        .on_submit(Msg::Search(self.query.clone()))
                        .width(Length::Fill),
                    btn(th, "Look up", Some(Msg::Search(self.query.clone()))),
                ]
                .spacing(8),
                suggestions(th, &sh.names, &self.query, Msg::Search),
            ]
            .spacing(4)
            .width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let mut ball_opts = Vec::new();
        for b in Ball::available(i.gen) {
            ball_opts.push(b.name().to_string());
        }
        let ball_pick = pick(th, ball_opts, Some(i.ball.name().to_string()), |n| {
            Msg::Ball(Ball::available(9).into_iter().find(|b| b.name() == n).unwrap_or(Ball::Poke))
        });
        let status_pick = pick(
            th,
            Status::ALL.iter().map(|s| s.to_string()).collect(),
            Some(i.status.to_string()),
            |n| Msg::Status(Status::ALL.into_iter().find(|s| s.to_string() == n).unwrap_or(Status::None)),
        );

        let mut left = column![
            heading("Target"),
            num("Catch rate", Num::Rate),
            num("Wild level", Num::Level),
            num("Max HP", Num::HpMax),
            num("Current HP", Num::HpCur),
            field_row(
                "HP %",
                th,
                row![slider(1.0..=100.0, self.hp_pct, Msg::HpPercent).width(160), text(format!("{:.0}%", self.hp_pct)).size(13)]
                    .spacing(8)
                    .align_y(Alignment::Center)
            ),
            field_row("Status", th, status_pick),
        ]
        .spacing(8);
        if i.gen >= 5 {
            left = left.push(num("Dex caught", Num::Caught));
        }

        let mut right = column![heading("Ball"), field_row("Ball", th, ball_pick)].spacing(8);
        match i.ball {
            Ball::Level => right = right.push(num("Your level", Num::PlayerLevel)),
            Ball::Timer | Ball::Quick => right = right.push(num("Turn", Num::Turn)),
            Ball::Heavy => right = right.push(num("Weight (kg)", Num::Weight)),
            Ball::Net => right = right.push(flag("Target is Water or Bug type", Flag::WaterBug, i.water_or_bug)),
            Ball::Dusk => right = right.push(flag("Night time or in a cave", Flag::Night, i.night_or_cave)),
            Ball::Lure => right = right.push(flag("Target hooked while fishing", Flag::Fishing, i.fishing)),
            Ball::Dive => right = right.push(flag("Underwater / surfing", Flag::Underwater, i.underwater)),
            Ball::Love => right = right.push(flag("Same species, opposite gender", Flag::Love, i.same_species_opposite_gender)),
            Ball::Repeat => right = right.push(flag("Species already caught", Flag::Repeat, i.already_caught)),
            Ball::Moon => right = right.push(flag("Evolves with a Moon Stone", Flag::Moon, i.moon_family)),
            Ball::Fast => right = right.push(flag("Base Speed ≥ 100", Flag::Fast, i.fast_target)),
            Ball::Beast => right = right.push(flag("Target is an Ultra Beast", Flag::Beast, i.ultra_beast)),
            Ball::Nest => right = right.push(muted(th, "Better on low-level Pokémon.")),
            _ => {}
        }
        if i.gen >= 6 {
            right = right.push(flag("Catching Charm (critical catch)", Flag::Charm, i.charm));
        }

        let pct = |p: f64| format!("{:.2}%", p * 100.0);
        let mut result = column![
            heading("Result"),
            text(format!("Chance per ball: {}", pct(out.chance))).size(24).color(th.accent()),
            muted(
                th,
                format!(
                    "Modified catch value {:.0} · ball ×{:.2}{}",
                    out.modified_rate,
                    out.ball_multiplier,
                    if out.critical_chance > 0.0 { format!(" · critical catch {}", pct(out.critical_chance)) } else { String::new() }
                )
            ),
        ]
        .spacing(6);
        result = result.push(match out.expected_balls() {
            Some(n) => text(format!("Expected balls: {n:.1}")).size(14),
            None => text("Cannot be caught with these settings").size(14),
        });
        let cum = row([1u32, 5, 10, 20].map(|n| {
            container(column![text(format!("{n} ball{}", if n > 1 { "s" } else { "" })).size(12), text(pct(out.within(n))).size(15)].spacing(2))
                .padding(8)
                .style(move |_| th.card())
                .into()
        }))
        .spacing(8);
        result = result.push(cum);
        result = result.push(muted(th, "Formulas follow the mechanics of the selected generation (approximation for edge cases)."));

        let content = column![
            species_row,
            row![muted(th, "Generation"), gens].spacing(8).align_y(Alignment::Center),
            if let Some(e) = &self.error { text(e.clone()).size(13).color(iced::Color::from_rgb8(0xff, 0x80, 0x80)) } else { text("") },
            row![card(th, left), card(th, right)].spacing(10),
            card(th, result),
        ]
        .spacing(10);
        scrollable(container(content).padding(14)).width(Length::Fill).height(Length::Fill).into()
    }
}
