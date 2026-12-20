//! Catch rate formulas per generation.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    None,
    Sleep,
    Freeze,
    Paralysis,
    Poison,
    Burn,
}

impl Status {
    pub const ALL: [Status; 6] =
        [Status::None, Status::Sleep, Status::Freeze, Status::Paralysis, Status::Poison, Status::Burn];
    fn strong(self) -> bool {
        matches!(self, Status::Sleep | Status::Freeze)
    }
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Status::None => "None",
            Status::Sleep => "Asleep",
            Status::Freeze => "Frozen",
            Status::Paralysis => "Paralyzed",
            Status::Poison => "Poisoned",
            Status::Burn => "Burned",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ball {
    Poke,
    Great,
    Ultra,
    Master,
    Safari,
    Level,
    Lure,
    Moon,
    Friend,
    Fast,
    Heavy,
    Love,
    Park,
    Net,
    Nest,
    Repeat,
    Timer,
    Luxury,
    Premier,
    Dive,
    Dusk,
    Quick,
    Heal,
    Beast,
}

impl Ball {
    pub fn name(self) -> &'static str {
        match self {
            Ball::Poke => "Poké Ball",
            Ball::Great => "Great Ball",
            Ball::Ultra => "Ultra Ball",
            Ball::Master => "Master Ball",
            Ball::Safari => "Safari Ball",
            Ball::Level => "Level Ball",
            Ball::Lure => "Lure Ball",
            Ball::Moon => "Moon Ball",
            Ball::Friend => "Friend Ball",
            Ball::Fast => "Fast Ball",
            Ball::Heavy => "Heavy Ball",
            Ball::Love => "Love Ball",
            Ball::Park => "Park Ball",
            Ball::Net => "Net Ball",
            Ball::Nest => "Nest Ball",
            Ball::Repeat => "Repeat Ball",
            Ball::Timer => "Timer Ball",
            Ball::Luxury => "Luxury Ball",
            Ball::Premier => "Premier Ball",
            Ball::Dive => "Dive Ball",
            Ball::Dusk => "Dusk Ball",
            Ball::Quick => "Quick Ball",
            Ball::Heal => "Heal Ball",
            Ball::Beast => "Beast Ball",
        }
    }

    pub fn available(gen: u8) -> Vec<Ball> {
        use Ball::*;
        match gen {
            1 => vec![Poke, Great, Ultra, Safari, Master],
            2 => vec![Poke, Great, Ultra, Master, Level, Lure, Moon, Friend, Fast, Heavy, Love, Park],
            3 => vec![Poke, Great, Ultra, Master, Safari, Net, Nest, Repeat, Timer, Luxury, Premier, Dive],
            4 => vec![
                Poke, Great, Ultra, Master, Safari, Level, Lure, Moon, Friend, Fast, Heavy, Love, Park, Net, Nest,
                Repeat, Timer, Luxury, Premier, Dive, Dusk, Heal, Quick,
            ],
            5 | 6 => vec![
                Poke, Great, Ultra, Master, Safari, Level, Lure, Moon, Friend, Fast, Heavy, Love, Net, Nest, Repeat,
                Timer, Luxury, Premier, Dive, Dusk, Heal, Quick,
            ],
            _ => vec![
                Poke, Great, Ultra, Master, Safari, Level, Lure, Moon, Friend, Fast, Heavy, Love, Net, Nest, Repeat,
                Timer, Luxury, Premier, Dive, Dusk, Heal, Quick, Beast,
            ],
        }
    }
}

impl std::fmt::Display for Ball {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Debug, Clone)]
pub struct Input {
    pub gen: u8,
    pub rate: u32,
    pub level: u32,
    pub player_level: u32,
    pub hp_max: u32,
    pub hp_cur: u32,
    pub status: Status,
    pub ball: Ball,
    pub turn: u32,
    pub caught_count: u32,
    pub charm: bool,
    pub water_or_bug: bool,
    pub night_or_cave: bool,
    pub fishing: bool,
    pub underwater: bool,
    pub same_species_opposite_gender: bool,
    pub already_caught: bool,
    pub moon_family: bool,
    pub fast_target: bool,
    pub ultra_beast: bool,
    pub weight_kg: f32,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            gen: 9,
            rate: 45,
            level: 20,
            player_level: 50,
            hp_max: 100,
            hp_cur: 100,
            status: Status::None,
            ball: Ball::Poke,
            turn: 1,
            caught_count: 0,
            charm: false,
            water_or_bug: false,
            night_or_cave: false,
            fishing: false,
            underwater: false,
            same_species_opposite_gender: false,
            already_caught: false,
            moon_family: false,
            fast_target: false,
            ultra_beast: false,
            weight_kg: 50.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Output {
    /// Probability per thrown ball (0..1).
    pub chance: f64,
    pub modified_rate: f64,
    pub ball_multiplier: f64,
    pub critical_chance: f64,
}

impl Output {
    pub fn within(&self, n: u32) -> f64 {
        1.0 - (1.0 - self.chance).powi(n as i32)
    }
    pub fn expected_balls(&self) -> Option<f64> {
        if self.chance <= 0.0 {
            None
        } else {
            Some(1.0 / self.chance)
        }
    }
}

fn ball_multiplier(i: &Input) -> f64 {
    let g = i.gen;
    match i.ball {
        Ball::Poke | Ball::Friend | Ball::Luxury | Ball::Premier | Ball::Heal | Ball::Master => 1.0,
        Ball::Great | Ball::Safari | Ball::Park => 1.5,
        Ball::Ultra => 2.0,
        Ball::Level => {
            let (p, w) = (i.player_level, i.level.max(1));
            if p >= w * 4 {
                8.0
            } else if p >= w * 2 {
                4.0
            } else if p > w {
                2.0
            } else {
                1.0
            }
        }
        Ball::Lure => {
            if i.fishing {
                match g {
                    2..=3 => 3.0,
                    4..=6 => 3.0,
                    _ => 5.0,
                }
            } else {
                1.0
            }
        }
        Ball::Moon => {
            if i.moon_family {
                4.0
            } else {
                1.0
            }
        }
        Ball::Fast => {
            if i.fast_target {
                4.0
            } else {
                1.0
            }
        }
        Ball::Heavy => 1.0, // handled as additive rate change
        Ball::Love => {
            if i.same_species_opposite_gender {
                8.0
            } else {
                1.0
            }
        }
        Ball::Net => {
            if i.water_or_bug {
                if g >= 8 {
                    3.5
                } else {
                    3.0
                }
            } else {
                1.0
            }
        }
        Ball::Nest => {
            let l = i.level as f64;
            if g >= 8 {
                if i.level <= 29 {
                    ((41.0 - l) / 10.0).max(1.0)
                } else {
                    1.0
                }
            } else if g >= 5 {
                if i.level < 30 {
                    ((41.0 - l) / 10.0).max(1.0)
                } else {
                    1.0
                }
            } else {
                ((40.0 - l) / 10.0).max(1.0)
            }
        }
        Ball::Repeat => {
            if i.already_caught {
                if g >= 8 {
                    3.5
                } else {
                    3.0
                }
            } else {
                1.0
            }
        }
        Ball::Timer => {
            let t = i.turn as f64;
            if g >= 5 {
                (1.0 + t * 1229.0 / 4096.0).min(4.0)
            } else {
                ((t + 10.0) / 10.0).min(4.0)
            }
        }
        Ball::Dive => {
            if i.underwater {
                3.5
            } else {
                1.0
            }
        }
        Ball::Dusk => {
            if i.night_or_cave {
                if g >= 7 {
                    3.0
                } else {
                    3.5
                }
            } else {
                1.0
            }
        }
        Ball::Quick => {
            if i.turn <= 1 {
                if g >= 6 {
                    5.0
                } else {
                    4.0
                }
            } else {
                1.0
            }
        }
        Ball::Beast => {
            if i.ultra_beast {
                5.0
            } else {
                0.1
            }
        }
    }
}

fn heavy_adjust(rate: u32, w: f32, gen: u8) -> i32 {
    let rate = rate as i32;
    let d = if gen >= 7 {
        if w < 100.0 {
            -20
        } else if w < 200.0 {
            0
        } else if w < 300.0 {
            20
        } else {
            30
        }
    } else if w < 100.0 {
        -20
    } else if w < 200.0 {
        0
    } else if w < 300.0 {
        20
    } else {
        30
    };
    (rate + d).max(1)
}

pub fn calculate(i: &Input) -> Output {
    let hp_max = i.hp_max.max(1) as f64;
    let hp_cur = (i.hp_cur.clamp(1, i.hp_max.max(1))) as f64;
    let mut rate = i.rate.clamp(1, 255) as f64;
    if i.ball == Ball::Heavy && i.gen >= 2 {
        rate = heavy_adjust(i.rate, i.weight_kg, i.gen) as f64;
        rate = rate.min(255.0);
    }
    let ball_mult = ball_multiplier(i);

    if i.ball == Ball::Master {
        return Output { chance: 1.0, modified_rate: 255.0, ball_multiplier: 1.0, critical_chance: 0.0 };
    }

    match i.gen {
        1 => gen1(i, rate, hp_max, hp_cur, ball_mult),
        2 => {
            let mut a = ((3.0 * hp_max - 2.0 * hp_cur) * rate * ball_mult / (3.0 * hp_max)).floor().max(1.0);
            a = a.min(255.0);
            let bonus = match i.status {
                Status::None => 0.0,
                s if s.strong() => 10.0,
                _ => 5.0,
            };
            a = (a + bonus).min(255.0);
            Output { chance: ((a + 1.0) / 256.0).min(1.0), modified_rate: a, ball_multiplier: ball_mult, critical_chance: 0.0 }
        }
        g => {
            let status_mult = match i.status {
                Status::None => 1.0,
                s if s.strong() => 2.0,
                _ => 1.5,
            };
            let mut a = ((3.0 * hp_max - 2.0 * hp_cur) * rate * ball_mult / (3.0 * hp_max)).floor();
            if g >= 7 {
                let l = i.level as f64;
                if g == 7 && l < 13.0 {
                    a = (a * (36.0 - 2.0 * l) / 10.0).floor();
                } else if g >= 8 && l <= 19.0 {
                    a = (a * ((30.0 - l) / 10.0).max(1.0)).floor();
                }
            }
            a = (a * status_mult).floor().max(1.0);
            let p_shake = shake_probability(a);
            let full = if a >= 255.0 { 1.0 } else { p_shake.powi(4) };

            // Critical capture (Gen V onward).
            let mut crit = 0.0;
            if g >= 5 {
                let mult = match i.caught_count {
                    0..=30 => 0.0,
                    31..=150 => 0.5,
                    151..=300 => 1.0,
                    301..=450 => 1.5,
                    451..=600 => 2.0,
                    _ => 2.5,
                };
                let charm = if i.charm && g >= 6 { 2.0 } else { 1.0 };
                let c = (a * mult * charm / 6.0).floor();
                crit = (c / 256.0).min(1.0);
            }
            let crit_success = if a >= 255.0 { 1.0 } else { p_shake };
            Output {
                chance: (crit * crit_success + (1.0 - crit) * full).min(1.0),
                modified_rate: a,
                ball_multiplier: ball_mult,
                critical_chance: crit,
            }
        }
    }
}

/// Probability of a single shake check passing: b / 65536.
fn shake_probability(a: f64) -> f64 {
    if a >= 255.0 {
        return 1.0;
    }
    let b = (1048560.0 / (16711680.0 / a).sqrt().sqrt()).floor();
    (b / 65536.0).min(1.0)
}

fn gen1(i: &Input, rate: f64, hp_max: f64, hp_cur: f64, _m: f64) -> Output {
    let (n, ball_div): (f64, f64) = match i.ball {
        Ball::Poke => (255.0, 8.0),
        Ball::Great => (200.0, 12.0),
        _ => (150.0, 8.0),
    };
    let status: f64 = match i.status {
        Status::None => 0.0,
        s if s.strong() => 25.0,
        _ => 12.0,
    };
    let f = ((hp_max * 255.0 / ball_div).floor() / (hp_cur / 4.0).floor().max(1.0)).floor().clamp(1.0, 255.0);
    let total = n + 1.0;
    // R1 uniform in 0..=n
    let direct = status.min(total); // R1 < status => caught
    let upper = n.min(status + rate);
    let pass_rate = (upper - status + 1.0).max(0.0);
    let p = (direct + pass_rate * ((f + 1.0) / 256.0)) / total;
    Output { chance: p.min(1.0), modified_rate: f, ball_multiplier: 1.0, critical_chance: 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn master_ball_always() {
        let i = Input { ball: Ball::Master, ..Default::default() };
        assert_eq!(calculate(&i).chance, 1.0);
    }

    #[test]
    fn gen3_full_hp_poke_ball_mewtwo_is_low() {
        let i = Input { gen: 3, rate: 3, hp_max: 100, hp_cur: 100, ..Default::default() };
        let p = calculate(&i).chance;
        // modified rate a = 1 -> (a/255) ~ 0.4%... first shake b≈ 65536*(1/255)^0.25
        assert!(p > 0.003 && p < 0.006, "{p}");
    }

    #[test]
    fn low_hp_improves_odds() {
        let hi = calculate(&Input { gen: 6, rate: 45, ..Default::default() }).chance;
        let lo = calculate(&Input { gen: 6, rate: 45, hp_cur: 1, ..Default::default() }).chance;
        assert!(lo > hi * 2.0);
    }

    #[test]
    fn gen1_sleeping_one_hp_great_is_high() {
        let i = Input {
            gen: 1, rate: 45, hp_cur: 1, status: Status::Sleep, ball: Ball::Great, ..Default::default()
        };
        let p = calculate(&i).chance;
        assert!((p - 71.0 / 201.0).abs() < 1e-9, "{p}");
    }

    #[test]
    fn auto_catch_when_rate_saturates() {
        let i = Input { gen: 5, rate: 255, hp_cur: 1, ball: Ball::Ultra, ..Default::default() };
        assert_eq!(calculate(&i).chance, 1.0);
    }
}
