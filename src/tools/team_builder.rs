use crate::api::{self, MoveInfo, Pokemon, SmogonInfo};
use crate::data::{gen_roman, natures, pretty, slug, stats, types};
use crate::model::{new_id, Member, Team, Teams, STAT_NAMES};
use crate::ui::widgets::*;
use iced::widget::image::Handle;
use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{Alignment, Color, Element, Length, Task};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum Msg {
    NewTeam,
    DuplicateTeam,
    DeleteTeam,
    SelectTeam(String),
    Rename(String),
    TeamGen(u8),
    Query(String),
    AddSpecies(String),
    Added(Result<Arc<Pokemon>, String>),
    SelectMember(usize),
    RemoveMember(usize),
    Nick(String),
    Level(String),
    Ability(String),
    Nature(String),
    Item(String),
    Move(usize, String),
    Ev(usize, String),
    Iv(usize, String),
    Tera(String),
    Data(Result<Arc<Pokemon>, String>),
    MoveInfo(u8, Option<Arc<MoveInfo>>),
    Smogon(u8, String, Result<Arc<SmogonInfo>, String>),
    ApplySet(usize),
    Enemy(Option<String>),
    Sprite(u32, Option<Handle>),
}

pub struct TeamBuilder {
    team: Option<String>,
    member: usize,
    query: String,
    enemy: Option<String>,
    data: HashMap<String, Arc<Pokemon>>,
    moves: HashMap<String, Arc<MoveInfo>>,
    smogon: HashMap<(u8, String), Arc<SmogonInfo>>,
    error: Option<String>,
    sprites: Sprites,
}

fn parse<T: std::str::FromStr + Default>(s: &str) -> T {
    s.trim().parse().unwrap_or_default()
}

impl TeamBuilder {
    pub fn new(teams: &Teams) -> (Self, Task<Msg>) {
        let mut s = Self {
            team: teams.teams.first().map(|t| t.id.clone()),
            member: 0,
            query: String::new(),
            enemy: None,
            data: HashMap::new(),
            moves: HashMap::new(),
            smogon: HashMap::new(),
            error: None,
            sprites: Sprites::default(),
        };
        let t = s.ensure_loaded(teams);
        (s, t)
    }

    fn current<'a>(&self, teams: &'a Teams) -> Option<&'a Team> {
        let id = self.team.as_ref()?;
        teams.teams.iter().find(|t| &t.id == id)
    }

    /// Fetches any Pokémon / move / Smogon data the visible teams need.
    fn ensure_loaded(&mut self, teams: &Teams) -> Task<Msg> {
        let mut tasks = vec![];
        let mut seen_species = std::collections::HashSet::new();
        let mut seen_moves = std::collections::HashSet::new();
        let mut ids: Vec<&String> = self.team.iter().collect();
        ids.extend(self.enemy.iter());
        for id in ids {
            let Some(team) = teams.teams.iter().find(|t| &t.id == id) else { continue };
            for m in &team.members {
                if m.species.is_empty() {
                    continue;
                }
                if !self.data.contains_key(&m.species) && seen_species.insert(m.species.clone()) {
                    tasks.push(Task::perform(api::fetch_pokemon(m.species.clone()), Msg::Data));
                }
                for mv in m.moves.iter().filter(|x| !x.is_empty()) {
                    let key = format!("{}:{}", team.generation, mv);
                    if !self.moves.contains_key(&key) && seen_moves.insert(key) {
                        let g = team.generation;
                        tasks.push(Task::perform(api::fetch_move(mv.clone(), g), move |r| Msg::MoveInfo(g, r.ok())));
                    }
                }
            }
        }
        if let Some(team) = self.current(teams) {
            if let Some(m) = team.members.get(self.member) {
                let key = (team.generation, m.species.clone());
                if !m.species.is_empty() && !self.smogon.contains_key(&key) {
                    let (g, sp) = key.clone();
                    // Placeholder prevents duplicate requests while loading.
                    self.smogon.insert(key, Arc::new(SmogonInfo::default()));
                    tasks.push(Task::perform(api::fetch_smogon(g, sp.clone()), move |r| Msg::Smogon(g, sp.clone(), r)));
                }
            }
        }
        Task::batch(tasks)
    }

    fn sprite_tasks(&mut self, p: &Pokemon) -> Task<Msg> {
        self.sprites.request(p.id, Msg::Sprite)
    }

    /// Returns the task and whether the teams were modified (needs saving).
    pub fn update(&mut self, msg: Msg, sh: &Shared, teams: &mut Teams) -> (Task<Msg>, bool) {
        let _ = sh;
        let mut changed = true;
        let mut task = Task::none();
        let sel = self.member;
        let team_id = self.team.clone();
        let team = team_id.as_ref().and_then(|id| teams.teams.iter_mut().find(|t| &t.id == id));
        match msg {
            Msg::NewTeam => {
                let t = Team { name: format!("Team {}", teams.teams.len() + 1), ..Default::default() };
                self.team = Some(t.id.clone());
                self.member = 0;
                teams.teams.push(t);
            }
            Msg::DuplicateTeam => {
                if let Some(t) = team {
                    let mut c = t.clone();
                    c.id = new_id();
                    c.name = format!("{} (copy)", c.name);
                    self.team = Some(c.id.clone());
                    teams.teams.push(c);
                }
            }
            Msg::DeleteTeam => {
                if let Some(id) = team_id {
                    teams.teams.retain(|t| t.id != id);
                    self.team = teams.teams.first().map(|t| t.id.clone());
                    self.member = 0;
                }
            }
            Msg::SelectTeam(id) => {
                self.team = Some(id);
                self.member = 0;
                changed = false;
            }
            Msg::Rename(n) => {
                if let Some(t) = team {
                    t.name = n;
                }
            }
            Msg::TeamGen(g) => {
                if let Some(t) = team {
                    t.generation = g;
                    for m in &mut t.members {
                        if g < 3 {
                            m.ability.clear();
                        }
                    }
                }
            }
            Msg::Query(q) => {
                self.query = q;
                changed = false;
            }
            Msg::AddSpecies(n) => {
                changed = false;
                self.error = None;
                task = Task::perform(api::fetch_pokemon(n), Msg::Added);
            }
            Msg::Added(r) => match (r, team) {
                (Ok(p), Some(t)) => {
                    if t.members.len() >= 6 {
                        self.error = Some("A team has at most 6 Pokémon.".into());
                        changed = false;
                    } else {
                        let ab = p.abilities(t.generation).first().map(|a| a.0.clone()).unwrap_or_default();
                        t.members.push(Member { species: p.name.clone(), ability: ab, ..Default::default() });
                        self.member = t.members.len() - 1;
                        self.query.clear();
                        self.data.insert(p.name.clone(), p.clone());
                        task = self.sprite_tasks(&p);
                    }
                }
                (Err(e), _) => {
                    self.error = Some(e);
                    changed = false;
                }
                _ => changed = false,
            },
            Msg::SelectMember(i) => {
                self.member = i;
                changed = false;
            }
            Msg::RemoveMember(i) => {
                if let Some(t) = team {
                    if i < t.members.len() {
                        t.members.remove(i);
                        self.member = self.member.min(t.members.len().saturating_sub(1));
                    }
                }
            }
            Msg::Nick(v) => with_member(team, sel, |m| m.nickname = v),
            Msg::Level(v) => with_member(team, sel, |m| m.level = parse::<u8>(&v).clamp(1, 100)),
            Msg::Ability(v) => with_member(team, sel, |m| m.ability = slug(&v)),
            Msg::Nature(v) => with_member(team, sel, |m| m.nature = v),
            Msg::Item(v) => with_member(team, sel, |m| m.item = v),
            Msg::Tera(v) => with_member(team, sel, |m| m.tera = slug(&v)),
            Msg::Move(slot, v) => {
                let v = if v == "—" { String::new() } else { slug(&v) };
                with_member(team, sel, |m| m.moves[slot] = v);
            }
            Msg::Ev(i, v) => with_member(team, sel, |m| {
                let others: u16 = m.evs.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, e)| *e).sum();
                m.evs[i] = parse::<u16>(&v).min(252).min(510u16.saturating_sub(others));
            }),
            Msg::Iv(i, v) => with_member(team, sel, |m| m.ivs[i] = parse::<u8>(&v).min(31)),
            Msg::Data(r) => {
                changed = false;
                match r {
                    Ok(p) => {
                        self.data.insert(p.name.clone(), p.clone());
                        task = self.sprite_tasks(&p);
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            Msg::MoveInfo(g, m) => {
                changed = false;
                if let Some(m) = m {
                    self.moves.insert(format!("{g}:{}", m.name), m);
                }
            }
            Msg::Smogon(g, sp, r) => {
                changed = false;
                match r {
                    Ok(i) => {
                        self.smogon.insert((g, sp), i);
                    }
                    Err(_) => {
                        self.smogon.insert((g, sp), Arc::new(SmogonInfo::default()));
                    }
                }
            }
            Msg::ApplySet(idx) => {
                let gen = team.as_ref().map(|t| t.generation).unwrap_or(9);
                if let Some(t) = team {
                    if let Some(m) = t.members.get_mut(sel) {
                        if let Some(info) = self.smogon.get(&(gen, m.species.clone())) {
                            if let Some(s) = info.sets.get(idx) {
                                let allowed: Vec<String> = self
                                    .data
                                    .get(&m.species)
                                    .map(|p| p.abilities(gen).into_iter().map(|a| a.0).collect())
                                    .unwrap_or_default();
                                if let Some(a) = s.abilities.first().map(|a| slug(a)) {
                                    if allowed.is_empty() || allowed.contains(&a) {
                                        m.ability = a;
                                    }
                                }
                                if let Some(n) = s.natures.first() {
                                    m.nature = n.clone();
                                }
                                if let Some(i) = s.items.first() {
                                    m.item = i.clone();
                                }
                                for (slot, group) in s.moves.iter().take(4).enumerate() {
                                    m.moves[slot] = group.first().map(|x| slug(x)).unwrap_or_default();
                                }
                                m.evs = s.evs;
                                if let Some(t) = s.tera.first() {
                                    m.tera = slug(t);
                                }
                            }
                        }
                    }
                }
            }
            Msg::Enemy(e) => {
                self.enemy = e.and_then(|n| {
                    let n = n.strip_prefix("name:")?.to_string();
                    teams.teams.iter().find(|t| t.name == n).map(|t| t.id.clone())
                });
                changed = false;
            }
            Msg::Sprite(id, h) => {
                self.sprites.insert(id, h);
                changed = false;
            }
        }
        let load = self.ensure_loaded(teams);
        let mut sprite_tasks = vec![];
        let ids: Vec<u32> = teams
            .teams
            .iter()
            .filter(|t| Some(&t.id) == self.team.as_ref() || Some(&t.id) == self.enemy.as_ref())
            .flat_map(|t| t.members.iter())
            .filter_map(|m| self.data.get(&m.species).map(|p| p.id))
            .collect();
        for id in ids {
            sprite_tasks.push(self.sprites.request(id, Msg::Sprite));
        }
        (Task::batch([task, load, Task::batch(sprite_tasks)]), changed)
    }

    fn final_stats(&self, m: &Member, gen: u8) -> Option<[u32; 6]> {
        let p = self.data.get(&m.species)?;
        let base = p.base_stats(gen);
        let mut out = [0; 6];
        for i in 0..6 {
            out[i] = stats::calc(gen, i, base[i], m.ivs[i] as u32, if gen < 3 { 252 } else { m.evs[i] as u32 }, m.level as u32, &m.nature);
        }
        Some(out)
    }

    pub fn view<'a>(&'a self, sh: &'a Shared, teams: &'a Teams) -> Element<'a, Msg> {
        let th = sh.th;
        let mut top = row![btn(th, "＋ New team", Some(Msg::NewTeam))].spacing(6);
        if self.current(teams).is_some() {
            top = top.push(btn(th, "Duplicate", Some(Msg::DuplicateTeam))).push(btn(th, "Delete", Some(Msg::DeleteTeam)));
        }
        let team_list = row(teams.teams.iter().map(|t| {
            btn_sel(th, t.name.clone(), Some(&t.id) == self.team.as_ref(), Msg::SelectTeam(t.id.clone())).into()
        }))
        .spacing(4)
        .wrap();

        let mut col = column![top, team_list].spacing(10);
        let Some(team) = self.current(teams) else {
            col = col.push(muted(th, "Create a team to get started. Teams are saved automatically."));
            return scrollable(container(col).padding(14)).width(Length::Fill).height(Length::Fill).into();
        };
        let gen = team.generation;

        col = col.push(card(
            th,
            column![
                row![
                    input(th, "Team name", &team.name, Msg::Rename).width(Length::Fill),
                    muted(th, "Generation"),
                    pick(th, (1..=9).map(|g| format!("Gen {}", gen_roman(g))).collect(), Some(format!("Gen {}", gen_roman(gen))), |s| {
                        let g = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"]
                            .iter()
                            .position(|r| s.ends_with(&format!(" {r}")))
                            .map(|p| p as u8 + 1)
                            .unwrap_or(9);
                        Msg::TeamGen(g)
                    }),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                self.slots(th, team),
            ]
            .spacing(10),
        ));

        if team.members.len() < 6 {
            col = col.push(
                column![
                    row![
                        input(th, "Add Pokémon to this team…", &self.query, Msg::Query)
                            .on_submit(Msg::AddSpecies(self.query.clone()))
                            .width(Length::Fill),
                        btn(th, "Add", Some(Msg::AddSpecies(self.query.clone()))),
                    ]
                    .spacing(8),
                    suggestions(th, &sh.names, &self.query, Msg::AddSpecies),
                ]
                .spacing(4),
            );
        }
        if let Some(e) = &self.error {
            col = col.push(text(e.clone()).size(13).color(Color::from_rgb8(0xff, 0x80, 0x80)));
        }

        if let Some(m) = team.members.get(self.member) {
            col = col.push(self.member_editor(th, team, m));
            col = col.push(self.smogon_panel(th, team, m));
        }
        if !team.members.is_empty() {
            col = col.push(self.analysis(th, team));
            col = col.push(self.compare(th, team, teams));
        }
        scrollable(container(col).padding(14)).width(Length::Fill).height(Length::Fill).into()
    }

    fn slots<'a>(&'a self, th: crate::theme::AppTheme, team: &'a Team) -> Element<'a, Msg> {
        let mut r = row![].spacing(8);
        for (i, m) in team.members.iter().enumerate() {
            let id = self.data.get(&m.species).map(|p| p.id).unwrap_or(0);
            let label = if m.nickname.is_empty() { pretty(&m.species) } else { m.nickname.clone() };
            let b = iced::widget::button(
                column![sprite(self.sprites.get(id), 64.0), text(label).size(12), muted(th, format!("Lv {}", m.level))]
                    .align_x(Alignment::Center),
            )
            .padding(6)
            .width(100)
            .style(move |_, s| th.button(s, i == self.member))
            .on_press(Msg::SelectMember(i));
            r = r.push(b);
        }
        for _ in team.members.len()..6 {
            r = r.push(container(muted(th, "empty")).width(100).height(100).center_x(100).center_y(100).style(move |_| th.panel()));
        }
        scrollable(r).direction(iced::widget::scrollable::Direction::Horizontal(Default::default())).into()
    }

    fn member_editor<'a>(&'a self, th: crate::theme::AppTheme, team: &'a Team, m: &'a Member) -> Element<'a, Msg> {
        let gen = team.generation;
        let p = self.data.get(&m.species);
        let i = self.member;
        let mut left = column![
            row![
                text(pretty(&m.species)).size(20),
                p.map(|p| type_row(th, &p.types(gen))).unwrap_or_else(|| Space::new().into()),
                Space::new().width(Length::Fill),
                btn(th, "Remove", Some(Msg::RemoveMember(i))),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            field_row("Nickname", th, input(th, "", &m.nickname, Msg::Nick).width(160)),
            field_row("Level", th, input(th, "", &m.level.to_string(), Msg::Level).width(70)),
        ]
        .spacing(8);
        if gen >= 3 {
            let abil: Vec<String> = p.map(|p| p.abilities(gen).into_iter().map(|a| pretty(&a.0)).collect()).unwrap_or_default();
            left = left.push(field_row("Ability", th, pick(th, abil, Some(pretty(&m.ability)).filter(|s| !s.is_empty()), Msg::Ability)));
            left = left.push(field_row(
                "Nature",
                th,
                row![
                    pick(th, natures::names(), Some(m.nature.clone()), Msg::Nature),
                    muted(th, natures::describe(&m.nature))
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ));
            left = left.push(field_row("Item", th, input(th, "e.g. Leftovers", &m.item, Msg::Item).width(180)));
        }
        if gen == 9 {
            let opts: Vec<String> = types::TYPES.iter().map(|t| pretty(t)).chain(["Stellar".to_string()]).collect();
            left = left.push(field_row("Tera type", th, pick(th, opts, Some(pretty(&m.tera)).filter(|s| !s.is_empty()), Msg::Tera)));
        }

        // Moves
        let mut options: Vec<String> = vec!["—".into()];
        if let Some(p) = p {
            let mut names: Vec<String> = p.moves(gen).into_iter().map(|m| pretty(&m.name)).collect();
            names.sort();
            names.dedup();
            options.extend(names);
        }
        let mut moves = column![heading("Moves")].spacing(6);
        for s in 0..4 {
            let cur = if m.moves[s].is_empty() { "—".to_string() } else { pretty(&m.moves[s]) };
            let info = self.moves.get(&format!("{gen}:{}", m.moves[s]));
            moves = moves.push(
                row![
                    pick(th, options.clone(), Some(cur), move |v| Msg::Move(s, v)),
                    match info {
                        Some(mi) => type_chip(th, &mi.kind),
                        None => Space::new().into(),
                    },
                    muted(th, info.map(|mi| format!("{} · {}", pretty(&mi.class), mi.power.map(|x| x.to_string()).unwrap_or_else(|| "—".into()))).unwrap_or_default()),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        // Stats
        let final_stats = self.final_stats(m, gen);
        let total_ev: u16 = m.evs.iter().sum();
        let mut st = column![row![
            heading("Stats"),
            muted(th, if gen >= 3 { format!("EVs {}/510", total_ev) } else { "max stat exp, DV = IV/2".into() })
        ]
        .spacing(10)
        .align_y(Alignment::Center)]
        .spacing(6);
        for k in 0..6 {
            if gen == 1 && k == 4 {
                continue;
            }
            let value = final_stats.map(|f| f[k].to_string()).unwrap_or_else(|| "…".into());
            let mut r = row![text(STAT_NAMES[k]).size(13).width(34), text(value).size(15).width(44)].spacing(8).align_y(Alignment::Center);
            if gen >= 3 {
                r = r.push(input(th, "EV", &m.evs[k].to_string(), move |v| Msg::Ev(k, v)).width(60));
            }
            r = r.push(input(th, "IV", &m.ivs[k].to_string(), move |v| Msg::Iv(k, v)).width(52));
            if gen >= 3 && natures::multiplier(&m.nature, k) != 1.0 {
                r = r.push(text(if natures::multiplier(&m.nature, k) > 1.0 { "▲" } else { "▼" }).size(13).color(th.accent()));
            }
            st = st.push(r);
        }
        card(th, row![left.width(Length::FillPortion(3)), column![moves, st].spacing(14).width(Length::FillPortion(3))].spacing(20))
    }

    fn smogon_panel<'a>(&'a self, th: crate::theme::AppTheme, team: &'a Team, m: &'a Member) -> Element<'a, Msg> {
        let mut c = column![heading("Smogon recommendations")].spacing(6);
        match self.smogon.get(&(team.generation, m.species.clone())) {
            None => c = c.push(muted(th, "Loading…")),
            Some(info) if info.sets.is_empty() => {
                c = c.push(muted(th, "No Smogon sets found for this Pokémon in this generation (or still loading)."))
            }
            Some(info) => {
                if team.generation >= 3 {
                    let fmt = |v: &Vec<(String, usize)>| {
                        v.iter().take(4).map(|(n, c)| format!("{} ({c})", pretty(n))).collect::<Vec<_>>().join(", ")
                    };
                    c = c.push(text(format!("Best natures: {}", fmt(&info.natures))).size(14));
                    if !info.abilities.is_empty() {
                        c = c.push(text(format!("Best abilities: {}", fmt(&info.abilities))).size(14));
                    }
                }
                for (idx, s) in info.sets.iter().enumerate().take(14) {
                    let moves = s
                        .moves
                        .iter()
                        .map(|g| g.first().cloned().unwrap_or_default())
                        .collect::<Vec<_>>()
                        .join(" / ");
                    let summary = format!(
                        "{} {} — {}{}{}",
                        s.format.trim_start_matches(&format!("gen{}", team.generation)).to_uppercase(),
                        s.name,
                        s.natures.first().cloned().unwrap_or_default(),
                        s.abilities.first().map(|a| format!(", {a}")).unwrap_or_default(),
                        s.items.first().map(|a| format!(", {a}")).unwrap_or_default(),
                    );
                    c = c.push(
                        row![
                            column![text(summary).size(13), muted(th, moves)].width(Length::Fill),
                            btn(th, "Apply", Some(Msg::ApplySet(idx)))
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    );
                }
            }
        }
        card(th, c)
    }

    fn member_types(&self, m: &Member, gen: u8) -> Vec<String> {
        self.data.get(&m.species).map(|p| p.types(gen)).unwrap_or_default()
    }

    fn attack_types(&self, m: &Member, gen: u8) -> (Vec<String>, bool) {
        let mut v: Vec<String> = m
            .moves
            .iter()
            .filter(|x| !x.is_empty())
            .filter_map(|x| self.moves.get(&format!("{gen}:{x}")))
            .filter(|mi| mi.class != "status")
            .map(|mi| mi.kind.clone())
            .collect();
        v.sort();
        v.dedup();
        if v.is_empty() {
            (self.member_types(m, gen), true)
        } else {
            (v, false)
        }
    }

    fn analysis<'a>(&'a self, th: crate::theme::AppTheme, team: &'a Team) -> Element<'a, Msg> {
        let gen = team.generation;
        let mut cells: Vec<Element<Msg>> = vec![];
        for t in types::types_for_gen(gen) {
            let (mut weak, mut resist, mut immune) = (0, 0, 0);
            for m in &team.members {
                let tys = self.member_types(m, gen);
                if tys.is_empty() {
                    continue;
                }
                let f = types::against(t, &tys, gen);
                if f > 1.0 {
                    weak += 1
                } else if f == 0.0 {
                    immune += 1
                } else if f < 1.0 {
                    resist += 1
                }
            }
            let bad = weak > resist + immune;
            cells.push(
                container(
                    column![type_chip(th, t), text(format!("W{weak} R{}", resist + immune)).size(12).color(if bad { Color::from_rgb8(0xff, 0x80, 0x70) } else { th.text() })]
                        .spacing(3)
                        .align_x(Alignment::Center),
                )
                .padding(6)
                .style(move |_| th.panel())
                .into(),
            );
        }
        let grid = row(cells).spacing(6).wrap();
        // Offensive coverage.
        let mut covered = vec![];
        let mut missing = vec![];
        let all_attack: Vec<String> = team.members.iter().flat_map(|m| self.attack_types(m, gen).0).collect();
        for t in types::types_for_gen(gen) {
            let def = vec![t.to_string()];
            if all_attack.iter().any(|a| types::against(a, &def, gen) > 1.0) {
                covered.push(t);
            } else {
                missing.push(t);
            }
        }
        let chips = |l: Vec<&'static str>| row(l.into_iter().map(|t| type_chip(th, t))).spacing(4).wrap();
        card(
            th,
            column![
                heading("Team analysis"),
                muted(th, "Defensive: members weak (W) vs resisting/immune (R) to each attacking type"),
                grid,
                muted(th, "Offensive coverage (super effective with your attacks or STAB)"),
                chips(covered),
                muted(th, "Not covered"),
                chips(missing),
            ]
            .spacing(8),
        )
    }

    fn compare<'a>(&'a self, th: crate::theme::AppTheme, team: &'a Team, teams: &'a Teams) -> Element<'a, Msg> {
        let gen = team.generation;
        let mut opts: Vec<String> = teams.teams.iter().filter(|t| t.id != team.id).map(|t| t.name.clone()).collect();
        opts.insert(0, "None".into());
        let selected = self
            .enemy
            .as_ref()
            .and_then(|id| teams.teams.iter().find(|t| &t.id == id))
            .map(|t| t.name.clone())
            .unwrap_or_else(|| "None".into());
        let mut c = column![
            heading("Compare with enemy team"),
            muted(th, "Create the enemy's team (e.g. a gym leader) as another team, then pick it here."),
            pick(th, opts, Some(selected), |n| Msg::Enemy(teams_for_pick_find(&n))),
        ]
        .spacing(8);
        let enemy = self.enemy.as_ref().and_then(|id| teams.teams.iter().find(|t| &t.id == id));
        if let Some(enemy) = enemy {
            let egen = gen;
            // Header
            let mut header = row![Space::new().width(110)].spacing(6);
            for e in &enemy.members {
                header = header.push(container(text(pretty(&e.species)).size(12)).width(92));
            }
            c = c.push(header);
            let mut wins = 0usize;
            let mut losses = 0usize;
            for m in &team.members {
                let mut r = row![container(text(pretty(&m.species)).size(13)).width(110)].spacing(6).align_y(Alignment::Center);
                let (my_atk, my_est) = self.attack_types(m, gen);
                let my_speed = self.final_stats(m, gen).map(|s| s[5]);
                for e in &enemy.members {
                    let etypes = self.member_types(e, egen);
                    let (e_atk, e_est) = self.attack_types(e, egen);
                    let mine = my_atk.iter().map(|a| types::against(a, &etypes, gen)).fold(0.0f32, f32::max);
                    let theirs = e_atk.iter().map(|a| types::against(a, &self.member_types(m, gen), gen)).fold(0.0f32, f32::max);
                    let espeed = self.final_stats(e, egen).map(|s| s[5]);
                    let faster = match (my_speed, espeed) {
                        (Some(a), Some(b)) if a > b => "faster",
                        (Some(a), Some(b)) if a < b => "slower",
                        (Some(_), Some(_)) => "tie",
                        _ => "?",
                    };
                    let score = (mine - theirs) + if faster == "faster" { 0.25 } else if faster == "slower" { -0.25 } else { 0.0 };
                    let color = if score > 0.2 {
                        wins += 1;
                        Color::from_rgb8(0x4c, 0xc2, 0x6b)
                    } else if score < -0.2 {
                        losses += 1;
                        Color::from_rgb8(0xe5, 0x53, 0x4b)
                    } else {
                        th.text()
                    };
                    let est = if my_est || e_est { "~" } else { "" };
                    r = r.push(
                        container(
                            column![
                                text(format!("{est}▲{} ▼{}", fmt_mult(mine), fmt_mult(theirs))).size(12).color(color),
                                muted(th, faster),
                            ]
                            .spacing(1),
                        )
                        .padding(4)
                        .width(92)
                        .style(move |_| th.panel()),
                    );
                }
                c = c.push(r);
            }
            c = c.push(muted(th, "▲ your best hit on them · ▼ their best hit on you · ~ estimated from STAB because moves are not set"));
            let verdict = if wins > losses {
                format!("Advantage: you ({wins} favourable vs {losses} unfavourable matchups)")
            } else if losses > wins {
                format!("Disadvantage: enemy ({losses} unfavourable vs {wins} favourable matchups)")
            } else {
                format!("Even matchup ({wins} vs {losses})")
            };
            c = c.push(text(verdict).size(15).color(th.accent()));
        }
        card(th, scrollable(c).direction(iced::widget::scrollable::Direction::Horizontal(Default::default())))
    }
}

fn teams_for_pick_find(name: &str) -> Option<String> {
    // Resolved by the app through the team name; encoded as the name itself.
    if name == "None" {
        None
    } else {
        Some(format!("name:{name}"))
    }
}

fn fmt_mult(f: f32) -> String {
    if f == 0.0 {
        "0".into()
    } else if f == 0.25 {
        "¼".into()
    } else if f == 0.5 {
        "½".into()
    } else {
        format!("{}", f)
    }
}

fn with_member(team: Option<&mut Team>, i: usize, f: impl FnOnce(&mut Member)) {
    if let Some(m) = team.and_then(|t| t.members.get_mut(i)) {
        f(m);
    }
}
