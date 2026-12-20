pub mod catch;
pub mod natures;
pub mod stats;
pub mod types;

/// "close-combat" -> "Close Combat"
pub fn pretty(s: &str) -> String {
    s.split(['-', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "Close Combat" -> "close-combat" (PokeAPI style)
pub fn slug(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' | '_' => Some('-'),
            c if c.is_alphanumeric() || c == '-' => Some(c),
            _ => None,
        })
        .collect()
}

/// Strips everything except alphanumerics, for fuzzy name matching.
pub fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

pub fn gen_roman(g: u8) -> &'static str {
    ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"].get(g as usize - 1).copied().unwrap_or("?")
}

pub fn gen_from_name(n: &str) -> u8 {
    match n.trim_start_matches("generation-") {
        "i" => 1,
        "ii" => 2,
        "iii" => 3,
        "iv" => 4,
        "v" => 5,
        "vi" => 6,
        "vii" => 7,
        "viii" => 8,
        "ix" => 9,
        _ => 9,
    }
}

pub fn version_group_gen(vg: &str) -> u8 {
    match vg {
        "red-blue" | "yellow" | "red-green-japan" | "blue-japan" => 1,
        "gold-silver" | "crystal" => 2,
        "ruby-sapphire" | "emerald" | "firered-leafgreen" | "colosseum" | "xd" => 3,
        "diamond-pearl" | "platinum" | "heartgold-soulsilver" => 4,
        "black-white" | "black-2-white-2" => 5,
        "x-y" | "omega-ruby-alpha-sapphire" => 6,
        "sun-moon" | "ultra-sun-ultra-moon" | "lets-go-pikachu-lets-go-eevee" => 7,
        "sword-shield" | "the-isle-of-armor" | "the-crown-tundra" | "brilliant-diamond-and-shining-pearl"
        | "legends-arceus" => 8,
        _ => 9,
    }
}
