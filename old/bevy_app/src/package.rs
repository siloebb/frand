//! A .frand that came from outside (made by blender/scripts/frand.py). Here it is opened, checked and installed, without Blender.
//! The file may come from anyone: nothing is saved before everything is checked, and the file names do not choose the place.
use crate::{frand, standalone::Standalones, importer::code, parts::{Catalog, Part}};
use serde_json::{json, Value};
use std::{collections::{BTreeMap, BTreeSet}, io::{Read, Seek}, path::Path};

const MAX_FILES: usize = 32;
const MAX_ONE: u64 = 24 << 20; // 24 MB, already unpacked
pub const MAX_TOTAL: u64 = 64 << 20;
#[derive(Debug)] pub struct Package { pub slot: String, pub id: String, pub name: String, pub fields: Vec<String>, pub photo: Option<Vec<u8>>, files: BTreeMap<String, Vec<u8>> }
/// What the app knows, to check the piece: the bones of each body it fits, by body id.
pub struct Rules<'a> { pub cat: &'a Catalog, pub loose_res: &'a Standalones, pub bones: &'a dyn Fn(&str) -> Option<BTreeSet<String>> }

fn letters(t: &str, max: usize, extra: &str) -> bool { !t.is_empty() && t.len() <= max && t.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || extra.contains(c)) }
fn txt<'a>(j: &'a Value, k: &str) -> Result<&'a str, String> { j[k].as_str().ok_or(format!("'{k}' is missing")) }
fn num(j: &Value, a: f64, z: f64, who: &str) -> Result<f64, String> { j.as_f64().filter(|x| (a..=z).contains(x)).ok_or(format!("{who} out of the ordinary")) }
fn color(j: &Value) -> bool { j.as_str().is_some_and(|t| t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit())) }
fn listing<'a>(j: &'a Value, max: usize, who: &str) -> Result<&'a Vec<Value>, String> { j.as_array().filter(|x| x.len() <= max).ok_or(format!("{who} has an error")) }

/// pieces/<slot>/<piece>.frand or drawings/<folder>/<code>.frand, inside a character.
fn piece_inside(n: &str) -> bool { let p: Vec<&str> = n.split('/').collect(); p.len() == 3 && ["pieces", "drawings"].contains(&p[0]) && letters(p[1], 40, if p[0] == "pieces" { "-" } else { "_" }) && p[2].strip_suffix(".frand").is_some_and(|x| letters(x, 30, "_")) }
/// `character`: it may have whole pieces inside. `left`: how much may still be unpacked, counting the zips inside the zip.
pub fn read_zip(r: impl Read + Seek, character: bool, left: &mut u64) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut z = zip::ZipArchive::new(r).map_err(|_| "it is not a .frand file".to_string())?; let mut v = BTreeMap::new();
    if z.len() > MAX_FILES { return Err("it has too many files".into()) }
    for i in 0..z.len() {
        let f = z.by_index(i).map_err(|_| "the file is broken".to_string())?; let n = f.name().map_err(|_| "the file is broken".to_string())?.to_string();
        // no folders, no strange names: each file must be one of the expected ones
        let simple = n.split_once('.').is_some_and(|(a, b)| letters(a, 40, "_") && (["json", "glb", "png"].contains(&b) || character && b == "txt"));
        if !f.is_file() || !(simple || character && piece_inside(&n)) { return Err(format!("unexpected file: {n}")) }
        let mut d = vec![]; f.take(MAX_ONE.min(*left) + 1).read_to_end(&mut d).map_err(|_| "the file is broken".to_string())?;
        if d.len() as u64 > MAX_ONE.min(*left) { return Err("it is too big".into()) } *left -= d.len() as u64;
        if v.insert(n.clone(), d).is_some() { return Err(format!("repeated file: {n}")) }
    }
    Ok(v)
}
/// A field like one the part already has (the eye's "iris.top") comes with the same shape; only the factory value may change. Any other must be simple.
fn check_field(c: &Value, part: &Part) -> Result<(), String> {
    let id = txt(c, "id")?;
    if let Some(d) = part.variants.iter().flat_map(|v| &v.fields).find(|d| d.id == id && d.special() && d.like(c)) {
        if txt(c, "name")?.chars().count() > 40 { return Err(format!("field '{id}': name too long")) }
        let ok = match d.kind.as_str() { "drawing" => c["default"].as_str().is_some_and(|x| d.options.iter().any(|o| o == x)), "number" => num(&c["default"], d.limits.0 as f64, d.limits.1 as f64, id).is_ok(), "optional_color" => c["default"].is_null() || color(&c["default"]), _ => color(&c["default"]) };
        return if ok { Ok(()) } else { Err(format!("field '{id}': wrong value")) }
    }
    if !letters(id, 40, "_-") || id == "piece" { return Err("field with a wrong code".into()) }
    let e = |x: &str| format!("field '{id}': {x}"); if txt(c, "name")?.chars().count() > 40 { return Err(e("name too long")) }
    if c["palette"] == json!(true) || c["group"].as_array().is_some_and(|g| !g.is_empty()) { return Err(e("type that cannot be imported yet")) }
    if !listing(&c["targets"], 16, "targets")?.iter().all(|a| a.as_str().is_some_and(|a| letters(a, 60, "-"))) { return Err(e("wrong target")) }
    match c.get("follows") { None | Some(Value::Null) => {} Some(Value::String(s)) if s.is_empty() || letters(s, 60, "-_.") => {} _ => return Err(e("wrong 'follows'")) }
    let channel = c.get("channel").and_then(Value::as_str).unwrap_or("");
    match (txt(c, "kind")?, channel) {
        ("color", "color") if color(&c["default"]) => Ok(()),
        ("optional_color", "color") if (c["default"].is_null() || color(&c["default"])) && color(&c["on"]) => Ok(()),
        ("number", "motion") => { let (a, z) = (num(&c["min"], -100.0, 100.0, id)?, num(&c["max"], -100.0, 100.0, id)?); if a > z { return Err(e("wrong limits")) } num(&c["default"], a, z, id).map(|_| ()) }
        ("color" | "optional_color" | "number", _) => Err(e("wrong value")),
        _ => Err(e("type that cannot be imported yet")),
    }
}
/// The piece's .glb: fully self-contained, with the mesh under the right name and only bones the body has. Returns the spring bones.
fn check_glb(d: &[u8], slots: &[String], id: &str, bones: &BTreeSet<String>) -> Result<BTreeSet<String>, String> {
    let u = |i: usize| d.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    if d.get(..4) != Some(b"glTF") || u(16) != Some(0x4E4F534A) { return Err("broken model".into()) }
    let j: Value = u(12).and_then(|n| d.get(20..20usize.checked_add(n)?)).and_then(|b| serde_json::from_slice(b).ok()).ok_or("broken model")?;
    let empty = vec![]; let l = |k: &str| j[k].as_array().unwrap_or(&empty);
    if l("buffers").iter().chain(l("images")).any(|x| x.get("uri").is_some()) { return Err("the model points to other files".into()) }
    if !l("animations").is_empty() || l("nodes").len() > 2000 || l("skins").len() > 8 { return Err("model with too much in it".into()) }
    let name = |i: &Value| i.as_u64().and_then(|i| l("nodes").get(i as usize)).and_then(|n| n["name"].as_str());
    let mesh_list: BTreeSet<&str> = l("nodes").iter().filter(|n| n.get("mesh").is_some()).filter_map(|n| n["name"].as_str()).collect();
    let wanted: BTreeSet<String> = slots.iter().map(|s| format!("{s}__{id}")).collect(); if mesh_list.len() != wanted.len() || !mesh_list.iter().all(|m| wanted.contains(*m)) { return Err("the model's meshes are not this piece's".into()) }
    if l("nodes").iter().any(|n| n.get("mesh").is_some() != n.get("skin").is_some()) { return Err("mesh without bones".into()) }
    for s in l("skins") { for o in s["joints"].as_array().ok_or("broken model")? { let n = name(o).ok_or("broken model")?; if !n.starts_with("spring_") && !bones.contains(n) { return Err(format!("uses bone '{n}', which the body does not have")) } } }
    Ok(l("nodes").iter().filter_map(|n| n["name"].as_str()).filter(|n| n.starts_with("spring_")).map(str::to_string).collect())
}
/// Sway and hidden skin. spring.rs trusts these numbers, so nothing gets through here unchecked.
fn check_body(j: &Value, bones: &BTreeSet<String>, springs: &BTreeSet<String>) -> Result<(), String> {
    if let Some(m) = j.get("springs") { for m in listing(m, 16, "sway")? {
        num(&m["freq"], 0.05, 20.0, "sway")?; num(&m["damping"], 0.0, 5.0, "sway")?; num(&m["cone"], 0.0, 180.0, "sway")?;
        let cs = listing(&m["chains"], 64, "sway")?; let tam: Vec<usize> = cs.iter().map(|c| c.as_array().map_or(0, Vec::len)).collect();
        if cs.is_empty() || tam.iter().any(|n| !(2..=32).contains(n)) { return Err("sway chain with an error".into()) }
        for e in cs.iter().flat_map(|c| c.as_array().unwrap()) {
            if !e["bone"].as_str().is_some_and(|o| springs.contains(o)) { return Err("sway with a bone that does not exist".into()) } num(&e["radius"], 0.0, 1.0, "sway")?;
            let s = e["follows"].as_object().filter(|s| !s.is_empty() && s.len() <= 16).ok_or("sway with an error")?; let mut t = 0.0;
            for (o, w) in s { if !bones.contains(o) { return Err(format!("the sway follows bone '{o}', which the body does not have")) } t += num(w, 0.0, 1.0, "sway")? }
            if !(0.9..=1.1).contains(&t) { return Err("sway with wrong weights".into()) }
        }
        match m.get("leaf") { None | Some(Value::Null) => {} Some(f) => for (k, x) in listing(f, cs.len(), "sway")?.iter().enumerate() { if x.is_null() { continue }
            let v = x[0].as_u64().filter(|v| (*v as usize) < cs.len()).ok_or("sway with a wrong neighbor")? as usize; num(&x[1], 0.0, 2.0, "sway")?; if tam[v] < tam[k] { return Err("sway with a wrong neighbor".into()) }
        } }
    } }
    if let Some(p) = j.get("skin") {
        let n = |v: &Value| v.as_u64().filter(|x| *x <= 100_000);
        for f in listing(&p["points"], 20_000, "skin")? { if f.as_array().is_none_or(|x| x.len() != 2) || n(&f[0]).zip(n(&f[1])).is_none_or(|(a, b)| a > b) { return Err("skin with an error".into()) } }
        for t in listing(&p["less"], 20_000, "skin")? { if t.as_array().is_none_or(|x| x.len() != 3 || x.iter().any(|v| n(v).is_none())) { return Err("skin with an error".into()) } }
    }
    Ok(())
}
/// Only opens small photos.
pub fn photo_ok(d: &[u8]) -> bool { let u = |i: usize| d.get(i..i + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap())); d.starts_with(b"\x89PNG\r\n\x1a\n") && [u(16), u(20)].iter().all(|x| x.is_some_and(|x| (1..=1024).contains(&x))) }

pub fn opens(r: impl Read + Seek, rules: &Rules, left: &mut u64) -> Result<Package, String> {
    let mut files = read_zip(r, false, left)?; let j: Value = files.get("piece.json").and_then(|d| serde_json::from_slice(d).ok()).ok_or("piece.json is missing or has an error")?;
    match j["file_format"].as_u64() { Some(1) => {} Some(n) if n > 1 => return Err("it was made for a newer version of the app".into()), _ => return Err("the format number is missing".into()) }
    let (slot, id, name) = (txt(&j, "slot")?, txt(&j, "id")?, txt(&j, "name")?.trim());
    if id.is_empty() || id.len() > 30 || code(id) != id || id == "none" { return Err("wrong piece code".into()) } if name.is_empty() || name.chars().count() > 40 { return Err("wrong piece name".into()) }
    let part = rules.cat.part(slot).ok_or(format!("the app has no place for '{slot}'"))?;
    // the paints are found by part and code: two parts may use the same code
    if part.has(id) { return Err(format!("there is already a piece with the code '{id}'")) }
    if !listing(&j["covers"], 16, "covers")?.iter().all(|x| x.as_str().is_some_and(|x| letters(x, 40, "_-"))) { return Err("'covers' has an error".into()) }
    if j.get("credit").is_some_and(|c| c.as_str().is_none_or(|c| c.chars().count() > 400)) { return Err("'credit' has an error".into()) }
    let serve: Vec<String> = listing(&j["fits"], 16, "fits")?.iter().map(|x| x.as_str().filter(|x| letters(x, 40, "_")).map(str::to_string).ok_or("'fits' has an error")).collect::<Result<_, _>>()?;
    let cs = listing(&j["fields"], 32, "fields")?; let mut seen = BTreeSet::new(); for c in cs { check_field(c, part)?; if !seen.insert(c["id"].as_str()) { return Err("repeated field".into()) } }
    let bodies = rules.loose_res.bodies_that_accept(slot, &serve); if bodies.is_empty() { return Err("it fits no body in the app".into()) }
    let mut used: BTreeSet<String> = ["piece.json", "original.glb", "photo.png"].map(String::from).into();
    for c in &bodies {
        let bones = (rules.bones)(c).ok_or(format!("could not read body {c}"))?; let glb = files.get(&format!("{c}.glb")).ok_or(format!("the version for {c} is missing"))?;
        let springs = check_glb(glb, &part.slots(), id, &bones).map_err(|e| format!("{c}: {e}"))?;
        if let Some(d) = files.get(&format!("{c}.json")) { let x: Value = serde_json::from_slice(d).map_err(|_| format!("{c}.json has an error"))?; check_body(&x, &bones, &springs).map_err(|e| format!("{c}: {e}"))?; }
        used.extend([format!("{c}.glb"), format!("{c}.json")]);
    }
    files.retain(|n, _| used.contains(n)); // the rest is not saved
    let photo = files.get("photo.png").filter(|d| photo_ok(d)).cloned(); if photo.is_none() { files.remove("photo.png"); }
    let fields = cs.iter().filter_map(|c| c["name"].as_str().map(str::to_string)).collect(); let (slot, id, name) = (slot.to_string(), id.to_string(), name.to_string());
    let mut j = j; j["origin"] = json!("frand"); files.insert("piece.json".into(), (serde_json::to_string_pretty(&j).unwrap() + "\n").into_bytes());
    Ok(Package { slot, id, name, fields, photo, files })
}
impl Package {
    /// Saves only what was checked, as a .frand in the pieces folder.
    pub fn install(&self, pieces: &Path) -> Result<(), String> {
        let dest = pieces.join(&self.slot).join(format!("{}.{}", self.id, frand::EXT)); if dest.exists() { return Err("there is already a piece with that code".into()) }
        frand::write(&dest, &self.files)
    }
}
/// The body's bones, read from its file.
pub fn bones_of(body: &str) -> Option<BTreeSet<String>> {
    let d = frand::read(&frand::body_file(body), "body.glb")?; let n = u32::from_le_bytes(d.get(12..16)?.try_into().ok()?) as usize; let j: Value = serde_json::from_slice(d.get(20..20 + n)?).ok()?;
    Some(j["nodes"].as_array()?.iter().filter(|n| n.get("mesh").is_none()).filter_map(|n| n["name"].as_str()).filter(|n| !n.starts_with("spring_")).map(str::to_string).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::{Cursor, Write}};
    fn makes(a: &[(&str, Vec<u8>)]) -> Cursor<Vec<u8>> { let mut z = zip::ZipWriter::new(Cursor::new(vec![])); for (n, d) in a { z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(d).unwrap(); } let mut c = z.finish().unwrap(); c.set_position(0); c }
    fn glb(j: Value) -> Vec<u8> { let mut t = serde_json::to_vec(&j).unwrap(); while !t.len().is_multiple_of(4) { t.push(b' ') } let mut r = b"glTF".to_vec(); for x in [2u32, 20 + t.len() as u32, t.len() as u32, 0x4E4F534A] { r.extend(x.to_le_bytes()) } r.extend(t); r }
    fn mesh() -> Value { json!({"nodes": [{"name": "Head"}, {"name": "spring_a"}, {"name": "back__new", "mesh": 0, "skin": 0}], "skins": [{"joints": [0, 1]}]}) }
    fn piece() -> Value { json!({"file_format": 1, "slot": "back", "id": "new", "name": "New", "covers": [], "fits": ["human_body"], "fields": [{"id": "color", "name": "Color", "kind": "color", "channel": "color", "default": "#FF0000", "targets": ["fabric"], "group": [], "palette": false}]}) }
    fn spring() -> Value { let e = json!({"bone": "spring_a", "radius": 0.01, "follows": {"Head": 1.0}}); json!({"springs": [{"freq": 1.0, "damping": 0.4, "cone": 30, "leaf": [null], "chains": [[e, e]]}], "skin": {"points": [[1, 4]], "less": [[1, 2, 3]]}}) }
    fn opens_(j: &Value, m: Vec<u8>, c: &Value, more: &[(&str, Vec<u8>)]) -> Result<Package, String> {
        let mut a = vec![("piece.json", j.to_string().into_bytes()), ("male_body.glb", m.clone()), ("female_body.glb", m), ("male_body.json", c.to_string().into_bytes())]; a.extend_from_slice(more); open_zip(makes(&a))
    }
    fn open_zip(c: Cursor<Vec<u8>>) -> Result<Package, String> { let cat = crate::Measures::load(&crate::BODIES).cat; let loose_res = Standalones::load(); opens(c, &Rules { cat: &cat, loose_res: &loose_res, bones: &|_| Some(["Head".to_string()].into()) }, &mut MAX_TOTAL.clone()) }
    fn error(j: Value) -> String { opens_(&j, glb(mesh()), &spring(), &[]).unwrap_err() }
    fn with(p: &str, v: Value) -> Value { let mut j = piece(); let (a, k) = p.rsplit_once('/').unwrap(); j.pointer_mut(a).unwrap()[k] = v; j }
    #[test] fn good_one_opens_and_installs() {
        let p = opens_(&piece(), glb(mesh()), &spring(), &[("original.glb", vec![1]), ("extra.png", vec![2])]).unwrap(); assert_eq!((p.slot.as_str(), p.id.as_str(), p.fields.len()), ("back", "new", 1));
        let d = std::env::temp_dir().join(format!("frand_test_{}", std::process::id())); let _ = fs::remove_dir_all(&d); p.install(&d).unwrap();
        let f = d.join("back/new.frand"); let mut n: Vec<String> = frand::entries(&f).into_iter().map(|x| x.0).collect(); n.sort(); assert_eq!(n, ["female_body.glb", "male_body.glb", "male_body.json", "original.glb", "piece.json"], "the extra does not get in");
        assert_eq!(frand::read_json(&f, "piece.json").unwrap()["origin"], "frand"); assert!(p.install(&d).is_err(), "does not overwrite"); assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "nothing is left over"); fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn file_name_cannot_escape_the_folder() {
        for n in ["../x.json", "/tmp/x.json", "a/b.json", "..\\x.json", "C:x.json", "x.exe", "x", ".json", "a.b.json", "A.json"] { let e = opens_(&piece(), glb(mesh()), &spring(), &[(n, vec![1])]).unwrap_err(); assert!(e.contains("unexpected"), "{n}: {e}") }
    }
    #[test] fn too_big_for() { let e = opens_(&piece(), glb(mesh()), &spring(), &[("photo.png", vec![0; MAX_ONE as usize + 10])]).unwrap_err(); assert!(e.contains("big"), "{e}"); let m: Vec<(String, Vec<u8>)> = (0..40).map(|i| (format!("a{i}.png"), vec![])).collect(); let m: Vec<(&str, Vec<u8>)> = m.iter().map(|x| (x.0.as_str(), x.1.clone())).collect(); assert!(opens_(&piece(), glb(mesh()), &spring(), &m).unwrap_err().contains("too many")); }
    #[test] fn junk_does_not_open() { for d in [vec![], b"hi".to_vec(), b"PK\x03\x04junk".to_vec()] { assert!(open_zip(Cursor::new(d)).unwrap_err().contains(".frand")) } assert!(open_zip(makes(&[("piece.json", b"{".to_vec())])).unwrap_err().contains("piece.json")); assert!(open_zip(makes(&[])).is_err()); }
    #[test] fn wrong_piece_json() {
        for (p, v, wanted) in [("/file_format", json!(2), "newer"), ("/file_format", json!("x"), "format"), ("/slot", json!("wing"), "place"), ("/id", json!("../x"), "code"), ("/id", json!("cape"), "already"), ("/name", json!(""), "name"), ("/fits", json!([]), "no body"), ("/fits", json!("x"), "fits"), ("/covers", json!([1]), "covers"), ("/fields", json!({}), "fields"),
            ("/fields/0/kind", json!("drawing"), "yet"), ("/fields/0/default", json!("red"), "value"), ("/fields/0/default", json!("#ÉÉÉ"), "value"), ("/fields/0/id", json!("piece"), "code"), ("/fields/0/palette", json!(true), "yet"), ("/fields/0/targets", json!(["A B"]), "target"), ("/fields/0/follows", json!(3), "follows")] { let e = error(with(p, v)); assert!(e.contains(wanted), "{p}: {e}") }
    }
    #[test] fn wrong_model() {
        let e = |j: Value| opens_(&piece(), glb(j), &spring(), &[]).unwrap_err(); let change = |p: &str, v: Value| { let mut j = mesh(); *j.pointer_mut(p).unwrap() = v; j };
        assert!(e(change("/nodes/0/name", json!("Wing"))).contains("bone 'Wing'")); assert!(e(change("/nodes/2/name", json!("eye_L__x"))).contains("meshes")); assert!(e(change("/skins/0/joints", json!([99]))).contains("broken"));
        let mut j = mesh(); j["buffers"] = json!([{"uri": "../x.bin"}]); assert!(e(j).contains("other files")); assert!(opens_(&piece(), b"glTF".to_vec(), &spring(), &[]).unwrap_err().contains("broken")); let mut g = glb(mesh()); g[12] = 255; g[13] = 255; g[14] = 255; g[15] = 255; assert!(opens_(&piece(), g, &spring(), &[]).is_err());
    }
    #[test] fn wrong_sway() {
        let e = |p: &str, v: Value| { let mut j = spring(); *j.pointer_mut(p).unwrap() = v; opens_(&piece(), glb(mesh()), &j, &[]).unwrap_err() };
        for (p, v) in [("/springs/0/freq", json!(0)), ("/springs/0/freq", json!("x")), ("/springs/0/chains", json!([])), ("/springs/0/chains/0", json!([])), ("/springs/0/chains/0/0/bone", json!("spring_z")), ("/springs/0/chains/0/0/follows", json!({"Wing": 1.0})), ("/springs/0/chains/0/0/follows", json!({})), ("/springs/0/chains/0/0/radius", json!(-1)), ("/springs/0/leaf", json!([[7, 0.1]])), ("/skin/points", json!([[1, 4000000000u64]])), ("/skin/points", json!([[9, 1]])), ("/skin/less", json!([[1, 2]]))] { e(p, v); }
    }
    /// When copying from the zip, one file fewer in one of the bodies shows up as missing.
    #[test] fn one_body_missing() { let e = open_zip(makes(&[("piece.json", piece().to_string().into_bytes()), ("male_body.glb", glb(mesh()))])).unwrap_err(); assert!(e.contains("the version"), "{e}"); let mut j = piece(); j["fits"] = json!(["male_body"]); assert!(open_zip(makes(&[("piece.json", j.to_string().into_bytes()), ("male_body.glb", glb(mesh()))])).is_ok(), "only for one body"); }
}
