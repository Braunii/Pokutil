use crate::api::{self, EvoNode, LearnMove, MoveInfo, Pokemon, Species};
use crate::data::{gen_roman, pretty, slug, types};
use crate::ui::widgets::*;
use iced::widget::image::Handle;
use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{Alignment, Element, Length, Task};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum Msg {
    Query(String),
    Search(String),
    Gen(u8),
    Loaded(Result<(Arc<Pokemon>, Arc<Species>), String>),
    Evo(Result<Arc<EvoNode>, String>),
    Moves(Vec<Arc<MoveInfo>>),
    Sprite(u32, Option<Handle>),
    Method(String),
    Ability(Result<(String, String), String>),
}

pub struct Pokedex {
    query: String,
    gen: u8,
    pokemon: Option<Arc<Pokemon>>,
    species: Option<Arc<Species>>,
    evo: Option<Arc<EvoNode>>,
    moves_info: HashMap<String, Arc<MoveInfo>>,
    ability_text: HashMap<String, String>,
    method: String,
    loading: bool,
    error: Option<String>,
    sprites: Sprites,
}

impl Pokedex {
    pub fn new() -> Self {
        Self {
            query: String::new(),
            gen: 9,
            pokemon: None,
            species: None,
            evo: None,
            moves_info: HashMap::new(),
            ability_text: HashMap::new(),
            method: "level-up".into(),
            loading: false,
            error: None,
            sprites: Sprites::default(),
        }
    }

    fn search(&mut self, name: String) -> Task<Msg> {
        if name.trim().is_empty() {
            return Task::none();
        }
        self.loading = true;
        self.error = None;
        Task::perform(
            async move {
                let p = api::fetch_pokemon(name).await?;
                let s = api::fetch_species(p.species.clone()).await?;
                Ok((p, s))
            },
            Msg::Loaded,
        )
    }

    fn load_abilities(&self) -> Task<Msg> {
        let Some(p) = &self.pokemon else { return Task::none() };
        Task::batch(
            p.abilities(self.gen)
                .into_iter()
                .filter(|(a, _)| !self.ability_text.contains_key(a))
                .map(|(a, _)| Task::perform(api::fetch_ability(a), Msg::Ability)),
        )
    }

    fn load_moves(&self) -> Task<Msg> {
        let Some(p) = &self.pokemon else { return Task::none() };
        let names: Vec<String> = p.moves(self.gen).into_iter().map(|m| m.name).collect();
        let gen = self.gen;
        Task::perform(api::fetch_moves(names, gen), Msg::Moves)
    }

    pub fn update(&mut self, msg: Msg, sh: &Shared) -> Task<Msg> {
        match msg {
            Msg::Query(q) => {
                self.query = q;
                Task::none()
            }
            Msg::Search(n) => {
                self.query = pretty(&n);
                self.search(n)
            }
            Msg::Gen(g) => {
                self.gen = g;
                self.moves_info.clear();
                Task::batch([self.load_moves(), self.load_abilities()])
            }
            Msg::Ability(r) => {
                if let Ok((n, t)) = r {
                    self.ability_text.insert(n, t);
                }
                Task::none()
            }
            Msg::Method(m) => {
                self.method = m;
                Task::none()
            }
            Msg::Loaded(r) => {
                self.loading = false;
                match r {
                    Ok((p, s)) => {
                        self.query = pretty(&p.name);
                        self.moves_info.clear();
                        self.evo = None;
                        self.pokemon = Some(p.clone());
                        self.species = Some(s.clone());
                        let evo_url = s.chain_url.clone();
                        Task::batch([
                            Task::perform(api::fetch_evolution(evo_url), Msg::Evo),
                            self.load_moves(),
                            self.load_abilities(),
                            self.sprites.request(p.id, Msg::Sprite),
                        ])
                    }
                    Err(e) => {
                        self.error = Some(e);
                        Task::none()
                    }
                }
            }
            Msg::Evo(r) => {
                if let Ok(e) = r {
                    let mut ids = vec![];
                    collect_species(&e, &mut ids);
                    self.evo = Some(e);
                    let tasks: Vec<_> = ids
                        .iter()
                        .map(|n| self.sprites.request(species_id(&sh.names, n), Msg::Sprite))
                        .collect();
                    return Task::batch(tasks);
                }
                Task::none()
            }
            Msg::Moves(list) => {
                for m in list {
                    self.moves_info.insert(m.name.clone(), m);
                }
                Task::none()
            }
            Msg::Sprite(id, h) => {
                self.sprites.insert(id, h);
                Task::none()
            }
        }
    }

    pub fn view<'a>(&'a self, sh: &'a Shared) -> Element<'a, Msg> {
        let th = sh.th;
        let gens = row((1..=9u8).map(|g| btn_sel(th, gen_roman(g), g == self.gen, Msg::Gen(g)).into())).spacing(4);
        let search = row![
            input(th, "Search Pokémon…", &self.query, Msg::Query).on_submit(Msg::Search(self.query.clone())).width(Length::Fill),
            btn(th, "Search", Some(Msg::Search(self.query.clone()))),
        ]
        .spacing(8);

        let mut body = column![
            search,
            suggestions(th, &sh.names, &self.query, Msg::Search),
            row![muted(th, "Generation"), gens].spacing(8).align_y(Alignment::Center),
        ]
        .spacing(10);

        if self.loading {
            body = body.push(muted(th, "Loading…"));
        }
        if let Some(e) = &self.error {
            body = body.push(text(format!("Error: {e}")).color(iced::Color::from_rgb8(0xff, 0x80, 0x80)));
        }
        if let (Some(p), Some(s)) = (&self.pokemon, &self.species) {
            body = body.push(self.overview(th, p, s));
            body = body.push(self.stats_card(th, p));
            body = body.push(self.weakness_card(th, p));
            body = body.push(self.evo_card(th, sh));
            body = body.push(self.moves_card(th, p));
        } else if !self.loading {
            body = body.push(muted(th, "Search for a Pokémon to see its stats, abilities, evolutions, weaknesses and moves."));
        }
        scrollable(container(body).padding(14)).width(Length::Fill).height(Length::Fill).into()
    }

    fn overview<'a>(&'a self, th: crate::theme::AppTheme, p: &'a Pokemon, s: &'a Species) -> Element<'a, Msg> {
        let tys = p.types(self.gen);
        let abilities = p.abilities(self.gen);
        let mut info = column![
            row![text(pretty(&p.name)).size(26), muted(th, format!("#{:04}", p.id))].spacing(10).align_y(Alignment::End),
            type_row(th, &tys),
            muted(th, format!("Height {:.1} m · Weight {:.1} kg · Catch rate {}", p.height as f32 / 10.0, p.weight as f32 / 10.0, s.capture_rate)),
        ]
        .spacing(6);
        if self.gen < 3 {
            info = info.push(muted(th, "Abilities do not exist in this generation."));
        } else {
            let chips = row(abilities.iter().map(|(a, hidden)| {
                let desc = self.ability_text.get(a).cloned().unwrap_or_else(|| "Loading description…".into());
                let label = format!("{}{}", pretty(a), if *hidden { " (hidden)" } else { "" });
                let chip = container(text(label).size(13)).padding([3, 9]).style(move |_| th.card());
                let tip = container(text(desc).size(13).width(300)).padding(10).style(move |_| th.tooltip());
                iced::widget::tooltip(chip, tip, iced::widget::tooltip::Position::Bottom).gap(6).into()
            }))
            .spacing(6)
            .wrap();
            info = info.push(row![text("Abilities").size(14), chips].spacing(8).align_y(Alignment::Center));
        }
        if s.generation > self.gen {
            info = info.push(
                text(format!("Not available in generation {} (introduced in {}).", gen_roman(self.gen), gen_roman(s.generation)))
                    .size(13)
                    .color(iced::Color::from_rgb8(0xf0, 0xb4, 0x29)),
            );
        }
        let forms: Vec<String> = s.varieties.iter().filter(|v| **v != p.name).cloned().collect();
        if !forms.is_empty() {
            let r = row(forms.into_iter().take(10).map(|f| btn(th, pretty(&f), Some(Msg::Search(f))).into())).spacing(4).wrap();
            info = info.push(muted(th, "Other forms")).push(r);
        }
        card(th, row![sprite(self.sprites.get(p.id), 120.0), info].spacing(16).align_y(Alignment::Center))
    }

    fn stats_card<'a>(&'a self, th: crate::theme::AppTheme, p: &'a Pokemon) -> Element<'a, Msg> {
        let stats = p.base_stats(self.gen);
        let labels = if self.gen == 1 {
            ["HP", "Atk", "Def", "Spc", "Spc", "Spe"]
        } else {
            ["HP", "Atk", "Def", "SpA", "SpD", "Spe"]
        };
        let mut c = column![heading("Base stats")].spacing(6);
        for (i, v) in stats.iter().enumerate() {
            if self.gen == 1 && i == 4 {
                continue;
            }
            c = c.push(stat_bar(th, labels[i], *v, 255));
        }
        let total: u32 = if self.gen == 1 { stats.iter().sum::<u32>() - stats[4] } else { stats.iter().sum() };
        c = c.push(muted(th, format!("Total {total}")));
        card(th, c)
    }

    fn weakness_card<'a>(&'a self, th: crate::theme::AppTheme, p: &'a Pokemon) -> Element<'a, Msg> {
        let tys = p.types(self.gen);
        let mult = types::defensive_multipliers(&tys, self.gen);
        let mut c = column![heading("Type matchups (defending)")].spacing(6);
        for (label, f) in [("×4", 4.0), ("×2", 2.0), ("×½", 0.5), ("×¼", 0.25), ("×0", 0.0)] {
            let list: Vec<&str> = mult.iter().filter(|(_, m)| (*m - f).abs() < 0.01).map(|(t, _)| *t).collect();
            if list.is_empty() {
                continue;
            }
            c = c.push(
                row![
                    text(label).size(14).width(36),
                    row(list.into_iter().map(|t| type_chip(th, t))).spacing(4).wrap()
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        card(th, c)
    }

    fn evo_card<'a>(&'a self, th: crate::theme::AppTheme, sh: &'a Shared) -> Element<'a, Msg> {
        let mut c = column![heading("Evolutions")].spacing(8);
        match &self.evo {
            Some(e) if e.children.is_empty() => c = c.push(muted(th, "This Pokémon does not evolve.")),
            Some(e) => c = c.push(self.evo_node(th, sh, e)),
            None => c = c.push(muted(th, "Loading…")),
        }
        card(th, c)
    }

    fn evo_node<'a>(&'a self, th: crate::theme::AppTheme, sh: &'a Shared, n: &'a EvoNode) -> Element<'a, Msg> {
        let id = species_id(&sh.names, &n.species);
        let me = iced::widget::button(
            column![sprite(self.sprites.get(id), 72.0), text(pretty(&n.species)).size(13)].align_x(Alignment::Center),
        )
        .padding(6)
        .style(move |_, s| th.button(s, false))
        .on_press(Msg::Search(n.species.clone()));
        if n.children.is_empty() {
            return me.into();
        }
        let kids = column(n.children.iter().map(|k| {
            row![
                column(k.methods.iter().map(|m| text(format!("→ {m}")).size(12).color(th.accent()).into()))
                    .width(190),
                self.evo_node(th, sh, k)
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        }))
        .spacing(8);
        row![me, kids].spacing(10).align_y(Alignment::Center).into()
    }

    fn moves_card<'a>(&'a self, th: crate::theme::AppTheme, p: &'a Pokemon) -> Element<'a, Msg> {
        let all: Vec<LearnMove> = p.moves(self.gen);
        let methods = ["level-up", "machine", "egg", "tutor"];
        let tabs = row(methods.iter().map(|m| {
            let n = all.iter().filter(|x| x.method == *m).count();
            btn_sel(th, format!("{} ({n})", api::method_label(m)), self.method == *m, Msg::Method(m.to_string())).into()
        }))
        .spacing(4);
        let mut c = column![heading(format!("Moves — Generation {}", gen_roman(self.gen))), tabs].spacing(8);
        let header = row![
            text("Move").size(12).width(Length::FillPortion(3)),
            text(if self.method == "level-up" { "Lv" } else { "" }).size(12).width(36),
            text("Type").size(12).width(80),
            text("Class").size(12).width(72),
            text("Pow").size(12).width(40),
            text("Acc").size(12).width(40),
            text("PP").size(12).width(32),
        ]
        .spacing(8);
        c = c.push(header);
        let rows: Vec<_> = all.iter().filter(|m| m.method == self.method).collect();
        if rows.is_empty() {
            c = c.push(muted(th, "No moves learned this way in this generation."));
        }
        for m in rows {
            let info = self.moves_info.get(&m.name);
            let dash = |v: Option<u32>| v.map(|x| x.to_string()).unwrap_or_else(|| "—".into());
            c = c.push(
                row![
                    text(pretty(&m.name)).size(13).width(Length::FillPortion(3)),
                    text(if m.method == "level-up" { m.level.to_string() } else { String::new() }).size(13).width(36),
                    match info {
                        Some(i) => container(type_chip(th, &i.kind)).width(80).into(),
                        None => Element::from(Space::new().width(80)),
                    },
                    text(info.map(|i| pretty(&i.class)).unwrap_or_default()).size(13).width(72),
                    text(dash(info.and_then(|i| i.power))).size(13).width(40),
                    text(dash(info.and_then(|i| i.accuracy))).size(13).width(40),
                    text(dash(info.and_then(|i| i.pp))).size(13).width(32),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        card(th, c)
    }
}

fn collect_species(n: &EvoNode, out: &mut Vec<String>) {
    out.push(slug(&n.species));
    for c in &n.children {
        collect_species(c, out);
    }
}
