//! Interface language. The texts in the code are in English; assets/lang/<code>.json translates them when they are shown.
//! New language = new file in that folder. "_name" is how it appears in the menu. A text missing from the file shows in English.
//! A key may have {}: "Hair: {}" also translates "Hair: front", with the part inside {} translated too.
use std::{collections::{BTreeMap, HashMap}, sync::{LazyLock, Mutex, RwLock}};

pub const FIRST: &str = "pt";
type Table = BTreeMap<String, String>;
/// code -> texts. English needs no file.
static TABLES: LazyLock<BTreeMap<String, Table>> = LazyLock::new(|| {
    let mut r = BTreeMap::new();
    for f in std::fs::read_dir(crate::standalone::assets().join("lang")).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().to_string(); let Some(n) = n.strip_suffix(".json") else { continue };
        match std::fs::read_to_string(f.path()).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Table>(&t).map_err(|e| e.to_string())) { Ok(t) => { r.insert(n.to_string(), t); } Err(e) => eprintln!("LANG with error {n}: {e}") }
    }
    r
});
static NOW: LazyLock<RwLock<String>> = LazyLock::new(|| RwLock::new(FIRST.to_string()));
static DONE: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(default);
fn default<T: Default>() -> T { T::default() }

pub fn now() -> String { NOW.read().unwrap().clone() }
pub fn set(code: &str) { if known(code) && now() != code { *NOW.write().unwrap() = code.into(); DONE.lock().unwrap().clear() } }
fn known(code: &str) -> bool { code == "en" || TABLES.contains_key(code) }
/// (code, name) of each language.
pub fn all() -> Vec<(String, String)> { let mut r = vec![("en".to_string(), "English".to_string())]; r.extend(TABLES.iter().map(|(k, t)| (k.clone(), t.get("_name").unwrap_or(k).clone()))); r }
/// What each {} of the key took from the text, or `None` if they do not match.
fn taken<'a>(key: &str, text: &'a str) -> Option<Vec<&'a str>> {
    let ps: Vec<&str> = key.split("{}").collect(); let mut rest = text.strip_prefix(ps[0])?; let mut r = vec![];
    for (i, p) in ps.iter().enumerate().skip(1) {
        let at = if i == ps.len() - 1 { if !rest.ends_with(p) { return None } rest.len() - p.len() } else { rest.find(p)? };
        r.push(&rest[..at]); rest = &rest[at + p.len()..];
    }
    Some(r)
}
fn translate(t: &Table, text: &str, depth: u8) -> String {
    if let Some(x) = t.get(text) { return x.clone() }
    if depth == 0 { return text.into() }
    // the most specific key first: the one with the longest fixed text
    let mut ks: Vec<(&String, &String)> = t.iter().filter(|(k, _)| k.contains("{}")).collect(); ks.sort_by_key(|(k, _)| std::cmp::Reverse(k.len()));
    for (k, v) in ks { if let Some(xs) = taken(k, text) { let mut r = String::new(); let mut xs = xs.into_iter(); for (i, p) in v.split("{}").enumerate() { if i > 0 { r += &translate(t, xs.next().unwrap_or(""), depth - 1) } r += p } return r } }
    text.into()
}
/// The text in the chosen language.
pub fn tr(text: impl AsRef<str>) -> String {
    let text = text.as_ref(); let code = now(); let Some(t) = TABLES.get(&code) else { return text.into() };
    let mut done = DONE.lock().unwrap(); if let Some(x) = done.get(text) { return x.clone() }
    if done.len() > 4000 { done.clear() }
    let r = translate(t, text, 2); done.insert(text.into(), r.clone()); r
}
#[cfg(test)]
mod tests {
    use super::*;
    fn pt() -> &'static Table { &TABLES["pt"] }
    #[test] fn every_key_keeps_its_gaps() { for (l, t) in TABLES.iter() { assert!(t.contains_key("_name"), "{l}"); for (k, v) in t { assert_eq!(k.matches("{}").count(), v.matches("{}").count(), "{l}: {k}") } } }
    #[test] fn exact_gaps_and_unknown() { let p = |x: &str| translate(pt(), x, 2); assert_eq!(p("Save"), "Salvar"); assert_eq!(p("Hair: front"), "Cabelo: frente"); assert_eq!(p("Materials (3)"), "Materiais (3)"); assert_eq!(p("xyz 12"), "xyz 12"); assert_eq!(p(""), ""); }
    #[test] fn gaps_do_not_match_other_texts() { assert_eq!(taken("Hair: {}", "Hat: x"), None); assert_eq!(taken("{} to {}", "1 to 2"), Some(vec!["1", "2"])); assert_eq!(taken("{n}", "x"), None); }
    /// Everything that comes from the data and shows in the panel has a translation, except the names of imported pieces.
    #[test] fn data_is_translated() {
        let m = crate::Measures::load(&crate::BODIES); let loose_res = crate::standalone::Standalones::load(); let mut miss = std::collections::BTreeSet::new(); let mut see = |x: &str| { if !x.is_empty() && !pt().contains_key(x) { miss.insert(x.to_string()); } };
        for p in &m.cat.parts { see(&p.tab); see(&p.name); for v in &p.variants { if v.name.is_empty() { see(&crate::panel::name(&v.id)) } for f in &v.fields { if loose_res.sheet(&p.base, &v.id).is_some_and(|j| j["origin"] == "factory") { see(&f.name); for g in &f.group { see(g) } for o in f.options.iter().filter(|o| crate::drawing::title(&f.folder, o).is_none()) { see(&crate::panel::name(o)) } } } } }
        for (k, _, _) in &m.limits { see(&crate::panel::name(k)) } for k in m.hairstyles.keys() { see(&crate::panel::name(k)) } for k in m.expressions.presets.keys() { see(&crate::panel::name(k)) }
        for b in crate::backdrop::preset_list() { see(&b.0) }
        assert!(miss.is_empty(), "{miss:?}");
    }
    /// Every fixed text of the interface files has a translation.
    #[test] fn interface_is_translated() {
        let mut miss = std::collections::BTreeSet::new();
        for src in [include_str!("panel.rs"), include_str!("importer.rs"), include_str!("piece_view.rs"), include_str!("character.rs")] {
            for x in src.split("#[cfg(test)]").next().unwrap().split("tr(\"").skip(1) { let x = x.split('"').next().unwrap(); if !pt().contains_key(x) && !x.contains('{') { miss.insert(x.to_string()); } }
        }
        assert!(miss.is_empty(), "{miss:?}");
    }
}
