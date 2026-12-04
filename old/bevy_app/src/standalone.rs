//! The pieces, each in its .frand (frand.rs). Only what the puppet uses is loaded.
use crate::{body::{self, Body}, frand, measures::Measures, spring::Cloths, parts::{base, Catalog, Uses, Variant}, Puppet, State};
use bevy::{asset::LoadState, platform::collections::{HashMap, HashSet}, prelude::*};
use serde_json::Value;
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

/// `wait`: the puppet on screen is changing a piece. Until it arrives, the puppet stays as it was.
#[derive(Resource, Default)] pub struct Standalones { bodies: BTreeMap<String, (String, Body)>, pieces: BTreeMap<(String, String), Value>, pub wait: bool } // model -> (id, body); (slot, piece) -> piece.json
/// The body's bones, by name, and where each is with the body idle and without measures.
#[derive(Component)] pub struct Bones { pub name: HashMap<String, Entity>, pub idle: HashMap<Entity, Mat4> }
/// Has already shown up whole once.
#[derive(Component)] pub struct Full;
/// A loaded piece, child of the puppet. `step`: 0 = loading, 1 and 2 = painting, 3 = may show, FAILED = the file did not open.
#[derive(Component)] pub struct Standalone { pub owner: Entity, pub slot: String, pub piece: String, pub step: u8, pub name: String, pub skin: Option<Arc<Skin>>, pub springs: Vec<Value>, scene: Handle<bevy::world_serialization::WorldAsset> }
pub const FAILED: u8 = 9;
/// The skin the piece hides: body points, and the triangles that stay even with all three points on the list.
#[derive(Default, Debug)] pub struct Skin { points: HashSet<u32>, less: HashSet<[u32; 3]> }
impl Skin {
    pub fn load(j: &Value) -> Option<Self> {
        let n = |v: &Value| v.as_u64().map(|x| x as u32); let mut r = Self::default();
        for f in j["points"].as_array()? { r.points.extend(n(&f[0])?..=n(&f[1])?) }
        for t in j["less"].as_array()? { r.less.insert([n(&t[0])?, n(&t[1])?, n(&t[2])?]); }
        Some(r)
    }
    pub fn hide(&self, mut t: [u32; 3]) -> bool { t.iter().all(|p| self.points.contains(p)) && { t.sort(); !self.less.contains(&t) } }
}
pub fn assets() -> PathBuf { PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")) }

impl Standalones {
    pub fn load() -> Self {
        let src_files = frand::bodies(); let mut r = Self { pieces: frand::pieces(), ..Self::default() };
        for id in src_files.iter().filter(|x| x.1["model"].is_string()).map(|x| x.0) { match body::resolve(id, &src_files) { Ok(c) => { r.bodies.insert(c.model.clone().unwrap(), (id.clone(), c)); } Err(e) => eprintln!("BODY {id}: {e}") } }
        r
    }
    pub fn has(&self, slot: &str, piece: &str) -> bool { self.pieces.contains_key(&(slot.to_string(), piece.to_string())) }
    /// The piece.json.
    pub fn sheet(&self, slot: &str, piece: &str) -> Option<&Value> { self.pieces.get(&(slot.to_string(), piece.to_string())) }
    #[cfg(test)] pub fn remove(&mut self, slot: &str, piece: &str) { self.pieces.remove(&(slot.to_string(), piece.to_string())); }
    /// The body, by the name the panel uses.
    pub fn body(&self, model: &str) -> Option<&Body> { self.bodies.get(model).map(|x| &x.1) }
    /// The bodies that can be shown, in order: (name, id).
    pub fn names(&self) -> Vec<(String, String)> { let src = frand::bodies(); let mut r: Vec<_> = self.bodies.iter().map(|(n, (id, _))| (src[id]["order"].as_i64().unwrap_or(1000), n.clone(), id.clone())).collect(); r.sort(); r.into_iter().map(|x| (x.1, x.2)).collect() }
    pub fn bodies_that_accept(&self, slot: &str, serve: &[String]) -> Vec<String> { self.bodies.values().filter(|(_, c)| c.accept(slot, serve)).map(|x| x.0.clone()).collect() }
    /// The body's code, by name: male -> male_body.
    pub fn id(&self, model: &str) -> Option<&str> { self.bodies.get(model).map(|x| x.0.as_str()) }
    /// Puts the pieces in the catalog: the factory ones in their order, then the others by name.
    pub fn complete(&self, cat: &mut Catalog) {
        let mut l: Vec<_> = self.pieces.iter().collect(); l.sort_by_key(|((s, id), j)| (s, j["order"].as_i64().filter(|_| j["origin"] != "frand").unwrap_or(1000), id));
        for ((s, id), j) in l { match cat.parts.iter_mut().find(|p| p.base == *s) {
            Some(p) => if !p.variants.iter().any(|v| v.id == *id) { p.variants.push(Variant::load(j)) }
            None => eprintln!("PIECE {s}/{id}: the slot does not exist"),
        } }
        crate::drawing::complete(cat);
    }
    /// Does the piece go on this body? "none" always does.
    pub fn fits(&self, model: &str, slot: &str, piece: &str) -> bool { !self.has(base(slot), piece) || self.file(model, slot, piece).is_some() }
    /// The piece's slot and the body's code, if it fits that body.
    pub fn file(&self, model: &str, slot: &str, piece: &str) -> Option<String> {
        let slot = base(slot); // ear_L and ear_R come from the same file; each keeps only its side
        let (id, c) = self.bodies.get(model)?; let j = self.pieces.get(&(slot.to_string(), piece.to_string()))?;
        let serve: Vec<String> = j["fits"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
        c.accept(slot, &serve).then(|| format!("{slot}/{piece}/{id}"))
    }
    /// In the photo test both bodies are loaded: waits for the piece to show on all.
    pub fn missing(&self, u: &Uses, loose_set: &Query<&Standalone>) -> bool {
        u.iter().any(|(s, x)| { let n = self.bodies.keys().filter(|m| self.file(m, s, &x.piece).is_some()).count(); loose_set.iter().filter(|a| a.slot == *s && a.piece == x.piece && a.step >= 3).count() < n })
    }
}
/// Loads what is missing and removes what is left over. Old pieces only leave when all the new ones can show.
pub fn wear(mut c: Commands, mut loose_res: ResMut<Standalones>, est: Res<State>, med: Res<Measures>, srv: Res<AssetServer>, mut puppets: Query<(Entity, &Puppet, &mut Cloths, Has<Full>)>, mut loose_set: Query<(Entity, &mut Standalone, &mut Visibility)>) {
    for (_, mut a, _) in &mut loose_set {
        if a.step == 0 && let LoadState::Failed(_) = srv.load_state(&a.scene) { eprintln!("PIECE {} did not open", a.name); a.step = FAILED }
        if (1..3).contains(&a.step) { a.step += 1 }
    }
    let mut wait = false; let covered = med.cat.covered(&est.parts);
    for (owner, b, mut cloths, full) in &mut puppets {
        let wanted: Vec<(&String, &String, String)> = est.parts.iter().filter_map(|(s, u)| Some((s, &u.piece, loose_res.file(b.0, s, &u.piece)?))).collect(); let mut missing = false;
        for (s, p, src_file) in &wanted {
            match loose_set.iter().find(|(_, a, _)| a.owner == owner && a.slot == **s && a.piece == **p) {
                Some((_, a, _)) => missing |= a.step < 3,
                None => {
                    let (slot, id) = (base(s), src_file.rsplit('/').next().unwrap()); let j = frand::read_json(&frand::piece_file(slot, p), &format!("{id}.json")).unwrap_or_default(); let scene = srv.load(GltfAssetLabel::Scene(0).from_asset(frand::piece_model(slot, p, id))); missing = true;
                    c.spawn((Standalone { owner, slot: s.to_string(), piece: p.to_string(), step: 0, name: src_file.clone(), skin: Skin::load(&j["skin"]).map(Arc::new), springs: j["springs"].as_array().cloned().unwrap_or_default(), scene: scene.clone() }, WorldAssetRoot(scene), Visibility::Hidden, Transform::default(), ChildOf(owner))).observe(crate::ready);
                }
            }
        }
        if missing { wait |= full && b.0 == est.body; continue }
        for (e, a, mut v) in &mut loose_set {
            if a.owner != owner { continue }
            if wanted.iter().any(|(s, p, _)| **s == a.slot && **p == a.piece) { let new_one = if covered.iter().any(|x| x == base(&a.slot)) { Visibility::Hidden } else { Visibility::Inherited }; if a.step == 3 && *v != new_one { *v = new_one } }
            else { cloths.strip(e); c.entity(e).despawn(); }
        }
        if !full { c.entity(owner).insert(Full); }
    }
    if loose_res.wait != wait { loose_res.wait = wait }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test] fn skin_hides_only_where_it_should() {
        let p = Skin::load(&json!({"points": [[1, 3], [7, 7]], "less": [[1, 3, 7]]})).unwrap();
        assert!(p.hide([1, 2, 3]) && p.hide([7, 2, 1])); assert!(!p.hide([1, 2, 4]), "one point outside"); assert!(!p.hide([7, 1, 3]), "it is in the exceptions, in any order"); assert!(Skin::load(&Value::Null).is_none());
    }
    /// Every piece fits somewhere, and has its model for every body it fits.
    #[test] fn every_piece_has_its_models() {
        let loose_res = Standalones::load(); assert!(loose_res.pieces.len() > 60);
        for (s, id) in loose_res.pieces.keys() {
            let n: Vec<String> = frand::entries(&frand::piece_file(s, id)).into_iter().map(|x| x.0).collect(); let mut fits = 0;
            for (m, _) in crate::BODIES.iter() { if let Some(a) = loose_res.file(m, s, id) { fits += 1; let w = format!("{}.glb", a.rsplit('/').next().unwrap()); assert!(n.contains(&w), "{a}") } }
            assert!(fits > 0, "{s}/{id}");
        }
    }
    /// Nothing the app uses by default is missing.
    #[test] fn defaults_exist() { let cat = Measures::load(&crate::BODIES).cat; for p in &cat.parts { assert!(p.default_val == "none" || p.variants.iter().any(|v| v.id == p.default_val), "{}/{}", p.base, p.default_val) } }
    #[test] fn single_body_piece() {
        let mut loose_res = Standalones::load(); let mut by = |id: &str, s: &str| { loose_res.pieces.insert(("shirt".into(), id.into()), json!({"id": id, "fits": [s]})); }; by("a", "female_body"); by("b", "human_body");
        assert!(loose_res.fits("female", "shirt", "a") && !loose_res.fits("male", "shirt", "a")); for m in ["female", "male"] { assert!(loose_res.fits(m, "shirt", "b") && loose_res.fits(m, "shirt", "none")) }
    }
    #[test] fn new_piece_joins_the_catalog() {
        let mut cat = crate::Measures::load(&crate::BODIES).cat; let mut loose_res = Standalones::default(); let before = cat.part("hat").unwrap().variants.len();
        loose_res.pieces.insert(("hat".into(), "new".into()), json!({"id": "new", "name": "New", "covers": [], "fields": []})); loose_res.pieces.insert(("wing".into(), "x".into()), json!({}));
        loose_res.complete(&mut cat); loose_res.complete(&mut cat); assert_eq!(cat.part("hat").unwrap().variants.len(), before + 1); assert!(cat.part("hat").unwrap().has("new"));
    }
}
