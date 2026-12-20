use super::natures;

/// Computes a final stat. `stat` index: 0 HP, 1 Atk, 2 Def, 3 SpA, 4 SpD, 5 Spe.
/// Gen 1-2 use DVs (iv/2) and maximum Stat Exp, no natures.
pub fn calc(gen: u8, stat: usize, base: u32, iv: u32, ev: u32, level: u32, nature: &str) -> u32 {
    if gen <= 2 {
        let dv = iv / 2;
        let stat_exp_bonus = (ev.min(252) * 255 / 252).min(255); // EV slider maps onto Stat Exp range
        let se = (((stat_exp_bonus * 257) as f64).sqrt().ceil() as u32).min(255) / 4;
        let core = ((base + dv) * 2 + se) * level / 100;
        return if stat == 0 { core + level + 10 } else { core + 5 };
    }
    let core = (2 * base + iv + ev / 4) * level / 100;
    if stat == 0 {
        if base == 1 {
            return 1; // Shedinja
        }
        core + level + 10
    } else {
        ((core + 5) as f32 * natures::multiplier(nature, stat)).floor() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn garchomp_speed() {
        // Garchomp base Spe 102, lv50, 31 IV, 252 EV, Jolly = 169
        assert_eq!(calc(9, 5, 102, 31, 252, 50, "Jolly"), 169);
    }
    #[test]
    fn garchomp_hp() {
        // base 108, lv50, 31 IV, 0 EV = 183
        assert_eq!(calc(9, 0, 108, 31, 0, 50, "Hardy"), 183);
    }
    #[test]
    fn shedinja() {
        assert_eq!(calc(9, 0, 1, 31, 0, 50, "Hardy"), 1);
    }
}
