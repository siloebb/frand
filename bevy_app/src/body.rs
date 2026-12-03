//! Body kinds (assets/bodies/*.json, written in blender/body_kinds).
//!  base       "is a": female_body is a human_body, which is a body. Inherits slots and defaults.
//!  slots      "has": the body has a head, which has eye, hat... A slot with no "slots" inside is a leaf.
//!  compose    adds the slots of a composition (another file), without inheriting from it.
//!  defaults   changes only the default piece of a slot.
//! Here it all becomes a flat list. Nothing depends on Bevy.
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Clone, Debug, PartialEq, Default)] pub struct Slot { pub path: Vec<String>, pub sides: bool, pub default_val: Option<String> }
#[derive(Clone, Debug, PartialEq, Default)] pub struct Body { pub chain: Vec<String>, pub model: Option<String>, pub slots: BTreeMap<String, Slot> }
pub type Files = BTreeMap<String, Value>;

impl Body {
    pub fn e_one(&self, kind: &str) -> bool { self.chain.iter().any(|x| x == kind) }
    /// `fits`: body kinds the piece goes on. A human_body covers every body that comes from it.
    pub fn accept(&self, slot: &str, fits: &[String]) -> bool { self.slots.contains_key(slot) && fits.iter().any(|t| self.e_one(t)) }
}
fn total(c: &mut Body, slots: &Value, path: &[String], who: &str) -> Result<(), String> {
    for (n, x) in slots.as_object().into_iter().flatten() {
        let here: Vec<String> = path.iter().cloned().chain([n.clone()]).collect();
        // whoever has no "default" only groups (head, torso)
        if let Some(p) = x.get("default") {
            if c.slots.get(n).is_some_and(|s| s.path != path) { return Err(format!("{who}: slot '{n}' already exists elsewhere")) }
            c.slots.insert(n.clone(), Slot { path: path.to_vec(), sides: x["sides"] == true, default_val: p.as_str().map(str::to_string) });
        }
        total(c, &x["slots"], &here, who)?;
    }
    Ok(())
}
pub fn resolve(id: &str, src_files: &Files) -> Result<Body, String> {
    let mut row = vec![]; let mut current = id.to_string(); // from child to parent
    loop {
        if row.contains(&current) { row.push(current); return Err(format!("goes in a circle: {}", row.join(" > "))) }
        let j = src_files.get(&current).ok_or_else(|| format!("body '{current}' does not exist"))?; row.push(current);
        match j["base"].as_str() { Some(b) => current = b.to_string(), None => break }
    }
    let mut c = Body { chain: row, ..Default::default() };
    for t in c.chain.clone().iter().rev() {
        let j = &src_files[t]; total(&mut c, &j["slots"], &[], t)?; c.model = j["model"].as_str().map(str::to_string);
        for x in j["compose"].as_array().into_iter().flatten().filter_map(Value::as_str) { total(&mut c, &src_files.get(x).ok_or_else(|| format!("{t}: composition '{x}' does not exist"))?["slots"], &[], x)? }
        for (s, p) in j["defaults"].as_object().into_iter().flatten() { c.slots.get_mut(s).ok_or_else(|| format!("{t}: slot '{s}' does not exist"))?.default_val = p.as_str().map(str::to_string) }
    }
    Ok(c)
}
pub fn read_folder(p: &Path) -> Files {
    let mut r = Files::new();
    for f in fs::read_dir(p).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|x| x == "json")) {
        match fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string())) {
            Ok(j) => { r.insert(f.file_stem().unwrap().to_string_lossy().to_string(), j); }
            Err(e) => eprintln!("BODY with error {}: {e}", f.display()),
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn src_files(v: Value) -> Files { v.as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect() }
    fn example() -> Files {
        src_files(json!({"body": {}, "human": {"base": "body", "slots": {"head": {"slots": {"eye": {"sides": true, "default": "anime"}, "hat": {"default": null, "slots": {"feather": {"default": null}}}}}, "legs": {"slots": {"pants": {"default": "pants"}}}}},
            "male": {"base": "human", "model": "m"}, "female": {"base": "human", "model": "f", "compose": ["blush"], "defaults": {"pants": "skirt"}}, "blush": {"slots": {"head": {"slots": {"blush": {"default": "soft"}}}}}}))
    }
    #[test] fn child_inherits_and_changes_only_its_own() {
        let (f, m) = (resolve("female", &example()).unwrap(), resolve("male", &example()).unwrap());
        assert_eq!(f.chain, ["female", "human", "body"]); assert!(f.e_one("human") && f.e_one("body") && !f.e_one("male"));
        assert_eq!((f.slots["pants"].default_val.as_deref(), m.slots["pants"].default_val.as_deref()), (Some("skirt"), Some("pants"))); assert!(f.slots["eye"].sides); assert_eq!(f.slots["hat"].default_val, None);
    }
    #[test] fn composition_only_where_asked() { assert_eq!(resolve("female", &example()).unwrap().slots["blush"].path, ["head"]); assert!(!resolve("male", &example()).unwrap().slots.contains_key("blush")); }
    #[test] fn slot_inside_slot() { let c = resolve("male", &example()).unwrap(); assert_eq!(c.slots["feather"].path, ["head", "hat"]); assert!(!c.slots.contains_key("head")); }
    #[test] fn piece_fits_bodies_of_its_kind() {
        let (f, m) = (resolve("female", &example()).unwrap(), resolve("male", &example()).unwrap()); let s = |x: &str| vec![x.to_string()];
        assert!(f.accept("hat", &s("human")) && m.accept("hat", &s("human"))); assert!(f.accept("pants", &s("female")) && !m.accept("pants", &s("female"))); assert!(!m.accept("blush", &s("human")), "does not have the slot"); assert!(!m.accept("hat", &[]));
    }
    #[test] fn errors_have_names() {
        let e = |v: Value| resolve("a", &src_files(v)).unwrap_err();
        assert_eq!(e(json!({"a": {"base": "b"}, "b": {"base": "a"}})), "goes in a circle: a > b > a"); assert_eq!(e(json!({"a": {"base": "x"}})), "body 'x' does not exist");
        assert!(e(json!({"a": {"compose": ["x"]}})).contains("composition 'x'")); assert!(e(json!({"a": {"defaults": {"x": "y"}}})).contains("slot 'x'"));
        assert!(e(json!({"a": {"slots": {"p": {"slots": {"x": {"default": null}}}, "q": {"slots": {"x": {"default": null}}}}}})).contains("elsewhere"));
    }
    /// The real files say the same as the rest of the program.
    #[test] fn real_files_match_the_catalog() {
        let a = read_folder(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/bodies"))); let cat = crate::Measures::load(&crate::BODIES).cat;
        for (id, model) in [("male_body", "male"), ("female_body", "female")] {
            let c = resolve(id, &a).unwrap(); assert_eq!(c.model.as_deref(), Some(model)); assert_eq!(c.slots.len(), cat.parts.len());
            for p in &cat.parts { let s = &c.slots[&p.base]; assert_eq!((s.sides, s.default_val.as_deref().unwrap_or("none")), (p.sides, p.default_val.as_str()), "{}", p.base) }
        }
    }
}
