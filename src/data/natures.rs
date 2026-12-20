/// (name, raised stat index, lowered stat index) using order HP, Atk, Def, SpA, SpD, Spe.
pub const NATURES: [(&str, usize, usize); 25] = [
    ("Hardy", 1, 1),
    ("Lonely", 1, 2),
    ("Brave", 1, 5),
    ("Adamant", 1, 3),
    ("Naughty", 1, 4),
    ("Bold", 2, 1),
    ("Docile", 2, 2),
    ("Relaxed", 2, 5),
    ("Impish", 2, 3),
    ("Lax", 2, 4),
    ("Timid", 5, 1),
    ("Hasty", 5, 2),
    ("Serious", 5, 5),
    ("Jolly", 5, 3),
    ("Naive", 5, 4),
    ("Modest", 3, 1),
    ("Mild", 3, 2),
    ("Quiet", 3, 5),
    ("Bashful", 3, 3),
    ("Rash", 3, 4),
    ("Calm", 4, 1),
    ("Gentle", 4, 2),
    ("Sassy", 4, 5),
    ("Careful", 4, 3),
    ("Quirky", 4, 4),
];

pub fn names() -> Vec<String> {
    NATURES.iter().map(|n| n.0.to_string()).collect()
}

/// Multiplier (0.9 / 1.0 / 1.1) for a stat index.
pub fn multiplier(nature: &str, stat: usize) -> f32 {
    match NATURES.iter().find(|n| n.0.eq_ignore_ascii_case(nature)) {
        Some(&(_, up, down)) if up != down => {
            if stat == up {
                1.1
            } else if stat == down {
                0.9
            } else {
                1.0
            }
        }
        _ => 1.0,
    }
}

/// Short description such as "+Atk -SpA".
pub fn describe(nature: &str) -> String {
    let names = crate::model::STAT_NAMES;
    match NATURES.iter().find(|n| n.0.eq_ignore_ascii_case(nature)) {
        Some(&(_, up, down)) if up != down => format!("+{} −{}", names[up], names[down]),
        _ => "neutral".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jolly_boosts_speed() {
        assert_eq!(multiplier("Jolly", 5), 1.1);
        assert_eq!(multiplier("Jolly", 3), 0.9);
        assert_eq!(multiplier("Hardy", 1), 1.0);
        assert_eq!(NATURES.len(), 25);
    }
}
