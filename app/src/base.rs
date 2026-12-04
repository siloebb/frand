//! A base: a style of character (my-pick, for example). Its base.json says which bodies it has, the regions of each body
//! and the slots. The interface is built from it: a new body, region or slot shows up by itself.
use bevy::prelude::*;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Region { pub id: String, pub name: String, pub side: String, pub group: String, pub color: [f32; 3] }
#[derive(Clone, Debug)]
pub struct Body { pub id: String, pub title: String, pub height: f32, pub animations: Vec<String>, pub regions: Vec<String> }
#[derive(Clone, Debug)]
pub struct Slot { pub id: String, pub title: String }
#[derive(Clone, Debug)]
pub struct Base { pub id: String, pub title: String, pub skin: [f32; 3], pub groups: Vec<String>, pub bodies: Vec<Body>, pub regions: BTreeMap<String, Region>, pub slots: Vec<Slot> }

/// "#F2D3C2" -> linear color.
pub fn hex(s: &str) -> Option<[f32; 3]> { let c = LinearRgba::from(Srgba::hex(s).ok()?); Some([c.red, c.green, c.blue]) }
fn text(v: &Value, k: &str) -> String { v[k].as_str().unwrap_or_default().to_string() }
fn texts(v: &Value) -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() }

impl Base {
    pub fn from_json(j: &Value) -> Result<Self, String> {
        let id = text(j, "id"); if id.is_empty() { return Err("base without id".into()) }
        let regions: BTreeMap<String, Region> = j["regions"].as_object().into_iter().flatten().map(|(k, r)| (k.clone(), Region {
            id: k.clone(), name: text(r, "name"), side: text(r, "side"), group: text(r, "group"), color: hex(r["color"].as_str().unwrap_or("#FF00FF")).unwrap_or([1.0, 0.0, 1.0]),
        })).collect();
        let bodies: Vec<Body> = j["bodies"].as_array().into_iter().flatten().map(|b| Body {
            id: text(b, "id"), title: text(b, "title"), height: b["height"].as_f64().unwrap_or(1.0) as f32, animations: texts(&b["animations"]), regions: texts(&b["regions"]),
        }).collect();
        if bodies.is_empty() { return Err(format!("{id}: no body")) }
        for b in &bodies { for r in &b.regions { if !regions.contains_key(r) { return Err(format!("{id}/{}: region {r} is not listed", b.id)) } } }
        Ok(Self {
            title: text(j, "title"), skin: hex(j["skin"].as_str().unwrap_or("#F2D3C2")).unwrap_or([0.9, 0.7, 0.6]), groups: texts(&j["groups"]),
            slots: j["slots"].as_array().into_iter().flatten().map(|s| Slot { id: text(s, "id"), title: text(s, "title") }).collect(),
            id, bodies, regions,
        })
    }
    pub fn body(&self, id: &str) -> Option<&Body> { self.bodies.iter().find(|b| b.id == id) }
}

/// All bases, read once from the .frand files.
#[derive(Resource, Clone)]
pub struct Bases(pub Vec<Base>);
impl Bases {
    pub fn load() -> Self {
        Self(crate::frand::bases().into_iter().filter_map(|(id, j)| Base::from_json(&j).map_err(|e| eprintln!("BASE {id}: {e}")).ok()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reads_the_real_bases() {
        let b = Bases::load(); assert!(!b.0.is_empty());
        for base in &b.0 {
            assert!(!base.groups.is_empty() && !base.slots.is_empty(), "{}", base.id);
            for body in &base.bodies { assert!(body.height > 0.5 && body.regions.len() > 10, "{}/{}", base.id, body.id); }
            for r in base.regions.values() { assert!(base.groups.contains(&r.group), "{}: {}", r.id, r.group); assert!(r.side.is_empty() || r.id.ends_with(&format!("_{}", r.side))) }
        }
    }
    #[test] fn region_not_listed_is_an_error() {
        let j = serde_json::json!({"id": "x", "bodies": [{"id": "a", "regions": ["hand_L"]}], "regions": {}});
        assert!(Base::from_json(&j).is_err());
        let j = serde_json::json!({"id": "x", "bodies": []}); assert!(Base::from_json(&j).is_err());
    }
}
