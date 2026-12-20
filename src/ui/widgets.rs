//! Reusable styled widgets.

use crate::api::SpeciesName;
use crate::data::pretty;
use crate::storage;
use crate::theme::{type_color, AppTheme};
use iced::widget::image::Handle;
use iced::widget::{button, column, container, image, pick_list, row, text, text_input, Button, Column, Space};
use iced::{Alignment, Element, Length, Task};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// App-wide data passed to every tool.
#[derive(Clone)]
pub struct Shared {
    pub th: AppTheme,
    pub names: Arc<Vec<SpeciesName>>,
}

pub fn sprite_url(id: u32) -> String {
    format!("https://raw.githubusercontent.com/PokeAPI/sprites/master/sprites/pokemon/{id}.png")
}

/// Per-tool sprite cache keyed by dex number.
#[derive(Default)]
pub struct Sprites {
    map: HashMap<u32, Handle>,
    pending: HashSet<u32>,
}

impl Sprites {
    pub fn get(&self, id: u32) -> Option<&Handle> {
        self.map.get(&id)
    }
    pub fn insert(&mut self, id: u32, h: Option<Handle>) {
        self.pending.remove(&id);
        if let Some(h) = h {
            self.map.insert(id, h);
        }
    }
    pub fn request<M: Send + 'static>(&mut self, id: u32, f: fn(u32, Option<Handle>) -> M) -> Task<M> {
        if id == 0 || self.map.contains_key(&id) || !self.pending.insert(id) {
            return Task::none();
        }
        Task::perform(crate::api::fetch_sprite(sprite_url(id)), move |r| f(id, r.ok()))
    }
}

pub fn species_id(names: &[SpeciesName], species: &str) -> u32 {
    let s = crate::data::slug(species);
    names.iter().find(|n| n.name == s).map(|n| n.id).unwrap_or(0)
}

pub fn btn<'a, M: Clone + 'a>(th: AppTheme, label: impl Into<String>, on: Option<M>) -> Button<'a, M> {
    let b = button(text(label.into()).size(14)).padding([6, 12]).style(move |_, s| th.button(s, false));
    match on {
        Some(m) => b.on_press(m),
        None => b,
    }
}

pub fn btn_sel<'a, M: Clone + 'a>(th: AppTheme, label: impl Into<String>, selected: bool, on: M) -> Button<'a, M> {
    button(text(label.into()).size(14)).padding([6, 12]).on_press(on).style(move |_, s| th.button(s, selected))
}

pub fn input<'a, M: Clone + 'a>(
    th: AppTheme,
    placeholder: &str,
    value: &str,
    on: impl Fn(String) -> M + 'a,
) -> iced::widget::TextInput<'a, M> {
    text_input(placeholder, value).on_input(on).padding(7).size(14).style(move |_, s| th.input(s))
}

pub fn card<'a, M: 'a>(th: AppTheme, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content).padding(12).width(Length::Fill).style(move |_| th.card()).into()
}

pub fn panel<'a, M: 'a>(th: AppTheme, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content).padding(10).width(Length::Fill).style(move |_| th.panel()).into()
}

pub fn heading<'a>(s: impl Into<String>) -> iced::widget::Text<'a> {
    text(s.into()).size(20)
}

pub fn muted<'a>(th: AppTheme, s: impl Into<String>) -> iced::widget::Text<'a> {
    text(s.into()).size(13).color(th.muted())
}

pub fn pick<'a, M: Clone + 'a>(
    th: AppTheme,
    options: Vec<String>,
    selected: Option<String>,
    on: impl Fn(String) -> M + 'a,
) -> Element<'a, M> {
    pick_list(options, selected, on)
        .padding(6)
        .text_size(14)
        .style(move |_, s| th.pick(s))
        .into()
}

pub fn type_chip<'a, M: 'a>(th: AppTheme, t: &str) -> Element<'a, M> {
    let c = type_color(t);
    container(text(pretty(t)).size(12).color(iced::Color::WHITE))
        .padding([2, 8])
        .style(move |_| th.chip(c))
        .into()
}

pub fn type_row<'a, M: 'a>(th: AppTheme, types: &[String]) -> Element<'a, M> {
    row(types.iter().map(|t| type_chip(th, t))).spacing(4).into()
}

pub fn stat_bar<'a, M: 'a>(th: AppTheme, label: &str, value: u32, max: u32) -> Element<'a, M> {
    let frac = (value as f32 / max as f32).clamp(0.02, 1.0);
    let color = if value >= 120 {
        iced::Color::from_rgb8(0x3c, 0xc0, 0x6a)
    } else if value >= 80 {
        iced::Color::from_rgb8(0xa0, 0xc8, 0x3a)
    } else if value >= 50 {
        iced::Color::from_rgb8(0xf0, 0xb4, 0x29)
    } else {
        iced::Color::from_rgb8(0xe5, 0x53, 0x4b)
    };
    row![
        text(label.to_string()).size(13).width(40),
        text(value.to_string()).size(13).width(36),
        container(
            container(Space::new().width(Length::Fill).height(8))
                .width(Length::FillPortion((frac * 1000.0) as u16))
                .style(move |_| th.chip(color)),
        )
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(iced::Color { a: 0.12, ..th.text() })),
            border: iced::border::rounded(4),
            ..Default::default()
        })
        .align_left(Length::Fill)
        .height(8),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

pub fn sprite<'a, M: 'a>(h: Option<&Handle>, size: f32) -> Element<'a, M> {
    match h {
        Some(h) => image(h.clone()).width(size).height(size).into(),
        None => Space::new().width(size).height(size).into(),
    }
}

/// Image stored in the images directory.
pub fn stored_image<'a, M: 'a>(name: &str, size: f32) -> Element<'a, M> {
    image(storage::image_path(name)).width(size).height(size).content_fit(iced::ContentFit::Cover).into()
}

/// Autocomplete dropdown shown beneath a search input.
pub fn suggestions<'a, M: Clone + 'a>(
    th: AppTheme,
    names: &[SpeciesName],
    query: &str,
    on_pick: impl Fn(String) -> M,
) -> Element<'a, M> {
    let list = crate::api::suggest(names, query, 6);
    if list.is_empty() || list.iter().any(|n| n == &crate::data::slug(query)) {
        return Space::new().into();
    }
    let col: Column<'a, M> = column(list.into_iter().map(|n| {
        button(text(pretty(&n)).size(13))
            .width(Length::Fill)
            .padding([4, 10])
            .style(move |_, s| th.button(s, false))
            .on_press(on_pick(n))
            .into()
    }))
    .spacing(2);
    panel(th, col)
}

pub fn field_row<'a, M: 'a>(label: &str, th: AppTheme, w: impl Into<Element<'a, M>>) -> Element<'a, M> {
    row![text(label.to_string()).size(13).color(th.muted()).width(90), w.into()]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}
