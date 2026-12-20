//! Serializable application data: config, teams and games.

use crate::theme::AppTheme;
use serde::{Deserialize, Serialize};

pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

// ---------------------------------------------------------------- config

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct R2Config {
    pub account_id: String,
    pub access_key: String,
    pub secret_key: String,
    pub bucket: String,
}

impl R2Config {
    pub fn is_complete(&self) -> bool {
        !self.account_id.trim().is_empty()
            && !self.access_key.trim().is_empty()
            && !self.secret_key.trim().is_empty()
            && !self.bucket.trim().is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: AppTheme,
    pub sidebar_visible: bool,
    pub r2: Option<R2Config>,
}

impl Default for Config {
    fn default() -> Self {
        Self { theme: AppTheme::Blue, sidebar_visible: true, r2: None }
    }
}

// ----------------------------------------------------------------- teams

pub const STAT_NAMES: [&str; 6] = ["HP", "Atk", "Def", "SpA", "SpD", "Spe"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Member {
    pub species: String,
    pub nickname: String,
    pub level: u8,
    pub ability: String,
    pub nature: String,
    pub item: String,
    pub moves: [String; 4],
    pub evs: [u16; 6],
    pub ivs: [u8; 6],
    pub tera: String,
}

impl Default for Member {
    fn default() -> Self {
        Self {
            species: String::new(),
            nickname: String::new(),
            level: 50,
            ability: String::new(),
            nature: "Hardy".into(),
            item: String::new(),
            moves: Default::default(),
            evs: [0; 6],
            ivs: [31; 6],
            tera: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Team {
    pub id: String,
    pub name: String,
    pub generation: u8,
    pub members: Vec<Member>,
}

impl Default for Team {
    fn default() -> Self {
        Self { id: new_id(), name: "New team".into(), generation: 9, members: vec![] }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Teams {
    pub teams: Vec<Team>,
}

// ----------------------------------------------------------------- games

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldKind {
    Text,
    LongText,
    Number,
    Checkbox,
    Date,
    Url,
    Image,
    Pokemon,
    PokemonTeam,
    Types,
    Tags,
    Select,
    Rating,
    Color,
    Section,
}

impl FieldKind {
    pub const ALL: [FieldKind; 15] = [
        FieldKind::Text,
        FieldKind::LongText,
        FieldKind::Number,
        FieldKind::Checkbox,
        FieldKind::Date,
        FieldKind::Url,
        FieldKind::Image,
        FieldKind::Pokemon,
        FieldKind::PokemonTeam,
        FieldKind::Types,
        FieldKind::Tags,
        FieldKind::Select,
        FieldKind::Rating,
        FieldKind::Color,
        FieldKind::Section,
    ];
}

impl std::fmt::Display for FieldKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            FieldKind::Text => "Text",
            FieldKind::LongText => "Long text",
            FieldKind::Number => "Number",
            FieldKind::Checkbox => "Checkbox",
            FieldKind::Date => "Date",
            FieldKind::Url => "Link (URL)",
            FieldKind::Image => "Image",
            FieldKind::Pokemon => "Pokémon",
            FieldKind::PokemonTeam => "Pokémon team",
            FieldKind::Types => "Types",
            FieldKind::Tags => "Tags",
            FieldKind::Select => "Select (options)",
            FieldKind::Rating => "Rating (1-5)",
            FieldKind::Color => "Color",
            FieldKind::Section => "Section (nested fields)",
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Field {
    pub id: String,
    pub name: String,
    pub kind: FieldKind,
    /// Main value. Meaning depends on kind: text, number text, "true"/"false",
    /// date text, URL, image file name, species, comma separated lists, option,
    /// rating digit or a hex colour.
    pub value: String,
    /// Select options, comma separated.
    pub options: String,
    /// Nested fields (only used by `FieldKind::Section`).
    pub children: Vec<Field>,
}

impl Default for Field {
    fn default() -> Self {
        Self { id: new_id(), name: "Field".into(), kind: FieldKind::Text, value: String::new(), options: String::new(), children: vec![] }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Block {
    pub id: String,
    pub title: String,
    pub thumbnail: Option<String>,
    pub fields: Vec<Field>,
    pub collapsed: bool,
}

impl Default for Block {
    fn default() -> Self {
        Self { id: new_id(), title: "New block".into(), thumbnail: None, fields: vec![], collapsed: false }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Section {
    pub id: String,
    pub name: String,
    pub blocks: Vec<Block>,
}

impl Default for Section {
    fn default() -> Self {
        Self { id: new_id(), name: "New section".into(), blocks: vec![] }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DexStatus {
    #[default]
    Unseen,
    Seen,
    Caught,
    Shiny,
}

impl DexStatus {
    pub const ALL: [DexStatus; 4] = [DexStatus::Unseen, DexStatus::Seen, DexStatus::Caught, DexStatus::Shiny];
    pub fn next(self) -> DexStatus {
        match self {
            DexStatus::Unseen => DexStatus::Seen,
            DexStatus::Seen => DexStatus::Caught,
            DexStatus::Caught => DexStatus::Shiny,
            DexStatus::Shiny => DexStatus::Unseen,
        }
    }
}

impl std::fmt::Display for DexStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            DexStatus::Unseen => "Not seen",
            DexStatus::Seen => "Seen",
            DexStatus::Caught => "Caught",
            DexStatus::Shiny => "Shiny",
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DexEntry {
    pub id: String,
    /// PokeAPI species name for official entries, display name for custom.
    pub name: String,
    pub number: Option<u32>,
    pub custom: bool,
    pub types: Vec<String>,
    /// Image file name in the images directory (custom entries).
    pub sprite: Option<String>,
    pub status: DexStatus,
    pub note: String,
}

impl Default for DexEntry {
    fn default() -> Self {
        Self {
            id: new_id(),
            name: String::new(),
            number: None,
            custom: false,
            types: vec![],
            sprite: None,
            status: DexStatus::Unseen,
            note: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Game {
    pub id: String,
    pub title: String,
    pub description: String,
    pub thumbnail: Option<String>,
    pub sections: Vec<Section>,
    pub dex: Vec<DexEntry>,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            id: new_id(),
            title: String::new(),
            description: String::new(),
            thumbnail: None,
            sections: vec![],
            dex: vec![],
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub games: Vec<Game>,
}
