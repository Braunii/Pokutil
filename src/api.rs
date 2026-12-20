//! PokeAPI + Smogon access with an on-disk cache.

use crate::data::{gen_from_name, norm, pretty, slug, version_group_gen};
use crate::storage;
use anyhow::{anyhow, Context, Result};
use iced::widget::image::Handle;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

const API: &str = "https://pokeapi.co/api/v2";

fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent("pokutil-desktop")
            .timeout(Duration::from_secs(30))
            .build()
            .expect("http client")
    })
}

fn cache_path(kind: &str, url: &str) -> PathBuf {
    let key: String = url
        .trim_start_matches("https://")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    storage::cache_dir().join(kind).join(key)
}

async fn get_bytes_cached(kind: &str, url: &str, max_age: Option<Duration>) -> Result<Vec<u8>> {
    let path = cache_path(kind, url);
    if let Ok(meta) = std::fs::metadata(&path) {
        let fresh = match max_age {
            None => true,
            Some(age) => meta.modified().ok().and_then(|m| m.elapsed().ok()).map(|e| e < age).unwrap_or(false),
        };
        if fresh {
            if let Ok(b) = std::fs::read(&path) {
                return Ok(b);
            }
        }
    }
    let res = async {
        let resp = client().get(url).send().await?.error_for_status()?;
        Ok::<_, anyhow::Error>(resp.bytes().await?.to_vec())
    }
    .await;
    match res {
        Ok(bytes) => {
            let _ = storage::write_atomic(&path, &bytes);
            Ok(bytes)
        }
        // Offline: fall back to stale cache.
        Err(e) => std::fs::read(&path).map_err(|_| e).with_context(|| format!("fetching {url}")),
    }
}

async fn get_value(path: &str) -> Result<Value> {
    let url = if path.starts_with("http") { path.to_string() } else { format!("{API}/{path}") };
    let bytes = get_bytes_cached("pokeapi", &url, None).await?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub async fn fetch_sprite(url: String) -> Result<Handle, String> {
    get_bytes_cached("sprites", &url, None)
        .await
        .map(Handle::from_bytes)
        .map_err(|e| e.to_string())
}

// -------------------------------------------------------------- names

#[derive(Debug, Clone)]
pub struct SpeciesName {
    pub name: String,
    pub id: u32,
}

pub async fn fetch_species_names() -> Result<Arc<Vec<SpeciesName>>, String> {
    async fn inner() -> Result<Vec<SpeciesName>> {
        let v = get_value("pokemon-species?limit=2000").await?;
        let mut out: Vec<SpeciesName> = v["results"]
            .as_array()
            .ok_or_else(|| anyhow!("bad species list"))?
            .iter()
            .filter_map(|r| {
                let name = r["name"].as_str()?.to_string();
                let id = r["url"].as_str()?.trim_end_matches('/').rsplit('/').next()?.parse().ok()?;
                Some(SpeciesName { name, id })
            })
            .collect();
        out.sort_by_key(|s| s.id);
        Ok(out)
    }
    inner().await.map(Arc::new).map_err(|e| e.to_string())
}

/// Filters species names for the autocomplete dropdown.
pub fn suggest(names: &[SpeciesName], query: &str, limit: usize) -> Vec<String> {
    let q = norm(query);
    if q.is_empty() {
        return vec![];
    }
    let mut starts: Vec<String> = vec![];
    let mut contains: Vec<String> = vec![];
    for n in names {
        let nn = norm(&n.name);
        if nn.starts_with(&q) {
            starts.push(n.name.clone());
        } else if nn.contains(&q) {
            contains.push(n.name.clone());
        }
    }
    starts.extend(contains);
    starts.truncate(limit);
    starts
}

// ------------------------------------------------------------ pokemon

#[derive(Debug, Clone)]
pub struct LearnMove {
    pub name: String,
    pub method: String,
    pub level: u32,
}

#[derive(Debug, Clone)]
pub struct Pokemon {
    pub id: u32,
    pub name: String,
    pub species: String,
    pub height: u32,
    pub weight: u32,
    raw: Value,
}

pub const STAT_KEYS: [&str; 6] = ["hp", "attack", "defense", "special-attack", "special-defense", "speed"];

impl Pokemon {
    fn from_value(v: Value) -> Result<Self> {
        Ok(Self {
            id: v["id"].as_u64().ok_or_else(|| anyhow!("no id"))? as u32,
            name: v["name"].as_str().unwrap_or_default().to_string(),
            species: v["species"]["name"].as_str().unwrap_or_default().to_string(),
            height: v["height"].as_u64().unwrap_or(0) as u32,
            weight: v["weight"].as_u64().unwrap_or(0) as u32,
            raw: v,
        })
    }

    /// Picks the "past_*" entry that applies to `gen`: the one with the smallest generation >= gen.
    fn past<'a>(&'a self, key: &str, gen: u8) -> Option<&'a Value> {
        self.raw[key]
            .as_array()?
            .iter()
            .filter(|e| gen_from_name(e["generation"]["name"].as_str().unwrap_or("")) >= gen)
            .min_by_key(|e| gen_from_name(e["generation"]["name"].as_str().unwrap_or("")))
    }

    pub fn types(&self, gen: u8) -> Vec<String> {
        let list = self.past("past_types", gen).map(|p| &p["types"]).unwrap_or(&self.raw["types"]);
        let mut out: Vec<(u64, String)> = list
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|t| Some((t["slot"].as_u64()?, t["type"]["name"].as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        out.into_iter().map(|t| t.1).collect()
    }

    pub fn base_stats(&self, gen: u8) -> [u32; 6] {
        let mut s = [0u32; 6];
        if let Some(a) = self.raw["stats"].as_array() {
            for e in a {
                if let Some(i) = STAT_KEYS.iter().position(|k| Some(*k) == e["stat"]["name"].as_str()) {
                    s[i] = e["base_stat"].as_u64().unwrap_or(0) as u32;
                }
            }
        }
        if let Some(p) = self.past("past_stats", gen) {
            if let Some(a) = p["stats"].as_array() {
                for e in a {
                    let v = e["base_stat"].as_u64().unwrap_or(0) as u32;
                    match e["stat"]["name"].as_str() {
                        Some("special") => {
                            s[3] = v;
                            s[4] = v;
                        }
                        Some(n) => {
                            if let Some(i) = STAT_KEYS.iter().position(|k| *k == n) {
                                s[i] = v;
                            }
                        }
                        None => {}
                    }
                }
            }
        }
        s
    }

    /// (ability name, is hidden)
    pub fn abilities(&self, gen: u8) -> Vec<(String, bool)> {
        if gen < 3 {
            return vec![];
        }
        let mut list: Vec<(u64, String, bool)> = self.raw["abilities"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|e| {
                        Some((e["slot"].as_u64()?, e["ability"]["name"].as_str()?.to_string(), e["is_hidden"].as_bool()?))
                    })
                    .collect()
            })
            .unwrap_or_default();
        if let Some(p) = self.past("past_abilities", gen) {
            if let Some(a) = p["abilities"].as_array() {
                for e in a {
                    let slot = e["slot"].as_u64().unwrap_or(0);
                    list.retain(|l| l.0 != slot);
                    if let Some(n) = e["ability"]["name"].as_str() {
                        list.push((slot, n.to_string(), e["is_hidden"].as_bool().unwrap_or(false)));
                    }
                }
            }
        }
        if gen < 5 {
            list.retain(|l| !l.2);
        }
        list.sort();
        list.dedup_by(|a, b| a.1 == b.1);
        list.into_iter().map(|l| (l.1, l.2)).collect()
    }

    /// Learnset restricted to a generation.
    pub fn moves(&self, gen: u8) -> Vec<LearnMove> {
        let mut out: Vec<LearnMove> = vec![];
        let Some(moves) = self.raw["moves"].as_array() else { return out };
        for m in moves {
            let Some(name) = m["move"]["name"].as_str() else { continue };
            let mut best: Option<(u8, LearnMove)> = None;
            for d in m["version_group_details"].as_array().into_iter().flatten() {
                let vg = d["version_group"]["name"].as_str().unwrap_or("");
                if version_group_gen(vg) != gen {
                    continue;
                }
                let order = match vg {
                    "legends-arceus" => 0,
                    _ => 1,
                };
                let lm = LearnMove {
                    name: name.to_string(),
                    method: d["move_learn_method"]["name"].as_str().unwrap_or("").to_string(),
                    level: d["level_learned_at"].as_u64().unwrap_or(0) as u32,
                };
                // Prefer level-up entries, otherwise the first one found.
                let rank = if lm.method == "level-up" { 2 } else { order };
                if best.as_ref().map(|b| rank > b.0).unwrap_or(true) {
                    best = Some((rank, lm));
                }
            }
            if let Some((_, lm)) = best {
                out.push(lm);
            }
        }
        out.sort_by(|a, b| {
            let ma = method_order(&a.method);
            let mb = method_order(&b.method);
            ma.cmp(&mb).then(a.level.cmp(&b.level)).then(a.name.cmp(&b.name))
        });
        out
    }
}

pub fn method_order(m: &str) -> u8 {
    match m {
        "level-up" => 0,
        "machine" => 1,
        "egg" => 2,
        "tutor" => 3,
        _ => 4,
    }
}

pub fn method_label(m: &str) -> &'static str {
    match m {
        "level-up" => "Level up",
        "machine" => "TM/HM",
        "egg" => "Egg",
        "tutor" => "Tutor",
        _ => "Other",
    }
}

pub async fn fetch_pokemon(name: String) -> Result<Arc<Pokemon>, String> {
    async fn inner(name: String) -> Result<Pokemon> {
        let n = slug(&name);
        match get_value(&format!("pokemon/{n}")).await {
            Ok(v) => Pokemon::from_value(v),
            Err(first) => {
                let sp = fetch_species_raw(&n).await.map_err(|_| first)?;
                let default = sp["varieties"]
                    .as_array()
                    .and_then(|a| a.iter().find(|v| v["is_default"].as_bool() == Some(true)))
                    .and_then(|v| v["pokemon"]["name"].as_str())
                    .ok_or_else(|| anyhow!("Pokémon '{name}' not found"))?
                    .to_string();
                Pokemon::from_value(get_value(&format!("pokemon/{default}")).await?)
            }
        }
    }
    inner(name).await.map(Arc::new).map_err(|e| e.to_string())
}

// ------------------------------------------------------------ species

#[derive(Debug, Clone)]
pub struct Species {
    pub capture_rate: u32,
    pub generation: u8,
    pub chain_url: String,
    pub varieties: Vec<String>,
}

async fn fetch_species_raw(name: &str) -> Result<Value> {
    get_value(&format!("pokemon-species/{name}")).await
}

pub async fn fetch_species(name: String) -> Result<Arc<Species>, String> {
    async fn inner(name: String) -> Result<Species> {
        let mut n = slug(&name);
        let v = match fetch_species_raw(&n).await {
            Ok(v) => v,
            Err(e) => {
                // A form name such as "landorus-therian": resolve its species via /pokemon.
                let p = get_value(&format!("pokemon/{n}")).await.map_err(|_| e)?;
                n = p["species"]["name"].as_str().unwrap_or(&n).to_string();
                fetch_species_raw(&n).await?
            }
        };
        Ok(Species {
            capture_rate: v["capture_rate"].as_u64().unwrap_or(45) as u32,
            generation: gen_from_name(v["generation"]["name"].as_str().unwrap_or("")),
            chain_url: v["evolution_chain"]["url"].as_str().unwrap_or("").to_string(),
            varieties: v["varieties"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x["pokemon"]["name"].as_str().map(String::from)).collect())
                .unwrap_or_default(),
        })
    }
    inner(name).await.map(Arc::new).map_err(|e| e.to_string())
}

// ---------------------------------------------------------- evolution

#[derive(Debug, Clone)]
pub struct EvoNode {
    pub species: String,
    /// How it evolves from the previous stage (alternatives).
    pub methods: Vec<String>,
    pub children: Vec<EvoNode>,
}

fn sname(v: &Value) -> Option<String> {
    v["name"].as_str().map(pretty)
}

fn format_evo(d: &Value) -> String {
    let mut parts: Vec<String> = vec![];
    let trigger = d["trigger"]["name"].as_str().unwrap_or("");
    match trigger {
        "level-up" => {
            if let Some(l) = d["min_level"].as_u64() {
                parts.push(format!("Level {l}"));
            } else {
                parts.push("Level up".into());
            }
        }
        "trade" => parts.push("Trade".into()),
        "use-item" => {
            if let Some(i) = sname(&d["item"]) {
                parts.push(format!("Use {i}"));
            }
        }
        "shed" => parts.push("Level 20 with an empty slot and a Poké Ball in the bag".into()),
        "spin" => parts.push("Spin around holding a sweet".into()),
        "tower-of-darkness" => parts.push("Tower of Darkness".into()),
        "tower-of-waters" => parts.push("Tower of Waters".into()),
        "three-critical-hits" => parts.push("Land 3 critical hits in one battle".into()),
        "take-damage" => parts.push("Take damage and walk under the stone arch".into()),
        "agile-style-move" => parts.push("Use Agile Style move 20 times".into()),
        "strong-style-move" => parts.push("Use Strong Style move 20 times".into()),
        "recoil-damage" => parts.push("Take recoil damage".into()),
        "" => {}
        other => parts.push(pretty(other)),
    }
    if let Some(i) = sname(&d["held_item"]) {
        parts.push(format!("holding {i}"));
    }
    if let Some(m) = sname(&d["known_move"]) {
        parts.push(format!("knowing {m}"));
    }
    if let Some(t) = sname(&d["known_move_type"]) {
        parts.push(format!("knowing a {t}-type move"));
    }
    if let Some(l) = sname(&d["location"]) {
        parts.push(format!("at {l}"));
    }
    if let Some(h) = d["min_happiness"].as_u64() {
        parts.push(format!("with friendship ≥ {h}"));
    }
    if let Some(h) = d["min_affection"].as_u64() {
        parts.push(format!("with affection ≥ {h}"));
    }
    if let Some(h) = d["min_beauty"].as_u64() {
        parts.push(format!("with beauty ≥ {h}"));
    }
    match d["time_of_day"].as_str() {
        Some("day") => parts.push("during the day".into()),
        Some("night") => parts.push("at night".into()),
        Some("dusk") => parts.push("at dusk".into()),
        _ => {}
    }
    match d["gender"].as_u64() {
        Some(1) => parts.push("(female)".into()),
        Some(2) => parts.push("(male)".into()),
        _ => {}
    }
    if let Some(s) = sname(&d["party_species"]) {
        parts.push(format!("with {s} in the party"));
    }
    if let Some(t) = sname(&d["party_type"]) {
        parts.push(format!("with a {t}-type in the party"));
    }
    if let Some(s) = sname(&d["trade_species"]) {
        parts.push(format!("for {s}"));
    }
    match d["relative_physical_stats"].as_i64() {
        Some(1) => parts.push("when Attack > Defense".into()),
        Some(-1) => parts.push("when Attack < Defense".into()),
        Some(0) => parts.push("when Attack = Defense".into()),
        _ => {}
    }
    if d["needs_overworld_rain"].as_bool() == Some(true) {
        parts.push("while it rains".into());
    }
    if d["turn_upside_down"].as_bool() == Some(true) {
        parts.push("with the console upside down".into());
    }
    if let Some(n) = d["min_move_count"].as_u64() {
        parts.push(format!("after using the move {n} times"));
    }
    if let Some(n) = d["min_steps"].as_u64() {
        parts.push(format!("after {n} steps"));
    }
    if let Some(n) = d["min_damage_taken"].as_u64() {
        parts.push(format!("after taking {n} damage"));
    }
    if parts.is_empty() {
        "Special".into()
    } else {
        parts.join(" ")
    }
}

fn parse_chain(v: &Value) -> EvoNode {
    let mut methods: Vec<String> = v["evolution_details"]
        .as_array()
        .map(|a| a.iter().map(format_evo).collect())
        .unwrap_or_default();
    methods.dedup();
    EvoNode {
        species: v["species"]["name"].as_str().unwrap_or("").to_string(),
        methods,
        children: v["evolves_to"].as_array().map(|a| a.iter().map(parse_chain).collect()).unwrap_or_default(),
    }
}

pub async fn fetch_evolution(chain_url: String) -> Result<Arc<EvoNode>, String> {
    get_value(&chain_url)
        .await
        .map(|v| Arc::new(parse_chain(&v["chain"])))
        .map_err(|e| e.to_string())
}

// -------------------------------------------------------------- moves

#[derive(Debug, Clone)]
pub struct MoveInfo {
    pub name: String,
    pub kind: String,
    pub class: String,
    pub power: Option<u32>,
    pub accuracy: Option<u32>,
    pub pp: Option<u32>,
}

pub async fn fetch_move(name: String, gen: u8) -> Result<Arc<MoveInfo>, String> {
    async fn inner(name: String, gen: u8) -> Result<MoveInfo> {
        let v = get_value(&format!("move/{}", slug(&name))).await?;
        let mut info = MoveInfo {
            name: v["name"].as_str().unwrap_or("").to_string(),
            kind: v["type"]["name"].as_str().unwrap_or("normal").to_string(),
            class: v["damage_class"]["name"].as_str().unwrap_or("status").to_string(),
            power: v["power"].as_u64().map(|x| x as u32),
            accuracy: v["accuracy"].as_u64().map(|x| x as u32),
            pp: v["pp"].as_u64().map(|x| x as u32),
        };
        // Apply historical values (version group = last group the old values applied to).
        let past = v["past_values"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| version_group_gen(p["version_group"]["name"].as_str().unwrap_or("")) >= gen);
        let mut past: Vec<&Value> = past.collect();
        past.sort_by_key(|p| std::cmp::Reverse(version_group_gen(p["version_group"]["name"].as_str().unwrap_or(""))));
        for p in past {
            if let Some(x) = p["power"].as_u64() {
                info.power = Some(x as u32);
            }
            if let Some(x) = p["accuracy"].as_u64() {
                info.accuracy = Some(x as u32);
            }
            if let Some(x) = p["pp"].as_u64() {
                info.pp = Some(x as u32);
            }
            if let Some(x) = p["type"]["name"].as_str() {
                info.kind = x.to_string();
            }
        }
        // Before Gen 4 the damage class depends on the type.
        if gen <= 3 && info.class != "status" {
            const SPECIAL: [&str; 7] = ["fire", "water", "grass", "electric", "ice", "psychic", "dragon"];
            let special = SPECIAL.contains(&info.kind.as_str()) || info.kind == "dark";
            info.class = if special { "special" } else { "physical" }.into();
        }
        Ok(info)
    }
    inner(name, gen).await.map(Arc::new).map_err(|e| e.to_string())
}

/// Fetches many moves with limited concurrency.
pub async fn fetch_moves(names: Vec<String>, gen: u8) -> Vec<Arc<MoveInfo>> {
    use futures::stream::{self, StreamExt};
    stream::iter(names)
        .map(|n| async move { fetch_move(n, gen).await.ok() })
        .buffered(8)
        .filter_map(|x| async move { x })
        .collect()
        .await
}

// ------------------------------------------------------------- dexes

pub async fn fetch_pokedex_list() -> Result<Arc<Vec<String>>, String> {
    get_value("pokedex?limit=100")
        .await
        .map(|v| {
            Arc::new(
                v["results"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|r| r["name"].as_str().map(String::from)).collect())
                    .unwrap_or_default(),
            )
        })
        .map_err(|e| e.to_string())
}

/// (entry number, species name)
pub async fn fetch_pokedex(name: String) -> Result<Vec<(u32, String)>, String> {
    get_value(&format!("pokedex/{name}"))
        .await
        .map(|v| {
            v["pokemon_entries"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|e| {
                            Some((e["entry_number"].as_u64()? as u32, e["pokemon_species"]["name"].as_str()?.to_string()))
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .map_err(|e| e.to_string())
}

// ------------------------------------------------------------ smogon

#[derive(Debug, Clone, Default)]
pub struct SmogonSet {
    pub format: String,
    pub name: String,
    pub abilities: Vec<String>,
    pub natures: Vec<String>,
    pub items: Vec<String>,
    pub moves: Vec<Vec<String>>,
    pub evs: [u16; 6],
    pub tera: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SmogonInfo {
    pub sets: Vec<SmogonSet>,
    /// (name, count) sorted by popularity.
    pub natures: Vec<(String, usize)>,
    pub abilities: Vec<(String, usize)>,
}

fn smogon_cache() -> &'static Mutex<HashMap<u8, Arc<Value>>> {
    static C: OnceLock<Mutex<HashMap<u8, Arc<Value>>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

fn one_or_many(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => vec![],
    }
}

pub async fn fetch_smogon(gen: u8, species: String) -> Result<Arc<SmogonInfo>, String> {
    async fn inner(gen: u8, species: String) -> Result<SmogonInfo> {
        let cached = smogon_cache().lock().unwrap().get(&gen).cloned();
        let data = match cached {
            Some(d) => d,
            None => {
                let urls = [
                    format!("https://pkmn.github.io/smogon/data/sets/gen{gen}.json"),
                    format!("https://data.pkmn.cc/sets/gen{gen}.json"),
                ];
                let mut last = anyhow!("no source");
                let mut bytes = None;
                for u in &urls {
                    match get_bytes_cached("smogon", u, Some(Duration::from_secs(86400))).await {
                        Ok(b) => {
                            bytes = Some(b);
                            break;
                        }
                        Err(e) => last = e,
                    }
                }
                let bytes = bytes.ok_or(last)?;
                let v: Arc<Value> = Arc::new(serde_json::from_slice(&bytes)?);
                smogon_cache().lock().unwrap().insert(gen, v.clone());
                v
            }
        };
        let want = norm(&species);
        let Some(entry) = data.as_object().and_then(|o| o.iter().find(|(k, _)| norm(k) == want)) else {
            return Ok(SmogonInfo::default());
        };
        let mut info = SmogonInfo::default();
        for (format, sets) in entry.1.as_object().into_iter().flatten() {
            for (name, s) in sets.as_object().into_iter().flatten() {
                let mut evs = [0u16; 6];
                for (i, k) in ["hp", "atk", "def", "spa", "spd", "spe"].iter().enumerate() {
                    evs[i] = s["evs"][k].as_u64().unwrap_or(0) as u16;
                }
                info.sets.push(SmogonSet {
                    format: format.clone(),
                    name: name.clone(),
                    abilities: one_or_many(&s["ability"]),
                    natures: one_or_many(&s["nature"]),
                    items: one_or_many(&s["item"]),
                    moves: s["moves"].as_array().map(|a| a.iter().map(one_or_many).collect()).unwrap_or_default(),
                    evs,
                    tera: one_or_many(&s["teratypes"]),
                });
            }
        }
        // Prefer main tiers first.
        let rank = |f: &str| {
            ["ou", "ubers", "uu", "ru", "nu", "pu", "zu", "lc", "doublesou", "vgc"]
                .iter()
                .position(|t| f.ends_with(t))
                .unwrap_or(99)
        };
        info.sets.sort_by_key(|s| (rank(&s.format), s.format.clone()));
        let mut nat: HashMap<String, usize> = HashMap::new();
        let mut ab: HashMap<String, usize> = HashMap::new();
        for s in &info.sets {
            if let Some(n) = s.natures.first() {
                *nat.entry(n.clone()).or_default() += 1;
            }
            if let Some(a) = s.abilities.first() {
                *ab.entry(a.clone()).or_default() += 1;
            }
        }
        let sorted = |m: HashMap<String, usize>| {
            let mut v: Vec<_> = m.into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            v
        };
        info.natures = sorted(nat);
        info.abilities = sorted(ab);
        Ok(info)
    }
    inner(gen, species).await.map(Arc::new).map_err(|e| e.to_string())
}

// ----------------------------------------------------------- abilities

/// Returns (ability name, English description).
pub async fn fetch_ability(name: String) -> Result<(String, String), String> {
    async fn inner(name: String) -> Result<(String, String)> {
        let v = get_value(&format!("ability/{}", slug(&name))).await?;
        let english = |list: &Value, key: &str| -> Option<String> {
            list.as_array()?
                .iter()
                .find(|e| e["language"]["name"].as_str() == Some("en"))
                .and_then(|e| e[key].as_str())
                .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        };
        let text = english(&v["effect_entries"], "short_effect")
            .or_else(|| english(&v["flavor_text_entries"], "flavor_text"))
            .unwrap_or_else(|| "No description available.".into());
        Ok((name, text))
    }
    inner(name).await.map_err(|e| e.to_string())
}
