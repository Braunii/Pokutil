use crate::api;
use crate::data::{pretty, slug, types};
use crate::model::*;
use crate::storage;
use crate::theme::AppTheme;
use crate::ui::widgets::*;
use iced::widget::image::Handle;
use iced::widget::text_editor;
use iced::widget::{button, checkbox, column, container, row, scrollable, text, Space};
use iced::{Alignment, Color, Element, Length, Task};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

const PAGE: usize = 25;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    DraftThumb,
    BlockThumb(String),
    FieldImage(String),
    CustomSprite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Info,
    Dex,
}

#[derive(Debug, Clone)]
pub enum Msg {
    // game list
    OpenGame(String),
    Back,
    NewGame,
    EditGame(String),
    DraftTitle(String),
    DraftDesc(String),
    DraftSave,
    DraftCancel,
    DeleteGame(String),
    // images
    SelectTarget(Target),
    Browse(Target),
    PasteInto(Target),
    Paste,
    Dropped(PathBuf),
    Picked(Target, Option<String>),
    ClearImage(Target),
    // info
    Tab(Tab),
    AddSection,
    SelectSection(usize),
    RenameSection(String),
    DeleteSection,
    AddBlock,
    BlockTitle(String, String),
    DeleteBlock(String),
    MoveBlock(String, i32),
    ToggleBlock(String),
    ToggleField(String),
    Filter(String),
    NewKind(FieldKind),
    AddField(String),
    FieldName(String, String),
    FieldKind(String, FieldKind),
    FieldValue(String, String),
    FieldCheck(String, bool),
    FieldOptions(String, String),
    DeleteField(String),
    MoveField(String, i32),
    Editor(String, text_editor::Action),
    ToggleType(String, String),
    OpenUrl(String),
    // dex
    DexQuery(String),
    DexAdd(String),
    DexCycle(String),
    DexNote(String, String),
    DexRemove(String),
    DexFilter(Option<DexStatus>),
    DexSearch(String),
    DexPage(i32),
    DexLists(Result<Arc<Vec<String>>, String>),
    DexPick(String),
    DexImport,
    DexImported(Result<Vec<(u32, String)>, String>),
    CustomName(String),
    CustomNumber(String),
    CustomType(String),
    CustomAdd,
    Sprite(u32, Option<Handle>),
}

#[derive(Default)]
struct Draft {
    id: Option<String>,
    title: String,
    description: String,
    thumbnail: Option<String>,
}

#[derive(Default)]
struct Custom {
    name: String,
    number: String,
    types: Vec<String>,
    sprite: Option<String>,
}

pub struct GamesTool {
    game: Option<String>,
    tab: Tab,
    draft: Option<Draft>,
    target: Option<Target>,
    section: usize,
    editors: HashMap<String, text_editor::Content>,
    new_kind: FieldKind,
    confirm_delete: Option<String>,
    filter: String,
    // dex tracker
    dex_query: String,
    dex_search: String,
    dex_filter: Option<DexStatus>,
    dex_page: usize,
    dex_lists: Vec<String>,
    dex_pick: Option<String>,
    dex_status: String,
    custom: Custom,
    sprites: Sprites,
    message: Option<String>,
}

fn dir_move<T>(v: &mut Vec<T>, i: usize, dir: i32) {
    let j = i as i32 + dir;
    if j >= 0 && (j as usize) < v.len() {
        v.swap(i, j as usize);
    }
}

fn find_block<'a>(g: &'a mut Game, id: &str) -> Option<&'a mut Block> {
    g.sections.iter_mut().flat_map(|s| s.blocks.iter_mut()).find(|b| b.id == id)
}

fn find_in<'a>(fields: &'a mut [Field], id: &str) -> Option<&'a mut Field> {
    for f in fields.iter_mut() {
        if f.id == id {
            return Some(f);
        }
        if let Some(x) = find_in(&mut f.children, id) {
            return Some(x);
        }
    }
    None
}

fn find_field<'a>(g: &'a mut Game, id: &str) -> Option<&'a mut Field> {
    for b in g.sections.iter_mut().flat_map(|s| s.blocks.iter_mut()) {
        if let Some(f) = find_in(&mut b.fields, id) {
            return Some(f);
        }
    }
    None
}

/// Runs `f(siblings, index)` for the field with this id, wherever it is nested.
fn with_siblings(fields: &mut Vec<Field>, id: &str, f: &mut dyn FnMut(&mut Vec<Field>, usize)) -> bool {
    if let Some(i) = fields.iter().position(|x| x.id == id) {
        f(fields, i);
        return true;
    }
    fields.iter_mut().any(|x| with_siblings(&mut x.children, id, f))
}

/// All fields including nested ones.
fn flatten<'a>(fields: &'a [Field], out: &mut Vec<&'a Field>) {
    for f in fields {
        out.push(f);
        flatten(&f.children, out);
    }
}

fn name_matches(f: &Field, q: &str) -> bool {
    f.name.to_lowercase().contains(q)
}

/// True if the field, or anything nested in it, matches the (lowercase) query.
fn field_matches(f: &Field, q: &str) -> bool {
    name_matches(f, q)
        || (f.kind != FieldKind::Section && f.value.to_lowercase().contains(q))
        || f.options.to_lowercase().contains(q)
        || f.children.iter().any(|c| field_matches(c, q))
}

fn block_matches(b: &Block, q: &str) -> bool {
    b.title.to_lowercase().contains(q) || b.fields.iter().any(|f| field_matches(f, q))
}

impl GamesTool {
    pub fn new() -> Self {
        Self {
            game: None,
            tab: Tab::Info,
            draft: None,
            target: None,
            section: 0,
            editors: HashMap::new(),
            new_kind: FieldKind::Text,
            confirm_delete: None,
            filter: String::new(),
            dex_query: String::new(),
            dex_search: String::new(),
            dex_filter: None,
            dex_page: 0,
            dex_lists: vec![],
            dex_pick: None,
            dex_status: String::new(),
            custom: Custom::default(),
            sprites: Sprites::default(),
            message: None,
        }
    }

    /// Called when data is replaced from the cloud.
    pub fn reset_if_missing(&mut self, games: &Games) {
        if let Some(id) = &self.game {
            if !games.games.iter().any(|g| &g.id == id) {
                self.game = None;
            }
        }
        self.editors.clear();
        if let Some(g) = self.current(games) {
            let g = g.clone();
            self.sync_editors(&g);
        }
    }

    fn current<'a>(&self, games: &'a Games) -> Option<&'a Game> {
        let id = self.game.as_ref()?;
        games.games.iter().find(|g| &g.id == id)
    }

    fn sync_editors(&mut self, g: &Game) {
        let mut all = vec![];
        for b in g.sections.iter().flat_map(|s| &s.blocks) {
            flatten(&b.fields, &mut all);
        }
        for f in all {
            if f.kind == FieldKind::LongText && !self.editors.contains_key(&f.id) {
                self.editors.insert(f.id.clone(), text_editor::Content::with_text(&f.value));
            }
        }
    }

    fn sprite_tasks(&mut self, g: &Game, sh: &Shared) -> Task<Msg> {
        let mut tasks = vec![];
        let mut all = vec![];
        for b in g.sections.iter().flat_map(|s| &s.blocks) {
            flatten(&b.fields, &mut all);
        }
        for f in all {
            match f.kind {
                FieldKind::Pokemon => tasks.push(self.sprites.request(species_id(&sh.names, &f.value), Msg::Sprite)),
                FieldKind::PokemonTeam => {
                    for sp in f.value.split(',') {
                        tasks.push(self.sprites.request(species_id(&sh.names, sp.trim()), Msg::Sprite));
                    }
                }
                _ => {}
            }
        }
        for e in self.visible_dex(g).into_iter().filter(|e| !e.custom) {
            tasks.push(self.sprites.request(species_id(&sh.names, &e.name), Msg::Sprite));
        }
        Task::batch(tasks)
    }

    fn filtered_dex<'a>(&self, g: &'a Game) -> Vec<&'a DexEntry> {
        let q = crate::data::norm(&self.dex_search);
        let mut v: Vec<&DexEntry> = g
            .dex
            .iter()
            .filter(|e| self.dex_filter.map(|f| e.status == f).unwrap_or(true))
            .filter(|e| q.is_empty() || crate::data::norm(&e.name).contains(&q))
            .collect();
        v.sort_by(|a, b| a.number.unwrap_or(u32::MAX).cmp(&b.number.unwrap_or(u32::MAX)).then(a.name.cmp(&b.name)));
        v
    }

    fn visible_dex<'a>(&self, g: &'a Game) -> Vec<&'a DexEntry> {
        self.filtered_dex(g).into_iter().skip(self.dex_page * PAGE).take(PAGE).collect()
    }

    fn apply_image(&mut self, games: &mut Games, target: &Target, name: Option<String>) {
        match target {
            Target::DraftThumb => {
                if let Some(d) = &mut self.draft {
                    d.thumbnail = name;
                }
            }
            Target::CustomSprite => self.custom.sprite = name,
            Target::BlockThumb(id) => {
                if let Some(g) = games.games.iter_mut().find(|g| Some(&g.id) == self.game.as_ref()) {
                    if let Some(b) = find_block(g, id) {
                        b.thumbnail = name;
                    }
                }
            }
            Target::FieldImage(id) => {
                if let Some(g) = games.games.iter_mut().find(|g| Some(&g.id) == self.game.as_ref()) {
                    if let Some(f) = find_field(g, id) {
                        f.value = name.unwrap_or_default();
                    }
                }
            }
        }
    }

    /// Returns the task and whether the games were modified.
    pub fn update(&mut self, msg: Msg, sh: &Shared, games: &mut Games) -> (Task<Msg>, bool) {
        let mut changed = true;
        let mut task = Task::none();
        let gid = self.game.clone();
        macro_rules! game {
            () => {
                games.games.iter_mut().find(|g| Some(&g.id) == gid.as_ref())
            };
        }
        // Any other user action cancels a pending "confirm delete".
        if !matches!(msg, Msg::DeleteGame(_) | Msg::DeleteSection | Msg::DeleteField(_) | Msg::Sprite(..) | Msg::DexLists(_)) {
            self.confirm_delete = None;
        }
        match msg {
            Msg::OpenGame(id) => {
                self.game = Some(id);
                self.section = 0;
                self.tab = Tab::Info;
                self.dex_page = 0;
                self.editors.clear();
                changed = false;
                if self.dex_lists.is_empty() {
                    task = Task::perform(api::fetch_pokedex_list(), Msg::DexLists);
                }
            }
            Msg::Back => {
                self.game = None;
                changed = false;
            }
            Msg::NewGame => {
                self.draft = Some(Draft::default());
                self.target = Some(Target::DraftThumb);
                changed = false;
            }
            Msg::EditGame(id) => {
                if let Some(g) = games.games.iter().find(|g| g.id == id) {
                    self.draft = Some(Draft {
                        id: Some(id),
                        title: g.title.clone(),
                        description: g.description.clone(),
                        thumbnail: g.thumbnail.clone(),
                    });
                    self.target = Some(Target::DraftThumb);
                }
                changed = false;
            }
            Msg::DraftTitle(t) => {
                if let Some(d) = &mut self.draft {
                    d.title = t;
                }
                changed = false;
            }
            Msg::DraftDesc(t) => {
                if let Some(d) = &mut self.draft {
                    d.description = t;
                }
                changed = false;
            }
            Msg::DraftSave => {
                if let Some(d) = self.draft.take() {
                    if d.title.trim().is_empty() {
                        self.message = Some("A game needs a title.".into());
                        self.draft = Some(d);
                        changed = false;
                    } else {
                        self.message = None;
                        match d.id.and_then(|id| games.games.iter_mut().find(|g| g.id == id)) {
                            Some(g) => {
                                g.title = d.title.trim().to_string();
                                g.description = d.description;
                                g.thumbnail = d.thumbnail;
                            }
                            None => games.games.push(Game {
                                title: d.title.trim().to_string(),
                                description: d.description,
                                thumbnail: d.thumbnail,
                                ..Default::default()
                            }),
                        }
                        self.target = None;
                    }
                }
            }
            Msg::DraftCancel => {
                self.draft = None;
                self.target = None;
                self.message = None;
                changed = false;
            }
            Msg::DeleteGame(id) => {
                if self.confirm_delete.as_ref() == Some(&id) {
                    games.games.retain(|g| g.id != id);
                    self.confirm_delete = None;
                } else {
                    self.confirm_delete = Some(id);
                    changed = false;
                }
            }
            Msg::SelectTarget(t) => {
                self.target = Some(t);
                changed = false;
            }
            Msg::Browse(t) => {
                changed = false;
                self.target = Some(t.clone());
                task = Task::perform(storage::pick_image(), move |r| Msg::Picked(t.clone(), r));
            }
            Msg::PasteInto(t) => {
                changed = false;
                self.target = Some(t.clone());
                task = Task::perform(
                    async { tokio::task::spawn_blocking(storage::import_clipboard).await.ok().flatten() },
                    move |r| Msg::Picked(t.clone(), r),
                );
            }
            Msg::Paste => {
                changed = false;
                if let Some(t) = self.target.clone() {
                    task = Task::perform(
                        async { tokio::task::spawn_blocking(storage::import_clipboard).await.ok().flatten() },
                        move |r| Msg::Picked(t.clone(), r),
                    );
                }
            }
            Msg::Dropped(path) => {
                changed = false;
                if let Some(t) = self.target.clone() {
                    let r = storage::import_image(&path).ok();
                    task = Task::done(Msg::Picked(t, r));
                } else {
                    self.message = Some("Click an image slot first, then drop the file.".into());
                }
            }
            Msg::Picked(t, name) => match name {
                Some(n) => {
                    self.message = None;
                    self.apply_image(games, &t, Some(n));
                    changed = !matches!(t, Target::DraftThumb | Target::CustomSprite);
                }
                None => {
                    changed = false;
                }
            },
            Msg::ClearImage(t) => {
                self.apply_image(games, &t, None);
                changed = !matches!(t, Target::DraftThumb | Target::CustomSprite);
            }
            Msg::Tab(t) => {
                self.tab = t;
                changed = false;
            }
            Msg::AddSection => {
                if let Some(g) = game!() {
                    g.sections.push(Section { name: format!("Section {}", g.sections.len() + 1), ..Default::default() });
                    self.section = g.sections.len() - 1;
                }
            }
            Msg::SelectSection(i) => {
                self.section = i;
                changed = false;
            }
            Msg::RenameSection(n) => {
                let i = self.section;
                if let Some(s) = game!().and_then(|g| g.sections.get_mut(i)) {
                    s.name = n;
                }
            }
            Msg::DeleteSection => {
                let i = self.section;
                changed = false;
                if let Some(g) = game!() {
                    if let Some(id) = g.sections.get(i).map(|s| s.id.clone()) {
                        if self.confirm_delete.as_ref() == Some(&id) {
                            g.sections.remove(i);
                            self.section = i.saturating_sub(1);
                            self.confirm_delete = None;
                            changed = true;
                        } else {
                            self.confirm_delete = Some(id);
                        }
                    }
                }
            }
            Msg::AddBlock => {
                let i = self.section;
                if let Some(s) = game!().and_then(|g| g.sections.get_mut(i)) {
                    s.blocks.insert(0, Block::default());
                }
            }
            Msg::BlockTitle(id, t) => {
                if let Some(b) = game!().and_then(|g| find_block(g, &id)) {
                    b.title = t;
                }
            }
            Msg::DeleteBlock(id) => {
                if let Some(g) = game!() {
                    for s in &mut g.sections {
                        s.blocks.retain(|b| b.id != id);
                    }
                }
            }
            Msg::MoveBlock(id, d) => {
                if let Some(g) = game!() {
                    for s in &mut g.sections {
                        if let Some(i) = s.blocks.iter().position(|b| b.id == id) {
                            dir_move(&mut s.blocks, i, d);
                        }
                    }
                }
            }
            Msg::ToggleBlock(id) => {
                if let Some(b) = game!().and_then(|g| find_block(g, &id)) {
                    b.collapsed = !b.collapsed;
                }
            }
            Msg::ToggleField(id) => {
                if let Some(f) = game!().and_then(|g| find_field(g, &id)) {
                    f.value = if f.value == "collapsed" { String::new() } else { "collapsed".into() };
                }
            }
            Msg::Filter(q) => {
                self.filter = q;
                changed = false;
            }
            Msg::NewKind(k) => {
                self.new_kind = k;
                changed = false;
            }
            Msg::AddField(bid) => {
                let kind = self.new_kind;
                let mut f = Field { kind, name: kind.to_string(), ..Default::default() };
                if kind == FieldKind::Rating {
                    f.value = "0".into();
                }
                // `bid` is either a block id or the id of a Section field.
                if let Some(g) = game!() {
                    if let Some(b) = find_block(g, &bid) {
                        b.fields.push(f);
                    } else if let Some(parent) = find_field(g, &bid) {
                        parent.children.push(f);
                    }
                }
            }
            Msg::FieldName(id, n) => {
                if let Some(f) = game!().and_then(|g| find_field(g, &id)) {
                    f.name = n;
                }
            }
            Msg::FieldKind(id, k) => {
                if let Some(f) = game!().and_then(|g| find_field(g, &id)) {
                    f.kind = k;
                    f.value.clear();
                    if k != FieldKind::Section {
                        f.children.clear();
                    }
                    if k == FieldKind::Rating {
                        f.value = "0".into();
                    }
                }
                self.editors.remove(&id);
            }
            Msg::FieldValue(id, v) => {
                if let Some(f) = game!().and_then(|g| find_field(g, &id)) {
                    if f.kind == FieldKind::Number && !v.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | ',')) {
                        changed = false;
                    } else {
                        f.value = v;
                    }
                }
            }
            Msg::FieldCheck(id, b) => {
                if let Some(f) = game!().and_then(|g| find_field(g, &id)) {
                    f.value = b.to_string();
                }
            }
            Msg::FieldOptions(id, o) => {
                if let Some(f) = game!().and_then(|g| find_field(g, &id)) {
                    f.options = o;
                }
            }
            Msg::DeleteField(id) => {
                let is_section = game!().and_then(|g| find_field(g, &id)).map(|f| f.kind == FieldKind::Section) == Some(true);
                if is_section && self.confirm_delete.as_ref() != Some(&id) {
                    self.confirm_delete = Some(id);
                    changed = false;
                } else if let Some(g) = game!() {
                    self.confirm_delete = None;
                    for b in g.sections.iter_mut().flat_map(|s| s.blocks.iter_mut()) {
                        if with_siblings(&mut b.fields, &id, &mut |v, i| {
                            v.remove(i);
                        }) {
                            break;
                        }
                    }
                    self.editors.remove(&id);
                }
            }
            Msg::MoveField(id, d) => {
                if let Some(g) = game!() {
                    for b in g.sections.iter_mut().flat_map(|s| s.blocks.iter_mut()) {
                        if with_siblings(&mut b.fields, &id, &mut |v, i| dir_move(v, i, d)) {
                            break;
                        }
                    }
                }
            }
            Msg::Editor(id, action) => {
                let is_edit = action.is_edit();
                if let Some(c) = self.editors.get_mut(&id) {
                    c.perform(action);
                    if is_edit {
                        let text = c.text();
                        if let Some(f) = game!().and_then(|g| find_field(g, &id)) {
                            f.value = text;
                        }
                    }
                    changed = is_edit;
                } else {
                    changed = false;
                }
            }
            Msg::ToggleType(id, t) => {
                if let Some(f) = game!().and_then(|g| find_field(g, &id)) {
                    let mut list: Vec<String> = f.value.split(',').filter(|s| !s.is_empty()).map(String::from).collect();
                    if let Some(p) = list.iter().position(|x| *x == t) {
                        list.remove(p);
                    } else {
                        list.push(t);
                    }
                    f.value = list.join(",");
                }
            }
            Msg::OpenUrl(u) => {
                changed = false;
                let url = if u.contains("://") { u } else { format!("https://{u}") };
                let _ = open::that(url);
            }
            // ------------------------------------------------------- dex
            Msg::DexQuery(q) => {
                self.dex_query = q;
                changed = false;
            }
            Msg::DexAdd(name) => {
                self.dex_query.clear();
                let name = slug(&name);
                let id = species_id(&sh.names, &name);
                if id == 0 {
                    self.message = Some(format!("Unknown Pokémon '{name}'."));
                    changed = false;
                } else if let Some(g) = game!() {
                    if !g.dex.iter().any(|e| !e.custom && e.name == name) {
                        g.dex.push(DexEntry { name, number: Some(id), ..Default::default() });
                    }
                    self.message = None;
                }
            }
            Msg::DexCycle(id) => {
                if let Some(e) = game!().and_then(|g| g.dex.iter_mut().find(|e| e.id == id)) {
                    e.status = e.status.next();
                }
            }
            Msg::DexNote(id, n) => {
                if let Some(e) = game!().and_then(|g| g.dex.iter_mut().find(|e| e.id == id)) {
                    e.note = n;
                }
            }
            Msg::DexRemove(id) => {
                if let Some(g) = game!() {
                    g.dex.retain(|e| e.id != id);
                }
            }
            Msg::DexFilter(f) => {
                self.dex_filter = f;
                self.dex_page = 0;
                changed = false;
            }
            Msg::DexSearch(s) => {
                self.dex_search = s;
                self.dex_page = 0;
                changed = false;
            }
            Msg::DexPage(d) => {
                self.dex_page = (self.dex_page as i32 + d).max(0) as usize;
                changed = false;
            }
            Msg::DexLists(r) => {
                changed = false;
                if let Ok(l) = r {
                    self.dex_lists = (*l).clone();
                }
            }
            Msg::DexPick(p) => {
                self.dex_pick = Some(p);
                changed = false;
            }
            Msg::DexImport => {
                changed = false;
                if let Some(p) = self.dex_pick.clone() {
                    self.dex_status = format!("Importing {}…", pretty(&p));
                    task = Task::perform(api::fetch_pokedex(p), Msg::DexImported);
                }
            }
            Msg::DexImported(r) => match r {
                Ok(list) => {
                    let n = list.len();
                    if let Some(g) = game!() {
                        for (num, name) in list {
                            if !g.dex.iter().any(|e| !e.custom && e.name == name) {
                                g.dex.push(DexEntry { name, number: Some(num), ..Default::default() });
                            }
                        }
                    }
                    self.dex_status = format!("Imported {n} entries.");
                }
                Err(e) => {
                    self.dex_status = e;
                    changed = false;
                }
            },
            Msg::CustomName(n) => {
                self.custom.name = n;
                changed = false;
            }
            Msg::CustomNumber(n) => {
                if n.chars().all(|c| c.is_ascii_digit()) {
                    self.custom.number = n;
                }
                changed = false;
            }
            Msg::CustomType(t) => {
                if let Some(p) = self.custom.types.iter().position(|x| *x == t) {
                    self.custom.types.remove(p);
                } else if self.custom.types.len() < 2 {
                    self.custom.types.push(t);
                }
                changed = false;
            }
            Msg::CustomAdd => {
                let c = std::mem::take(&mut self.custom);
                if c.name.trim().is_empty() {
                    self.custom = c;
                    self.message = Some("Custom Pokémon need a name.".into());
                    changed = false;
                } else if let Some(g) = game!() {
                    g.dex.push(DexEntry {
                        name: c.name.trim().to_string(),
                        number: c.number.parse().ok(),
                        custom: true,
                        types: c.types,
                        sprite: c.sprite,
                        ..Default::default()
                    });
                    self.message = None;
                }
            }
            Msg::Sprite(id, h) => {
                self.sprites.insert(id, h);
                changed = false;
            }
        }
        if let Some(g) = self.current(games).cloned() {
            self.sync_editors(&g);
            let st = self.sprite_tasks(&g, sh);
            task = Task::batch([task, st]);
        }
        (task, changed)
    }

    // ---------------------------------------------------------------- view

    pub fn view<'a>(&'a self, sh: &'a Shared, games: &'a Games) -> Element<'a, Msg> {
        let th = sh.th;
        let body: Element<Msg> = if let Some(d) = &self.draft {
            self.draft_view(th, d)
        } else if let Some(g) = self.current(games) {
            self.game_view(sh, g)
        } else {
            self.list_view(th, games)
        };
        let mut col = column![].spacing(8);
        if let Some(m) = &self.message {
            col = col.push(text(m.clone()).size(13).color(Color::from_rgb8(0xf0, 0xb4, 0x29)));
        }
        col = col.push(body);
        scrollable(container(col).padding(14)).width(Length::Fill).height(Length::Fill).into()
    }

    fn image_slot<'a>(&'a self, th: AppTheme, current: Option<&'a str>, target: Target, size: f32) -> Element<'a, Msg> {
        let active = self.target.as_ref() == Some(&target);
        let inner: Element<Msg> = match current {
            Some(n) => stored_image(n, size),
            None => container(text("Click, then Ctrl+V\nor drop a file").size(11).color(th.muted()).center())
                .width(size)
                .height(size)
                .center_x(size)
                .center_y(size)
                .into(),
        };
        let slot = button(inner)
            .padding(2)
            .style(move |_, s| {
                let mut st = th.button(s, active);
                st.border.width = if active { 2.0 } else { 1.0 };
                st
            })
            .on_press(Msg::SelectTarget(target.clone()));
        let controls = column![
            btn(th, "Browse…", Some(Msg::Browse(target.clone()))),
            btn(th, "Paste", Some(Msg::PasteInto(target.clone()))),
            btn(th, "Clear", current.map(|_| Msg::ClearImage(target))),
        ]
        .spacing(4);
        row![slot, controls].spacing(6).align_y(Alignment::Start).into()
    }

    fn draft_view<'a>(&'a self, th: AppTheme, d: &'a Draft) -> Element<'a, Msg> {
        card(
            th,
            column![
                heading(if d.id.is_some() { "Edit game" } else { "Add a game" }),
                field_row("Title", th, input(th, "e.g. Pokémon Radical Red", &d.title, Msg::DraftTitle).width(Length::Fill)),
                field_row("Description", th, input(th, "optional", &d.description, Msg::DraftDesc).width(Length::Fill)),
                field_row("Thumbnail", th, self.image_slot(th, d.thumbnail.as_deref(), Target::DraftThumb, 110.0)),
                muted(th, "Thumbnail: paste from the clipboard (Ctrl+V), drag an image file onto the window, or browse your disk."),
                row![btn(th, "Save", Some(Msg::DraftSave)), btn(th, "Cancel", Some(Msg::DraftCancel))].spacing(8),
            ]
            .spacing(10),
        )
    }

    fn list_view<'a>(&'a self, th: AppTheme, games: &'a Games) -> Element<'a, Msg> {
        let mut cards: Vec<Element<Msg>> = vec![];
        for g in &games.games {
            let confirming = self.confirm_delete.as_ref() == Some(&g.id);
            let thumb: Element<Msg> = match &g.thumbnail {
                Some(t) => stored_image(t, 150.0),
                None => container(text("🎮").size(48)).width(150).height(150).center_x(150).center_y(150).style(move |_| th.panel()).into(),
            };
            cards.push(
                container(
                    column![
                        thumb,
                        text(g.title.clone()).size(16),
                        muted(th, g.description.clone()).width(150),
                        row![
                            btn(th, "Open", Some(Msg::OpenGame(g.id.clone()))),
                            btn(th, "Edit", Some(Msg::EditGame(g.id.clone()))),
                            btn(th, if confirming { "Sure?" } else { "✕" }, Some(Msg::DeleteGame(g.id.clone()))),
                        ]
                        .spacing(4),
                    ]
                    .spacing(6),
                )
                .padding(10)
                .style(move |_| th.card())
                .into(),
            );
        }
        let grid = row(cards).spacing(10).wrap();
        column![
            row![heading("Games"), Space::new().width(Length::Fill), btn(th, "＋ Add game", Some(Msg::NewGame))].align_y(Alignment::Center),
            if games.games.is_empty() { muted(th, "Add the Pokémon games you are playing — official games, fan games or ROM hacks.") } else { text("") },
            grid,
        ]
        .spacing(12)
        .into()
    }

    fn game_view<'a>(&'a self, sh: &'a Shared, g: &'a Game) -> Element<'a, Msg> {
        let th = sh.th;
        let header = row![
            btn(th, "← Games", Some(Msg::Back)),
            g.thumbnail.as_deref().map(|t| stored_image(t, 40.0)).unwrap_or_else(|| Space::new().into()),
            column![text(g.title.clone()).size(22), muted(th, g.description.clone())],
            Space::new().width(Length::Fill),
            btn_sel(th, "Info", self.tab == Tab::Info, Msg::Tab(Tab::Info)),
            btn_sel(th, format!("Pokédex ({})", g.dex.len()), self.tab == Tab::Dex, Msg::Tab(Tab::Dex)),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let body = match self.tab {
            Tab::Info => self.info_view(sh, g),
            Tab::Dex => self.dex_view(sh, g),
        };
        column![header, body].spacing(12).into()
    }

    fn info_view<'a>(&'a self, sh: &'a Shared, g: &'a Game) -> Element<'a, Msg> {
        let th = sh.th;
        let tabs = row(g.sections.iter().enumerate().map(|(i, s)| btn_sel(th, s.name.clone(), i == self.section, Msg::SelectSection(i)).into()))
            .spacing(4)
            .wrap();
        let q = self.filter.trim().to_lowercase();
        let filter_bar = row![
            input(th, "🔍 Filter fields, blocks and values…", &self.filter, Msg::Filter).width(Length::Fill),
            btn(th, "Clear", if self.filter.is_empty() { None } else { Some(Msg::Filter(String::new())) }),
        ]
        .spacing(8);
        if !q.is_empty() {
            let mut col = column![filter_bar].spacing(10);
            let mut found = 0;
            for s in &g.sections {
                let hits: Vec<&Block> = s.blocks.iter().filter(|b| block_matches(b, &q)).collect();
                if hits.is_empty() {
                    continue;
                }
                col = col.push(text(s.name.clone()).size(15).color(th.accent()));
                for b in hits {
                    found += 1;
                    col = col.push(self.block_view(sh, b, Some(q.clone())));
                }
            }
            if found == 0 {
                col = col.push(muted(th, "No fields match."));
            }
            return col.into();
        }
        let mut col = column![filter_bar, row![tabs, btn(th, "＋ Section", Some(Msg::AddSection))].spacing(8)].spacing(10);
        let Some(section) = g.sections.get(self.section) else {
            return col
                .push(muted(th, "Add a section such as “Gym Leaders”, “Story Acts” or “Characters”, then fill it with blocks."))
                .into();
        };
        col = col.push(
            row![
                input(th, "Section name", &section.name, Msg::RenameSection).width(220),
                btn(
                    th,
                    if self.confirm_delete.as_ref() == Some(&section.id) { "Confirm delete?" } else { "Delete section" },
                    Some(Msg::DeleteSection)
                ),
                Space::new().width(Length::Fill),
                btn(th, "＋ Add block", Some(Msg::AddBlock)),
            ]
            .spacing(8),
        );
        for b in &section.blocks {
            col = col.push(self.block_view(sh, b, None));
        }
        col.into()
    }

    fn block_view<'a>(&'a self, sh: &'a Shared, b: &'a Block, q: Option<String>) -> Element<'a, Msg> {
        let th = sh.th;
        let head = row![
            btn(th, if b.collapsed { "▸" } else { "▾" }, Some(Msg::ToggleBlock(b.id.clone()))),
            input(th, "Block title", &b.title, {
                let id = b.id.clone();
                move |t| Msg::BlockTitle(id.clone(), t)
            })
            .width(Length::Fill),
            btn(th, "↑", Some(Msg::MoveBlock(b.id.clone(), -1))),
            btn(th, "↓", Some(Msg::MoveBlock(b.id.clone(), 1))),
            btn(th, "✕", Some(Msg::DeleteBlock(b.id.clone()))),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        let mut c = column![head].spacing(10);
        if let Some(q) = &q {
            // Filtering: show only the matching fields (all of them if the block title matches).
            let all = b.title.to_lowercase().contains(q.as_str());
            for f in &b.fields {
                if all || field_matches(f, q) {
                    c = c.push(self.field_view(sh, f, Some(q.as_str()), all));
                }
            }
        } else if !b.collapsed {
            c = c.push(field_row("Thumbnail", th, self.image_slot(th, b.thumbnail.as_deref(), Target::BlockThumb(b.id.clone()), 80.0)));
            for f in &b.fields {
                c = c.push(self.field_view(sh, f, None, false));
            }
            let kinds: Vec<String> = FieldKind::ALL.iter().map(|k| k.to_string()).collect();
            c = c.push(
                row![
                    pick(th, kinds, Some(self.new_kind.to_string()), |s| {
                        Msg::NewKind(FieldKind::ALL.into_iter().find(|k| k.to_string() == s).unwrap_or(FieldKind::Text))
                    }),
                    btn(th, "＋ Add field", Some(Msg::AddField(b.id.clone()))),
                ]
                .spacing(8),
            );
        }
        card(th, c)
    }

    fn field_view<'a>(&'a self, sh: &'a Shared, f: &'a Field, q: Option<&str>, show_all: bool) -> Element<'a, Msg> {
        let th = sh.th;
        let id = f.id.clone();
        let kinds: Vec<String> = FieldKind::ALL.iter().map(|k| k.to_string()).collect();
        let toggle: Element<Msg> = if f.kind == FieldKind::Section {
            btn(th, if f.value == "collapsed" && q.is_none() { "▸" } else { "▾" }, Some(Msg::ToggleField(id.clone()))).into()
        } else {
            Space::new().into()
        };
        let head = row![
            toggle,
            input(th, "Field name", &f.name, {
                let id = id.clone();
                move |n| Msg::FieldName(id.clone(), n)
            })
            .width(Length::FillPortion(2)),
            pick(th, kinds, Some(f.kind.to_string()), {
                let id = id.clone();
                move |s| Msg::FieldKind(id.clone(), FieldKind::ALL.into_iter().find(|k| k.to_string() == s).unwrap_or(FieldKind::Text))
            }),
            btn(th, "↑", Some(Msg::MoveField(id.clone(), -1))),
            btn(th, "↓", Some(Msg::MoveField(id.clone(), 1))),
            btn(th, if self.confirm_delete.as_ref() == Some(&f.id) { "Confirm delete?" } else { "✕" }, Some(Msg::DeleteField(id.clone()))),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let on_val = {
            let id = id.clone();
            move |v: String| Msg::FieldValue(id.clone(), v)
        };
        let value: Element<Msg> = match f.kind {
            FieldKind::Text => input(th, "text", &f.value, on_val).width(Length::Fill).into(),
            FieldKind::Number => input(th, "0", &f.value, on_val).width(140).into(),
            FieldKind::Date => input(th, "YYYY-MM-DD", &f.value, on_val).width(160).into(),
            FieldKind::Url => row![
                input(th, "https://…", &f.value, on_val).width(Length::Fill),
                btn(th, "Open", if f.value.trim().is_empty() { None } else { Some(Msg::OpenUrl(f.value.clone())) })
            ]
            .spacing(6)
            .into(),
            FieldKind::LongText => match self.editors.get(&f.id) {
                Some(c) => text_editor(c).on_action({
                    let id = id.clone();
                    move |a| Msg::Editor(id.clone(), a)
                })
                .height(110)
                .into(),
                None => Space::new().into(),
            },
            FieldKind::Checkbox => checkbox(f.value == "true")
                .label("Yes")
                .on_toggle({
                    let id = id.clone();
                    move |b| Msg::FieldCheck(id.clone(), b)
                })
                .into(),
            FieldKind::Image => self.image_slot(th, Some(f.value.as_str()).filter(|s| !s.is_empty()), Target::FieldImage(id.clone()), 100.0),
            FieldKind::Pokemon => {
                let sid = species_id(&sh.names, &f.value);
                column![
                    row![sprite(self.sprites.get(sid), 48.0), input(th, "Pokémon name", &f.value, on_val).width(220)]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    suggestions(th, &sh.names, &f.value, {
                        let id = id.clone();
                        move |n| Msg::FieldValue(id.clone(), n)
                    }),
                ]
                .spacing(4)
                .into()
            }
            FieldKind::PokemonTeam => {
                let last = f.value.rsplit(',').next().unwrap_or("").trim().to_string();
                let before = f.value.rfind(',').map(|i| f.value[..=i].to_string() + " ").unwrap_or_default();
                column![
                    input(th, "comma separated: pikachu, charizard…", &f.value, on_val).width(Length::Fill),
                    row(f.value.split(',').map(|s| sprite(self.sprites.get(species_id(&sh.names, s.trim())), 48.0))).spacing(4),
                    suggestions(th, &sh.names, &last, {
                        let id = id.clone();
                        move |n| Msg::FieldValue(id.clone(), format!("{before}{n}, "))
                    }),
                ]
                .spacing(4)
                .into()
            }
            FieldKind::Types => {
                let sel: Vec<&str> = f.value.split(',').collect();
                row(types::TYPES.iter().map(|t| {
                    let on = sel.contains(t);
                    let c = crate::theme::type_color(t);
                    button(text(pretty(t)).size(12).color(Color::WHITE))
                        .padding([3, 8])
                        .on_press(Msg::ToggleType(id.clone(), t.to_string()))
                        .style(move |_, _| button::Style {
                            background: Some(iced::Background::Color(Color { a: if on { 1.0 } else { 0.28 }, ..c })),
                            text_color: Color::WHITE,
                            border: iced::border::rounded(6),
                            ..Default::default()
                        })
                        .into()
                }))
                .spacing(4)
                .wrap()
                .into()
            }
            FieldKind::Tags => column![
                input(th, "comma separated tags", &f.value, on_val).width(Length::Fill),
                row(f.value.split(',').map(str::trim).filter(|s| !s.is_empty()).map(|t| {
                    container(text(t.to_string()).size(12)).padding([2, 8]).style(move |_| th.card()).into()
                }))
                .spacing(4)
                .wrap(),
            ]
            .spacing(4)
            .into(),
            FieldKind::Select => {
                let opts: Vec<String> = f.options.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                row![
                    pick(th, opts, Some(f.value.clone()).filter(|s| !s.is_empty()), on_val),
                    input(th, "options, comma separated", &f.options, {
                        let id = id.clone();
                        move |o| Msg::FieldOptions(id.clone(), o)
                    })
                    .width(Length::Fill),
                ]
                .spacing(8)
                .into()
            }
            FieldKind::Rating => {
                let v: u8 = f.value.parse().unwrap_or(0);
                row((1..=5u8).map(|i| {
                    let id = id.clone();
                    button(text(if i <= v { "★" } else { "☆" }).size(20).color(Color::from_rgb8(0xf5, 0xc8, 0x2e)))
                        .padding([0, 4])
                        .style(|_, _| button::Style::default())
                        .on_press(Msg::FieldValue(id, if i == v { "0".into() } else { i.to_string() }))
                        .into()
                }))
                .into()
            }
            FieldKind::Section => {
                let filtering = q.is_some();
                let all = show_all || q.map_or(false, |q| name_matches(f, q));
                if filtering || f.value != "collapsed" {
                    let mut c = column![].spacing(8);
                    for ch in &f.children {
                        if q.map_or(true, |q| all || field_matches(ch, q)) {
                            c = c.push(self.field_view(sh, ch, q, all));
                        }
                    }
                    if !filtering {
                        let kinds: Vec<String> = FieldKind::ALL.iter().map(|k| k.to_string()).collect();
                        c = c.push(
                            row![
                                pick(th, kinds, Some(self.new_kind.to_string()), |s| {
                                    Msg::NewKind(FieldKind::ALL.into_iter().find(|k| k.to_string() == s).unwrap_or(FieldKind::Text))
                                }),
                                btn(th, "＋ Add to section", Some(Msg::AddField(id.clone()))),
                            ]
                            .spacing(8),
                        );
                    }
                    container(c).padding(iced::Padding { left: 18.0, ..iced::Padding::ZERO }).into()
                } else {
                    muted(th, format!("{} hidden field(s)", f.children.len())).into()
                }
            }
            FieldKind::Color => {
                let c = parse_color(&f.value);
                row![
                    container(Space::new().width(32).height(24)).style(move |_| container::Style {
                        background: Some(iced::Background::Color(c.unwrap_or(Color::TRANSPARENT))),
                        border: iced::Border { color: th.muted(), width: 1.0, radius: 4.0.into() },
                        ..Default::default()
                    }),
                    input(th, "#rrggbb", &f.value, on_val).width(120),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
            }
        };
        container(column![head, value].spacing(6)).padding(8).width(Length::Fill).style(move |_| th.panel()).into()
    }

    fn dex_view<'a>(&'a self, sh: &'a Shared, g: &'a Game) -> Element<'a, Msg> {
        let th = sh.th;
        let total = g.dex.len();
        let seen = g.dex.iter().filter(|e| e.status != DexStatus::Unseen).count();
        let caught = g.dex.iter().filter(|e| matches!(e.status, DexStatus::Caught | DexStatus::Shiny)).count();
        let shiny = g.dex.iter().filter(|e| e.status == DexStatus::Shiny).count();

        let add = column![
            heading("Add to Pokédex"),
            row![
                input(th, "Add a Pokémon…", &self.dex_query, Msg::DexQuery)
                    .on_submit(Msg::DexAdd(self.dex_query.clone()))
                    .width(Length::Fill),
                btn(th, "Add", Some(Msg::DexAdd(self.dex_query.clone()))),
            ]
            .spacing(8),
            suggestions(th, &sh.names, &self.dex_query, Msg::DexAdd),
            row![
                pick(th, self.dex_lists.clone(), self.dex_pick.clone(), Msg::DexPick),
                btn(th, "Import regional Pokédex", self.dex_pick.as_ref().map(|_| Msg::DexImport)),
                muted(th, self.dex_status.clone()),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            muted(th, "Custom Pokémon (fakemon, for fan games and ROM hacks)"),
            row![
                input(th, "Name", &self.custom.name, Msg::CustomName).width(150),
                input(th, "# (optional)", &self.custom.number, Msg::CustomNumber).width(100),
                self.image_slot(th, self.custom.sprite.as_deref(), Target::CustomSprite, 56.0),
                btn(th, "Add custom", Some(Msg::CustomAdd)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row(types::TYPES.iter().map(|t| {
                let on = self.custom.types.iter().any(|x| x == t);
                btn_sel(th, pretty(t), on, Msg::CustomType(t.to_string())).padding([2, 6]).into()
            }))
            .spacing(3)
            .wrap(),
        ]
        .spacing(8);

        let filters = row![
            input(th, "Search…", &self.dex_search, Msg::DexSearch).width(180),
            btn_sel(th, "All", self.dex_filter.is_none(), Msg::DexFilter(None)),
            row(DexStatus::ALL.iter().map(|s| btn_sel(th, s.to_string(), self.dex_filter == Some(*s), Msg::DexFilter(Some(*s))).into()))
                .spacing(4),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let filtered = self.filtered_dex(g);
        let pages = filtered.len().div_ceil(PAGE).max(1);
        let page = self.dex_page.min(pages - 1);
        let mut list = column![].spacing(4);
        for e in self.visible_dex(g) {
            let pic: Element<Msg> = if e.custom {
                e.sprite.as_deref().map(|s| stored_image(s, 44.0)).unwrap_or_else(|| Space::new().width(44).height(44).into())
            } else {
                sprite(self.sprites.get(species_id(&sh.names, &e.name)), 44.0)
            };
            let color = match e.status {
                DexStatus::Unseen => th.muted(),
                DexStatus::Seen => Color::from_rgb8(0x8a, 0xb4, 0xff),
                DexStatus::Caught => Color::from_rgb8(0x6a, 0xe0, 0x8a),
                DexStatus::Shiny => Color::from_rgb8(0xff, 0xd8, 0x4a),
            };
            list = list.push(
                container(
                    row![
                        pic,
                        text(e.number.map(|n| format!("#{n:04}")).unwrap_or_default()).size(13).width(54),
                        column![
                            text(if e.custom { e.name.clone() } else { pretty(&e.name) }).size(15),
                            if e.custom { type_row(th, &e.types) } else { Space::new().into() },
                        ]
                        .width(150),
                        button(text(e.status.to_string()).size(13).color(color))
                            .width(86)
                            .padding([5, 8])
                            .style(move |_, s| th.button(s, false))
                            .on_press(Msg::DexCycle(e.id.clone())),
                        input(th, "note", &e.note, {
                            let id = e.id.clone();
                            move |n| Msg::DexNote(id.clone(), n)
                        })
                        .width(Length::Fill),
                        btn(th, "✕", Some(Msg::DexRemove(e.id.clone()))),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding(4)
                .style(move |_| th.panel()),
            );
        }
        let pager = row![
            btn(th, "◀", if page > 0 { Some(Msg::DexPage(-1)) } else { None }),
            muted(th, format!("Page {} / {} · {} entries", page + 1, pages, filtered.len())),
            btn(th, "▶", if page + 1 < pages { Some(Msg::DexPage(1)) } else { None }),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        column![
            card(th, add),
            text(format!("Caught {caught} / {total}  ·  Seen {seen}  ·  Shiny {shiny}")).size(16).color(th.accent()),
            filters,
            list,
            pager,
        ]
        .spacing(10)
        .into()
    }
}

fn parse_color(s: &str) -> Option<Color> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Color::from_rgb8((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(name: &str, value: &str) -> Field {
        Field { name: name.into(), value: value.into(), ..Default::default() }
    }

    fn nested() -> Vec<Field> {
        let inner = Field { kind: FieldKind::Section, children: vec![f("Ace", "Charizard")], ..f("Team", "") };
        let outer = Field { kind: FieldKind::Section, children: vec![inner, f("Badge", "Boulder")], ..f("Brock", "") };
        vec![outer, f("Notes", "hello")]
    }

    #[test]
    fn filter_matches_through_nesting() {
        let v = nested();
        assert!(field_matches(&v[0], "charizard"));
        assert!(field_matches(&v[0], "team"));
        assert!(!field_matches(&v[1], "charizard"));
        assert!(!field_matches(&v[0], "pikachu"));
    }

    #[test]
    fn find_and_delete_nested() {
        let mut v = nested();
        let id = v[0].children[0].children[0].id.clone();
        assert_eq!(find_in(&mut v, &id).unwrap().name, "Ace");
        assert!(with_siblings(&mut v, &id, &mut |s, i| {
            s.remove(i);
        }));
        assert!(v[0].children[0].children.is_empty());
        let mut all = vec![];
        flatten(&v, &mut all);
        assert_eq!(all.len(), 4);
    }

    #[test]
    fn move_nested_field() {
        let mut v = nested();
        let id = v[0].children[1].id.clone();
        with_siblings(&mut v, &id, &mut |s, i| dir_move(s, i, -1));
        assert_eq!(v[0].children[0].name, "Badge");
    }
}
