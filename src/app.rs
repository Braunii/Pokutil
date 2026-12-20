use crate::api::{self, SpeciesName};
use crate::model::*;
use crate::storage;
use crate::sync;
use crate::theme::AppTheme;
use crate::tools::{catch_calc, games, pokedex, team_builder};
use crate::ui::widgets::*;
use iced::widget::pane_grid::{self, Axis, PaneGrid};
use iced::widget::{column, container, mouse_area, opaque, row, scrollable, stack, text, text_input, Space};
use iced::{event, keyboard, mouse, window, Alignment, Element, Length, Subscription, Task, Theme};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

type TabId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    Pokedex,
    TeamBuilder,
    CatchRate,
    Games,
}

impl ToolKind {
    const ALL: [ToolKind; 4] = [ToolKind::Pokedex, ToolKind::TeamBuilder, ToolKind::CatchRate, ToolKind::Games];
    fn title(self) -> &'static str {
        match self {
            ToolKind::Pokedex => "Pokédex",
            ToolKind::TeamBuilder => "Team Builder",
            ToolKind::CatchRate => "Catch Rate",
            ToolKind::Games => "Games",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            ToolKind::Pokedex => "📖",
            ToolKind::TeamBuilder => "⚔",
            ToolKind::CatchRate => "◓",
            ToolKind::Games => "🎮",
        }
    }
}

enum Tool {
    Pokedex(pokedex::Pokedex),
    Team(team_builder::TeamBuilder),
    Catch(catch_calc::CatchCalc),
    Games(games::GamesTool),
}

struct Tab {
    kind: ToolKind,
    tool: Tool,
}

struct Group {
    tabs: Vec<TabId>,
    active: Option<TabId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Left,
    Right,
    Top,
    Bottom,
    Center,
}

#[derive(Debug, Clone)]
pub enum Message {
    ToggleSidebar,
    OpenTool(ToolKind),
    SetTheme(AppTheme),
    TabPressed(pane_grid::Pane, TabId),
    CloseTab(TabId),
    PaneClicked(pane_grid::Pane),
    PaneResized(pane_grid::ResizeEvent),
    Hover(Option<(pane_grid::Pane, Zone)>),
    MouseMoved,
    MouseReleased,
    Pokedex(TabId, pokedex::Msg),
    Team(TabId, team_builder::Msg),
    Catch(TabId, catch_calc::Msg),
    Games(TabId, games::Msg),
    Names(Result<Arc<Vec<SpeciesName>>, String>),
    Tick,
    Uploaded(Result<String, String>),
    LoadCloud,
    CloudLoaded(Result<usize, String>),
    CloudDialog(bool),
    CloudField(CloudField, String),
    CloudTest,
    CloudTested(Result<(), String>),
    CloudSave,
    CloudRemove,
    Paste,
    Dropped(std::path::PathBuf),
    CloseRequested,
}

#[derive(Debug, Clone, Copy)]
pub enum CloudField {
    Account,
    Access,
    Secret,
    Bucket,
}

pub struct App {
    config: Config,
    teams: Teams,
    games: Games,
    shared: Shared,
    panes: pane_grid::State<Group>,
    focus: pane_grid::Pane,
    tabs: HashMap<TabId, Tab>,
    next_id: TabId,
    pressed: Option<TabId>,
    dragging: bool,
    hover: Option<(pane_grid::Pane, Zone)>,
    // persistence & sync
    teams_dirty: bool,
    games_dirty: bool,
    last_change: Instant,
    upload_pending: bool,
    uploading: bool,
    sync_status: String,
    confirm_load: bool,
    cloud_open: bool,
    cloud_form: R2Config,
    cloud_msg: String,
}

impl App {
    pub fn boot() -> (App, Task<Message>) {
        let config = storage::load_config();
        let (panes, focus) = pane_grid::State::new(Group { tabs: vec![], active: None });
        let mut app = App {
            shared: Shared { th: config.theme, names: Arc::new(vec![]) },
            cloud_form: config.r2.clone().unwrap_or_default(),
            teams: storage::load_teams(),
            games: storage::load_games(),
            config,
            panes,
            focus,
            tabs: HashMap::new(),
            next_id: 1,
            pressed: None,
            dragging: false,
            hover: None,
            teams_dirty: false,
            games_dirty: false,
            last_change: Instant::now(),
            upload_pending: false,
            uploading: false,
            sync_status: String::new(),
            confirm_load: false,
            cloud_open: false,
            cloud_msg: String::new(),
        };
        let t = app.open_tool(ToolKind::Pokedex);
        (app, Task::batch([t, Task::perform(api::fetch_species_names(), Message::Names)]))
    }

    pub fn theme(&self) -> Theme {
        self.config.theme.iced_theme()
    }

    fn r2(&self) -> Option<R2Config> {
        self.config.r2.clone().filter(|c| c.is_complete())
    }

    fn mark_teams(&mut self) {
        self.teams_dirty = true;
        self.last_change = Instant::now();
    }
    fn mark_games(&mut self) {
        self.games_dirty = true;
        self.last_change = Instant::now();
    }

    fn flush(&mut self) {
        let mut saved = false;
        if self.teams_dirty {
            if let Err(e) = storage::save_teams(&self.teams) {
                self.sync_status = format!("Save failed: {e}");
            }
            self.teams_dirty = false;
            saved = true;
        }
        if self.games_dirty {
            if let Err(e) = storage::save_games(&self.games) {
                self.sync_status = format!("Save failed: {e}");
            }
            self.games_dirty = false;
            saved = true;
        }
        if saved && self.r2().is_some() {
            self.upload_pending = true;
        }
    }

    fn save_config(&self) {
        let _ = storage::save_config(&self.config);
    }

    // ---------------------------------------------------------- tabs

    fn open_tool(&mut self, kind: ToolKind) -> Task<Message> {
        let id = self.next_id;
        self.next_id += 1;
        let (tool, task) = match kind {
            ToolKind::Pokedex => (Tool::Pokedex(pokedex::Pokedex::new()), Task::none()),
            ToolKind::TeamBuilder => {
                let (t, task) = team_builder::TeamBuilder::new(&self.teams);
                (Tool::Team(t), task.map(move |m| Message::Team(id, m)))
            }
            ToolKind::CatchRate => (Tool::Catch(catch_calc::CatchCalc::new()), Task::none()),
            ToolKind::Games => (Tool::Games(games::GamesTool::new()), Task::none()),
        };
        self.tabs.insert(id, Tab { kind, tool });
        let pane = if self.panes.get(self.focus).is_some() { self.focus } else { *self.panes.iter().next().map(|(p, _)| p).unwrap() };
        self.focus = pane;
        if let Some(g) = self.panes.get_mut(pane) {
            g.tabs.push(id);
            g.active = Some(id);
        }
        task
    }

    fn group_of(&self, tab: TabId) -> Option<pane_grid::Pane> {
        self.panes.iter().find(|(_, g)| g.tabs.contains(&tab)).map(|(p, _)| *p)
    }

    /// Removes a tab from its group; closes the group if it becomes empty (unless it is the last pane).
    fn detach(&mut self, tab: TabId) {
        if let Some(p) = self.group_of(tab) {
            let mut empty = false;
            if let Some(g) = self.panes.get_mut(p) {
                let idx = g.tabs.iter().position(|t| *t == tab).unwrap_or(0);
                g.tabs.retain(|t| *t != tab);
                if g.active == Some(tab) {
                    g.active = g.tabs.get(idx.min(g.tabs.len().saturating_sub(1))).copied();
                }
                empty = g.tabs.is_empty();
            }
            if empty && self.panes.len() > 1 {
                self.panes.close(p);
                if self.focus == p {
                    self.focus = *self.panes.iter().next().map(|(p, _)| p).unwrap();
                }
            }
        }
    }

    fn drop_tab(&mut self, tab: TabId, target: pane_grid::Pane, zone: Zone) {
        let Some(src) = self.group_of(tab) else { return };
        let src_len = self.panes.get(src).map(|g| g.tabs.len()).unwrap_or(0);
        match zone {
            Zone::Center => {
                if src == target {
                    return;
                }
                self.detach(tab);
                if let Some(g) = self.panes.get_mut(target) {
                    g.tabs.push(tab);
                    g.active = Some(tab);
                    self.focus = target;
                }
            }
            edge => {
                if src == target && src_len <= 1 {
                    return;
                }
                // Remove the tab first (target pane survives because it keeps other tabs or is not the source).
                let target_alive = src != target || src_len > 1;
                if !target_alive {
                    return;
                }
                self.detach(tab);
                if self.panes.get(target).is_none() {
                    return;
                }
                let axis = if matches!(edge, Zone::Left | Zone::Right) { Axis::Vertical } else { Axis::Horizontal };
                if let Some((new, _)) = self.panes.split(axis, target, Group { tabs: vec![tab], active: Some(tab) }) {
                    if matches!(edge, Zone::Left | Zone::Top) {
                        self.panes.swap(target, new);
                    }
                    self.focus = new;
                }
            }
        }
    }

    fn games_tab(&self) -> Option<TabId> {
        let mut order: Vec<pane_grid::Pane> = vec![self.focus];
        order.extend(self.panes.iter().map(|(p, _)| *p));
        for p in order {
            if let Some(Group { active: Some(id), .. }) = self.panes.get(p) {
                if matches!(self.tabs.get(id), Some(Tab { tool: Tool::Games(_), .. })) {
                    return Some(*id);
                }
            }
        }
        None
    }

    // -------------------------------------------------------- update

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ToggleSidebar => {
                self.config.sidebar_visible = !self.config.sidebar_visible;
                self.save_config();
            }
            Message::OpenTool(k) => return self.open_tool(k),
            Message::SetTheme(t) => {
                self.config.theme = t;
                self.shared.th = t;
                self.save_config();
            }
            Message::TabPressed(pane, id) => {
                self.focus = pane;
                if let Some(g) = self.panes.get_mut(pane) {
                    g.active = Some(id);
                }
                self.pressed = Some(id);
            }
            Message::CloseTab(id) => {
                self.detach(id);
                self.tabs.remove(&id);
            }
            Message::PaneClicked(p) => self.focus = p,
            Message::PaneResized(e) => self.panes.resize(e.split, e.ratio),
            Message::Hover(h) => self.hover = h,
            Message::MouseMoved => {
                if self.pressed.is_some() {
                    self.dragging = true;
                }
            }
            Message::MouseReleased => {
                if let (Some(tab), true) = (self.pressed, self.dragging) {
                    if let Some((pane, zone)) = self.hover {
                        self.drop_tab(tab, pane, zone);
                    }
                }
                self.pressed = None;
                self.dragging = false;
                self.hover = None;
            }
            Message::Names(r) => {
                if let Ok(n) = r {
                    self.shared.names = n;
                }
            }
            Message::Pokedex(id, m) => {
                if let Some(Tab { tool: Tool::Pokedex(t), .. }) = self.tabs.get_mut(&id) {
                    return t.update(m, &self.shared).map(move |m| Message::Pokedex(id, m));
                }
            }
            Message::Catch(id, m) => {
                if let Some(Tab { tool: Tool::Catch(t), .. }) = self.tabs.get_mut(&id) {
                    return t.update(m, &self.shared).map(move |m| Message::Catch(id, m));
                }
            }
            Message::Team(id, m) => {
                if let Some(Tab { tool: Tool::Team(t), .. }) = self.tabs.get_mut(&id) {
                    let (task, changed) = t.update(m, &self.shared, &mut self.teams);
                    if changed {
                        self.mark_teams();
                    }
                    return task.map(move |m| Message::Team(id, m));
                }
            }
            Message::Games(id, m) => {
                if let Some(Tab { tool: Tool::Games(t), .. }) = self.tabs.get_mut(&id) {
                    let (task, changed) = t.update(m, &self.shared, &mut self.games);
                    if changed {
                        self.mark_games();
                    }
                    return task.map(move |m| Message::Games(id, m));
                }
            }
            Message::Paste => {
                if let Some(id) = self.games_tab() {
                    return self.update(Message::Games(id, games::Msg::Paste));
                }
            }
            Message::Dropped(p) => {
                if let Some(id) = self.games_tab() {
                    return self.update(Message::Games(id, games::Msg::Dropped(p)));
                }
            }
            Message::Tick => {
                if (self.teams_dirty || self.games_dirty) && self.last_change.elapsed() > Duration::from_millis(1000) {
                    self.flush();
                }
                if self.upload_pending
                    && !self.uploading
                    && !self.teams_dirty
                    && !self.games_dirty
                    && self.last_change.elapsed() > Duration::from_secs(3)
                {
                    if let Some(cfg) = self.r2() {
                        self.upload_pending = false;
                        self.uploading = true;
                        self.sync_status = "Uploading…".into();
                        return Task::perform(sync::upload_all(cfg), Message::Uploaded);
                    }
                    self.upload_pending = false;
                }
            }
            Message::Uploaded(r) => {
                self.uploading = false;
                self.sync_status = match r {
                    Ok(t) => format!("☁ Synced {t}"),
                    Err(e) => format!("☁ Sync failed: {e}"),
                };
            }
            Message::LoadCloud => {
                if !self.confirm_load {
                    self.confirm_load = true;
                } else {
                    self.confirm_load = false;
                    match self.r2() {
                        Some(cfg) => {
                            self.flush();
                            self.sync_status = "Downloading…".into();
                            return Task::perform(sync::download_all(cfg), Message::CloudLoaded);
                        }
                        None => {
                            self.cloud_open = true;
                            self.cloud_msg = "Add your Cloudflare R2 details first.".into();
                        }
                    }
                }
            }
            Message::CloudLoaded(r) => match r {
                Ok(n) => {
                    self.teams = storage::load_teams();
                    self.games = storage::load_games();
                    self.upload_pending = false;
                    self.sync_status = format!("☁ Loaded {n} files");
                    for t in self.tabs.values_mut() {
                        if let Tool::Games(g) = &mut t.tool {
                            g.reset_if_missing(&self.games);
                        }
                    }
                }
                Err(e) => self.sync_status = format!("☁ Load failed: {e}"),
            },
            Message::CloudDialog(open) => {
                self.cloud_open = open;
                self.cloud_msg.clear();
                if open {
                    self.cloud_form = self.config.r2.clone().unwrap_or_default();
                }
            }
            Message::CloudField(f, v) => match f {
                CloudField::Account => self.cloud_form.account_id = v,
                CloudField::Access => self.cloud_form.access_key = v,
                CloudField::Secret => self.cloud_form.secret_key = v,
                CloudField::Bucket => self.cloud_form.bucket = v,
            },
            Message::CloudTest => {
                if !self.cloud_form.is_complete() {
                    self.cloud_msg = "Fill in every field first.".into();
                } else {
                    self.cloud_msg = "Testing…".into();
                    return Task::perform(sync::test_connection(self.cloud_form.clone()), Message::CloudTested);
                }
            }
            Message::CloudTested(r) => {
                self.cloud_msg = match r {
                    Ok(()) => "Connection OK ✔".into(),
                    Err(e) => format!("Connection failed: {e}"),
                }
            }
            Message::CloudSave => {
                if !self.cloud_form.is_complete() {
                    self.cloud_msg = "Fill in every field first.".into();
                } else {
                    self.config.r2 = Some(self.cloud_form.clone());
                    self.save_config();
                    self.cloud_open = false;
                    self.upload_pending = true;
                    self.last_change = Instant::now() - Duration::from_secs(3);
                    self.sync_status = "☁ Cloud connected".into();
                }
            }
            Message::CloudRemove => {
                self.config.r2 = None;
                self.cloud_form = R2Config::default();
                self.save_config();
                self.cloud_open = false;
                self.sync_status = String::new();
            }
            Message::CloseRequested => {
                self.flush();
                return iced::exit();
            }
        }
        Task::none()
    }

    // ------------------------------------------------------ subscription

    pub fn subscription(&self) -> Subscription<Message> {
        fn on_event(e: event::Event, status: event::Status, _: window::Id) -> Option<Message> {
            match e {
                event::Event::Mouse(mouse::Event::CursorMoved { .. }) => Some(Message::MouseMoved),
                event::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Message::MouseReleased),
                event::Event::Window(window::Event::FileDropped(p)) => Some(Message::Dropped(p)),
                event::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                    if status == event::Status::Ignored
                        && modifiers.command()
                        && key.as_ref() == keyboard::Key::Character("v") =>
                {
                    Some(Message::Paste)
                }
                _ => None,
            }
        }
        Subscription::batch([
            event::listen_with(on_event),
            iced::time::every(Duration::from_millis(500)).map(|_| Message::Tick),
            window::close_requests().map(|_| Message::CloseRequested),
        ])
    }

    // ----------------------------------------------------------- view

    pub fn view(&self) -> Element<'_, Message> {
        let th = self.config.theme;
        let mut body = row![].spacing(0);
        if self.config.sidebar_visible {
            body = body.push(self.sidebar());
        }
        let panes = PaneGrid::new(&self.panes, |pane, group, _| {
            pane_grid::Content::new(self.group_view(pane, group)).style(move |_| th.panel())
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .spacing(6)
        .on_click(Message::PaneClicked)
        .on_resize(8, Message::PaneResized);
        body = body.push(container(panes).padding(6).width(Length::Fill).height(Length::Fill));

        let base = container(column![self.topbar(), body]).width(Length::Fill).height(Length::Fill).style(move |_| th.root());
        if self.cloud_open {
            stack![base, self.cloud_modal()].into()
        } else {
            base.into()
        }
    }

    fn topbar(&self) -> Element<'_, Message> {
        let th = self.config.theme;
        let cloud_label = if self.r2().is_some() { "☁ Cloud" } else { "☁ Add cloud" };
        container(
            row![
                btn(th, "☰", Some(Message::ToggleSidebar)),
                text("Pokutil").size(20),
                Space::new().width(Length::Fill),
                muted(th, self.sync_status.clone()),
                btn(
                    th,
                    if self.confirm_load { "Overwrite local data? Click again" } else { "⬇ Load from cloud" },
                    Some(Message::LoadCloud)
                ),
                btn(th, cloud_label, Some(Message::CloudDialog(true))),
                pick(th, AppTheme::ALL.iter().map(|t| t.to_string()).collect(), Some(th.to_string()), |s| {
                    Message::SetTheme(AppTheme::ALL.into_iter().find(|t| t.to_string() == s).unwrap_or_default())
                }),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .width(Length::Fill)
        .style(move |_| th.bar())
        .into()
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let th = self.config.theme;
        let mut col = column![muted(th, "TOOLS")].spacing(6);
        for k in ToolKind::ALL {
            col = col.push(
                iced::widget::button(text(format!("{}  {}", k.icon(), k.title())).size(15))
                    .width(Length::Fill)
                    .padding([9, 12])
                    .style(move |_, s| th.button(s, false))
                    .on_press(Message::OpenTool(k)),
            );
        }
        col = col.push(Space::new().height(Length::Fill));
        col = col.push(muted(th, "Drag a tab to a pane edge to split the screen."));
        container(col).padding(12).width(200).height(Length::Fill).style(move |_| th.bar()).into()
    }

    fn group_view<'a>(&'a self, pane: pane_grid::Pane, group: &'a Group) -> Element<'a, Message> {
        let th = self.config.theme;
        let strip = row(group.tabs.iter().filter_map(|id| {
            let tab = self.tabs.get(id)?;
            let active = group.active == Some(*id);
            let id = *id;
            Some(
                mouse_area(
                    container(
                        row![
                            text(format!("{} {}", tab.kind.icon(), tab.kind.title())).size(13),
                            iced::widget::button(text("×").size(14))
                                .padding([0, 5])
                                .style(move |_, s| th.button(s, false))
                                .on_press(Message::CloseTab(id)),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([5, 10])
                    .style(move |_| if active { th.card() } else { th.panel() }),
                )
                .on_press(Message::TabPressed(pane, id))
                .into(),
            )
        }))
        .spacing(4);
        let strip = container(scrollable(strip).direction(scrollable::Direction::Horizontal(Default::default())))
            .padding([4, 6])
            .width(Length::Fill)
            .style(move |_| th.bar());

        let content: Element<Message> = match group.active.and_then(|id| self.tabs.get(&id).map(|t| (id, t))) {
            Some((id, tab)) => match &tab.tool {
                Tool::Pokedex(t) => t.view(&self.shared).map(move |m| Message::Pokedex(id, m)),
                Tool::Team(t) => t.view(&self.shared, &self.teams).map(move |m| Message::Team(id, m)),
                Tool::Catch(t) => t.view(&self.shared).map(move |m| Message::Catch(id, m)),
                Tool::Games(t) => t.view(&self.shared, &self.games).map(move |m| Message::Games(id, m)),
            },
            None => container(muted(th, "Open a tool from the sidebar")).center(Length::Fill).into(),
        };

        let body: Element<Message> = if self.dragging && self.pressed.is_some() {
            stack![content, self.drop_overlay(pane)].into()
        } else {
            content
        };
        column![strip, body].into()
    }

    fn drop_overlay(&self, pane: pane_grid::Pane) -> Element<'_, Message> {
        let th = self.config.theme;
        let zone = |z: Zone, label: &'static str| -> Element<Message> {
            let hot = self.hover == Some((pane, z));
            mouse_area(
                container(text(label).size(13))
                    .center(Length::Fill)
                    .style(move |_| th.drop_zone(hot)),
            )
            .on_enter(Message::Hover(Some((pane, z))))
            .on_exit(Message::Hover(None))
            .into()
        };
        container(
            column![
                container(zone(Zone::Top, "Split top")).height(Length::FillPortion(2)).padding(3),
                row![
                    container(zone(Zone::Left, "Split left")).width(Length::FillPortion(2)).padding(3),
                    container(zone(Zone::Center, "Move here")).width(Length::FillPortion(4)).padding(3),
                    container(zone(Zone::Right, "Split right")).width(Length::FillPortion(2)).padding(3),
                ]
                .height(Length::FillPortion(5)),
                container(zone(Zone::Bottom, "Split bottom")).height(Length::FillPortion(2)).padding(3),
            ],
        )
        .into()
    }

    fn cloud_modal(&self) -> Element<'_, Message> {
        let th = self.config.theme;
        let f = &self.cloud_form;
        let field = |label: &'static str, ph: &'static str, v: &str, which: CloudField, secret: bool| {
            field_row(
                label,
                th,
                text_input(ph, v)
                    .on_input(move |s| Message::CloudField(which, s))
                    .secure(secret)
                    .padding(7)
                    .size(14)
                    .width(320)
                    .style(move |_, s| th.input(s)),
            )
        };
        let form = column![
            heading("Cloudflare R2 storage"),
            muted(th, "Credentials are stored locally in ~/.local/share/pokutil/config.json. Teams, games and images upload automatically after you edit them."),
            field("Account ID", "Cloudflare account ID", &f.account_id, CloudField::Account, false),
            field("Access key", "R2 API token access key ID", &f.access_key, CloudField::Access, false),
            field("Secret key", "R2 API token secret", &f.secret_key, CloudField::Secret, true),
            field("Bucket", "bucket name", &f.bucket, CloudField::Bucket, false),
            text(self.cloud_msg.clone()).size(13).color(th.accent()),
            row![
                btn(th, "Test connection", Some(Message::CloudTest)),
                btn(th, "Save", Some(Message::CloudSave)),
                btn(th, "Remove cloud", self.config.r2.as_ref().map(|_| Message::CloudRemove)),
                btn(th, "Close", Some(Message::CloudDialog(false))),
            ]
            .spacing(8),
        ]
        .spacing(10);
        opaque(
            container(container(form).padding(18).width(520).style(move |_| th.root()))
                .center(Length::Fill)
                .style(move |_| th.modal_backdrop()),
        )
    }
}
