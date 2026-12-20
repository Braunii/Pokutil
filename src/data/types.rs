//! Type chart per generation.

pub const TYPES: [&str; 18] = [
    "normal", "fire", "water", "electric", "grass", "ice", "fighting", "poison", "ground", "flying", "psychic",
    "bug", "rock", "ghost", "dragon", "dark", "steel", "fairy",
];

fn idx(t: &str) -> Option<usize> {
    TYPES.iter().position(|x| *x == t)
}

/// Whether a type exists in the generation.
pub fn exists(t: &str, gen: u8) -> bool {
    match t {
        "dark" | "steel" => gen >= 2,
        "fairy" => gen >= 6,
        _ => idx(t).is_some(),
    }
}

pub fn types_for_gen(gen: u8) -> Vec<&'static str> {
    TYPES.iter().copied().filter(|t| exists(t, gen)).collect()
}

/// Damage multiplier of an attacking type against a single defending type.
pub fn effectiveness(atk: &str, def: &str, gen: u8) -> f32 {
    if !exists(atk, gen) || !exists(def, gen) {
        return 1.0;
    }
    // Super effective (x2) lists, no-effect lists and not-very-effective lists.
    let (se, nve, immune): (&[&str], &[&str], &[&str]) = match atk {
        "normal" => (&[], &["rock", "steel"], &["ghost"]),
        "fire" => (&["grass", "ice", "bug", "steel"], &["fire", "water", "rock", "dragon"], &[]),
        "water" => (&["fire", "ground", "rock"], &["water", "grass", "dragon"], &[]),
        "electric" => (&["water", "flying"], &["electric", "grass", "dragon"], &["ground"]),
        "grass" => (
            &["water", "ground", "rock"],
            &["fire", "grass", "poison", "flying", "bug", "dragon", "steel"],
            &[],
        ),
        "ice" => (&["grass", "ground", "flying", "dragon"], &["fire", "water", "ice", "steel"], &[]),
        "fighting" => (
            &["normal", "ice", "rock", "dark", "steel"],
            &["poison", "flying", "psychic", "bug", "fairy"],
            &["ghost"],
        ),
        "poison" => (&["grass", "fairy"], &["poison", "ground", "rock", "ghost"], &["steel"]),
        "ground" => (
            &["fire", "electric", "poison", "rock", "steel"],
            &["grass", "bug"],
            &["flying"],
        ),
        "flying" => (&["grass", "fighting", "bug"], &["electric", "rock", "steel"], &[]),
        "psychic" => (&["fighting", "poison"], &["psychic", "steel"], &["dark"]),
        "bug" => (
            &["grass", "psychic", "dark"],
            &["fire", "fighting", "poison", "flying", "ghost", "steel", "fairy"],
            &[],
        ),
        "rock" => (&["fire", "ice", "flying", "bug"], &["fighting", "ground", "steel"], &[]),
        "ghost" => (&["psychic", "ghost"], &["dark"], &["normal"]),
        "dragon" => (&["dragon"], &["steel"], &["fairy"]),
        "dark" => (&["psychic", "ghost"], &["fighting", "dark", "fairy"], &[]),
        "steel" => (&["ice", "rock", "fairy"], &["fire", "water", "electric", "steel"], &[]),
        "fairy" => (&["fighting", "dragon", "dark"], &["fire", "poison", "steel"], &[]),
        _ => (&[], &[], &[]),
    };
    let mut se: Vec<&str> = se.to_vec();
    let mut nve: Vec<&str> = nve.to_vec();

    // Era-specific differences.
    if gen == 1 {
        // Ghost does nothing to Psychic (bug), Poison/Bug interactions differ, Ice is neutral on Fire.
        match atk {
            "ghost" => {
                se.retain(|t| *t != "psychic");
                if def == "psychic" {
                    return 0.0;
                }
            }
            "poison" => se.retain(|t| *t != "fairy"),
            "bug" => {
                if def == "poison" {
                    return 2.0;
                }
                nve.retain(|t| *t != "poison");
            }
            "poison_" => {}
            "ice" => nve.retain(|t| *t != "fire"),
            _ => {}
        }
        if atk == "ice" && def == "fire" {
            return 1.0;
        }
        if atk == "fire" && def == "ice" {
            return 2.0;
        }
    }
    if gen <= 5 && def == "steel" && (atk == "ghost" || atk == "dark") {
        return 0.5;
    }
    if immune.contains(&def) {
        // Gen I ghost->psychic handled above; ghost immune only to normal.
        return 0.0;
    }
    if se.contains(&def) {
        2.0
    } else if nve.contains(&def) {
        0.5
    } else {
        1.0
    }
}

/// Multiplier of an attacking type against a (dual) typed defender.
pub fn against(atk: &str, defender: &[String], gen: u8) -> f32 {
    defender.iter().map(|d| effectiveness(atk, d, gen)).product()
}

/// All attacking types and the multiplier against the defender.
pub fn defensive_multipliers(defender: &[String], gen: u8) -> Vec<(&'static str, f32)> {
    types_for_gen(gen).into_iter().map(|a| (a, against(a, defender, gen))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn gen1_ghost_psychic_is_immune() {
        assert_eq!(effectiveness("ghost", "psychic", 1), 0.0);
        assert_eq!(effectiveness("ghost", "psychic", 2), 2.0);
    }

    #[test]
    fn fairy_only_from_gen6() {
        assert!(!exists("fairy", 5));
        assert!(exists("fairy", 6));
        assert_eq!(effectiveness("dragon", "fairy", 6), 0.0);
        assert_eq!(effectiveness("dragon", "fairy", 5), 1.0);
    }

    #[test]
    fn dual_types() {
        assert_eq!(against("ice", &v(&["dragon", "flying"]), 9), 4.0);
        assert_eq!(against("ground", &v(&["steel", "flying"]), 9), 0.0);
        assert_eq!(against("fire", &v(&["bug", "steel"]), 9), 4.0);
    }

    #[test]
    fn steel_resists_ghost_dark_before_gen6() {
        assert_eq!(effectiveness("ghost", "steel", 5), 0.5);
        assert_eq!(effectiveness("ghost", "steel", 6), 1.0);
    }
}
