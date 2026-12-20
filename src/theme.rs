//! Gradient themes with translucent widgets.

use iced::gradient::Linear;
use iced::widget::{button, container, pick_list, text_input};
use iced::{border, Background, Border, Color, Gradient, Radians, Shadow, Theme};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AppTheme {
    #[default]
    Blue,
    Red,
    Yellow,
    Green,
    Dark,
    Light,
}

impl AppTheme {
    pub const ALL: [AppTheme; 6] =
        [AppTheme::Blue, AppTheme::Red, AppTheme::Yellow, AppTheme::Green, AppTheme::Dark, AppTheme::Light];
}

impl std::fmt::Display for AppTheme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            AppTheme::Blue => "Blue",
            AppTheme::Red => "Red",
            AppTheme::Yellow => "Yellow",
            AppTheme::Green => "Green",
            AppTheme::Dark => "Dark",
            AppTheme::Light => "Light",
        })
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb8(r, g, b)
}

impl AppTheme {
    /// (gradient start, gradient end)
    fn gradient_colors(self) -> (Color, Color) {
        match self {
            AppTheme::Blue => (rgb(0x3b, 0x8c, 0xf0), rgb(0x0a, 0x1e, 0x4a)),
            AppTheme::Red => (rgb(0xe8, 0x4a, 0x4a), rgb(0x4a, 0x0a, 0x0e)),
            AppTheme::Yellow => (rgb(0xf5, 0xc8, 0x2e), rgb(0x4d, 0x3a, 0x04)),
            AppTheme::Green => (rgb(0x3c, 0xc0, 0x6a), rgb(0x07, 0x33, 0x1a)),
            AppTheme::Dark => (rgb(0x2a, 0x2a, 0x32), rgb(0x0a, 0x0a, 0x0e)),
            AppTheme::Light => (rgb(0xff, 0xff, 0xff), rgb(0xd6, 0xdc, 0xe8)),
        }
    }

    pub fn is_light(self) -> bool {
        matches!(self, AppTheme::Light)
    }

    pub fn text(self) -> Color {
        if self.is_light() {
            rgb(0x1a, 0x1d, 0x26)
        } else {
            Color::WHITE
        }
    }

    pub fn muted(self) -> Color {
        Color { a: 0.65, ..self.text() }
    }

    /// Overlay tint used for translucent surfaces.
    fn tint(self, alpha: f32) -> Color {
        if self.is_light() {
            Color::from_rgba8(0, 0, 0, alpha)
        } else {
            Color::from_rgba8(255, 255, 255, alpha)
        }
    }

    pub fn accent(self) -> Color {
        match self {
            AppTheme::Blue => rgb(0x7f, 0xc0, 0xff),
            AppTheme::Red => rgb(0xff, 0x9a, 0x9a),
            AppTheme::Yellow => rgb(0xff, 0xe0, 0x66),
            AppTheme::Green => rgb(0x8e, 0xf0, 0xaa),
            AppTheme::Dark => rgb(0xa0, 0xa8, 0xff),
            AppTheme::Light => rgb(0x2f, 0x6f, 0xe0),
        }
    }

    pub fn iced_theme(self) -> Theme {
        let (_, b) = self.gradient_colors();
        Theme::custom(
            format!("Pokutil {self}"),
            iced::theme::Palette {
                background: b,
                text: self.text(),
                primary: self.accent(),
                success: rgb(0x4c, 0xc2, 0x6b),
                warning: rgb(0xf0, 0xb4, 0x29),
                danger: rgb(0xe5, 0x53, 0x4b),
            },
        )
    }

    pub fn background(self) -> Background {
        let (a, b) = self.gradient_colors();
        Background::Gradient(Gradient::Linear(
            Linear::new(Radians(std::f32::consts::PI * 0.75)).add_stop(0.0, a).add_stop(1.0, b),
        ))
    }

    // ------------------------------------------------------------ styles

    pub fn root(self) -> container::Style {
        container::Style {
            background: Some(self.background()),
            text_color: Some(self.text()),
            ..Default::default()
        }
    }

    pub fn panel(self) -> container::Style {
        container::Style {
            background: Some(Background::Color(self.tint(0.08))),
            text_color: Some(self.text()),
            border: Border { color: self.tint(0.16), width: 1.0, radius: 10.0.into() },
            ..Default::default()
        }
    }

    pub fn card(self) -> container::Style {
        container::Style {
            background: Some(Background::Color(self.tint(0.12))),
            text_color: Some(self.text()),
            border: Border { color: self.tint(0.2), width: 1.0, radius: 10.0.into() },
            ..Default::default()
        }
    }

    pub fn bar(self) -> container::Style {
        container::Style {
            background: Some(Background::Color(if self.is_light() {
                Color::from_rgba8(0, 0, 0, 0.06)
            } else {
                Color::from_rgba8(0, 0, 0, 0.28)
            })),
            text_color: Some(self.text()),
            ..Default::default()
        }
    }

    pub fn chip(self, color: Color) -> container::Style {
        container::Style {
            background: Some(Background::Color(color)),
            text_color: Some(Color::WHITE),
            border: border::rounded(6),
            ..Default::default()
        }
    }

    pub fn drop_zone(self, hot: bool) -> container::Style {
        container::Style {
            background: Some(Background::Color(if hot {
                Color { a: 0.45, ..self.accent() }
            } else {
                Color { a: 0.07, ..self.accent() }
            })),
            border: Border { color: Color { a: if hot { 0.9 } else { 0.25 }, ..self.accent() }, width: 1.0, radius: 6.0.into() },
            ..Default::default()
        }
    }

    pub fn tooltip(self) -> container::Style {
        container::Style {
            background: Some(Background::Color(if self.is_light() { rgb(0xf4, 0xf6, 0xfb) } else { rgb(0x16, 0x18, 0x22) })),
            text_color: Some(self.text()),
            border: Border { color: self.accent(), width: 1.0, radius: 8.0.into() },
            ..Default::default()
        }
    }

    pub fn modal_backdrop(self) -> container::Style {
        container::Style { background: Some(Background::Color(Color::from_rgba8(0, 0, 0, 0.55))), ..Default::default() }
    }

    pub fn button(self, status: button::Status, selected: bool) -> button::Style {
        let alpha = match (status, selected) {
            (button::Status::Pressed, _) => 0.34,
            (button::Status::Hovered, _) => 0.24,
            (_, true) => 0.28,
            (button::Status::Disabled, _) => 0.05,
            _ => 0.13,
        };
        let text = if matches!(status, button::Status::Disabled) { self.muted() } else { self.text() };
        button::Style {
            background: Some(Background::Color(self.tint(alpha))),
            text_color: text,
            border: Border {
                color: if selected { self.accent() } else { self.tint(0.22) },
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }

    pub fn input(self, status: text_input::Status) -> text_input::Style {
        let focused = matches!(status, text_input::Status::Focused { .. });
        text_input::Style {
            background: Background::Color(self.tint(0.1)),
            border: Border {
                color: if focused { self.accent() } else { self.tint(0.25) },
                width: 1.0,
                radius: 8.0.into(),
            },
            icon: self.muted(),
            placeholder: self.muted(),
            value: self.text(),
            selection: Color { a: 0.4, ..self.accent() },
        }
    }

    pub fn pick(self, status: pick_list::Status) -> pick_list::Style {
        let hovered = !matches!(status, pick_list::Status::Active);
        pick_list::Style {
            text_color: self.text(),
            placeholder_color: self.muted(),
            handle_color: self.text(),
            background: Background::Color(self.tint(if hovered { 0.2 } else { 0.12 })),
            border: Border { color: self.tint(0.25), width: 1.0, radius: 8.0.into() },
        }
    }
}

/// Colours for the 18 Pokémon types.
pub fn type_color(t: &str) -> Color {
    match t.to_ascii_lowercase().as_str() {
        "normal" => rgb(0x9a, 0x9a, 0x7a),
        "fire" => rgb(0xe8, 0x6a, 0x2a),
        "water" => rgb(0x3f, 0x7c, 0xe8),
        "electric" => rgb(0xd9, 0xaa, 0x10),
        "grass" => rgb(0x4c, 0xa8, 0x3a),
        "ice" => rgb(0x5f, 0xc0, 0xc0),
        "fighting" => rgb(0xb0, 0x30, 0x28),
        "poison" => rgb(0x96, 0x3a, 0x96),
        "ground" => rgb(0xc0, 0x9a, 0x40),
        "flying" => rgb(0x8a, 0x78, 0xe0),
        "psychic" => rgb(0xe8, 0x48, 0x80),
        "bug" => rgb(0x8a, 0xa0, 0x18),
        "rock" => rgb(0x9a, 0x84, 0x28),
        "ghost" => rgb(0x65, 0x4e, 0x90),
        "dragon" => rgb(0x5a, 0x2c, 0xe8),
        "dark" => rgb(0x5a, 0x46, 0x3a),
        "steel" => rgb(0x80, 0x80, 0xa0),
        "fairy" => rgb(0xe8, 0x80, 0xa8),
        _ => rgb(0x66, 0x66, 0x66),
    }
}
