//! The finished character in one .vrm (VRM 1.0): the avatar format of VRoid and of streaming programs.
//! It is the same .glb (glb.rs) plus what the format asks for: names of the bones, T pose, expressions, sway, cel shading and use permissions.
//! What ties our names to the format's is in assets/vrm.json: nothing here knows "arm" or "smile".
//! Our sway and cel shading are translated to the format's own: the result is close, not the same.
use crate::{cel, expression::{self, Look}, glb::{self, Bone, Finished}, measures::Measures, standalone::Standalones, State};
use bevy::prelude::*;
use serde_json::{json, Map, Value};
use std::{collections::BTreeMap, sync::LazyLock};

pub const EXT: &str = "vrm";
static RULES: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../assets/vrm.json")).expect("vrm.json"));
/// In the format each joint is pulled towards the one above it, and not towards the body: a chain adds up the swings of all its joints. So it is firmer and more damped than ours.
const FIRM: f32 = 2.0;
const CALM: f32 = 0.7;
const FRAME: f32 = 1.0 / 60.0; // the format's sway depends on the frame rate; programs run it at 60

pub fn build(est: &State, med: &Measures, loose_res: &Standalones) -> Result<Vec<u8>, String> {
    let mut f = glb::make(est, med, loose_res)?; f.curves.clear(); f.weights.clear(); // the program moves it: no animation, neutral face
    let rest = t_pose(&f.bones, &RULES["t_pose"]); let (mut j, bin) = f.json(&est.name, &rest);
    faces_apart(&mut j); toon(&mut j, &est.cel);
    let vrm = json!({"specVersion": "1.0", "meta": meta(est, &f), "humanoid": humanoid(&f.bones)?, "expressions": expressions(&j, &est.face, med), "lookAt": look_at(&f)?});
    let mut used = vec!["VRMC_vrm"]; let mut ext = Map::from_iter([("VRMC_vrm".to_string(), vrm)]);
    if let Some(s) = springs(&f) { used.extend(["VRMC_springBone", "VRMC_springBone_limit"]); ext.insert("VRMC_springBone".into(), s); }
    if est.cel.on { used.push("VRMC_materials_mtoon") }
    j["extensionsUsed"] = json!(used); j["extensions"] = Value::Object(ext); Ok(glb::pack(&j, &bin))
}
fn find(bones: &[Bone], n: &str) -> Option<usize> { bones.iter().position(|b| b.name == n) }
fn v3(v: &Value) -> Option<Vec3> { Some(Vec3::new(v[0].as_f64()? as f32, v[1].as_f64()? as f32, v[2].as_f64()? as f32)) }

/// Where each bone is with the arms open: (turn, place) in the world. Each rule turns a bone, and all that hangs from it, until it points where it should.
/// "forward" is for the feet: level as they were, toes to the front. The mesh does not change; only the bones rest in another place.
fn t_pose(bones: &[Bone], rules: &Value) -> Vec<(Quat, Vec3)> {
    let mut r: Vec<(Quat, Vec3)> = bones.iter().map(|b| (b.turn, b.place)).collect(); let mut ground: Option<f32> = None;
    for x in rules.as_array().into_iter().flatten() {
        let (Some(a), Some(b)) = (find(bones, x[0].as_str().unwrap_or("")), find(bones, x[1].as_str().unwrap_or(""))) else { continue };
        let below: Vec<usize> = (0..bones.len()).filter(|i| std::iter::successors(Some(*i), |k| bones[*k].parent).any(|k| k == a)).collect(); let at = r[a].1;
        let spin = |r: &mut Vec<(Quat, Vec3)>, q: Quat| for i in &below { r[*i] = ((q * r[*i].0).normalize(), at + q * (r[*i].1 - at)) };
        match v3(&x[2]) {
            Some(to) => { let d = (r[b].1 - at).normalize_or(to.normalize()); spin(&mut r, Quat::from_rotation_arc(d, to.normalize())) }
            None => {
                let q = bones[a].turn * r[a].0.inverse(); spin(&mut r, q); let d = r[b].1 - at; spin(&mut r, Quat::from_rotation_y(-d.x.atan2(d.z)));
                let sinks = at.y - bones[a].place.y; ground = Some(ground.map_or(sinks, |g| g.min(sinks)));
            }
        }
    }
    if let Some(g) = ground { for (b, x) in bones.iter().zip(&mut r) { if b.parent.is_some() { x.1.y -= g } } } // straight legs are longer: the feet stay on the ground
    r
}
fn humanoid(bones: &[Bone]) -> Result<Value, String> {
    let mut r = Map::new();
    for (k, n) in RULES["bones"].as_object().into_iter().flatten() { r.insert(k.clone(), json!({"node": find(bones, n.as_str().unwrap_or("")).ok_or(format!("the body does not have bone {n}"))?})); }
    Ok(json!({"humanBones": r}))
}
fn meta(est: &State, f: &Finished) -> Value {
    let or = |t: &str, d: &str| if t.trim().is_empty() { d.to_string() } else { t.trim().to_string() };
    let mut m = RULES["meta"].clone(); m["name"] = json!(or(&est.name, "character")); m["authors"] = json!([or(&est.author, "unknown")]); if !f.credits.is_empty() { m["thirdPartyLicenses"] = json!(f.credits.join("\n")) } m
}
/// Which shape keys a face moves, and how much: where each one is in the file.
fn binds(j: &Value, face: &Look, med: &Measures) -> Vec<Value> {
    let mut r = vec![];
    for (n, x) in j["nodes"].as_array().into_iter().flatten().enumerate() {
        let Some(m) = x["mesh"].as_u64() else { continue };
        for (i, k) in j["meshes"][m as usize]["extras"]["targetNames"].as_array().into_iter().flatten().enumerate() { let w = expression::weight(k.as_str().unwrap_or(""), face, &med.expressions); if w > 0.0 { r.push(json!({"node": n, "index": i, "weight": w})) } }
    }
    r
}
/// The format's faces, then all of ours it does not have. "neutral" is the face chosen in the app.
fn expressions(j: &Value, chosen: &Look, med: &Measures) -> Value {
    let ex = &med.expressions; let starts = |k: &str, l: &str| RULES["override_blink"][l].as_array().into_iter().flatten().any(|p| k.starts_with(p.as_str().unwrap_or("?")));
    let make = |f: &Look| { let blink = ["block", "blend"].into_iter().find(|l| f.keys().any(|k| ex.from_expression(k) && starts(k, l))).unwrap_or("none"); json!({"isBinary": false, "morphTargetBinds": binds(j, f, med), "overrideBlink": blink, "overrideLookAt": "none", "overrideMouth": "none"}) };
    let (mut preset, mut custom, mut taken) = (Map::new(), Map::new(), vec!["neutral"]);
    for (k, v) in RULES["expressions"].as_object().into_iter().flatten() {
        let face = match v { Value::String(p) => { taken.push(p); ex.presets.get(p).cloned() } o => serde_json::from_value::<Look>(o.clone()).ok() };
        if let Some(f) = face { preset.insert(k.clone(), make(&f)); }
    }
    preset.insert("neutral".into(), make(&ex.clean(chosen)));
    for (k, f) in &ex.presets { if !taken.contains(&k.as_str()) && !preset.contains_key(k) { custom.insert(k.clone(), make(f)); } }
    json!({"preset": preset, "custom": custom})
}
/// The eyes follow something by the gaze shape keys. The reference point is the middle of what those keys move.
fn look_at(f: &Finished) -> Result<Value, String> {
    let head = RULES["bones"]["head"].as_str().and_then(|n| find(&f.bones, n)).ok_or("the body does not have a head")?; let keys: Vec<&String> = RULES["expressions"]["lookLeft"].as_object().into_iter().flatten().map(|x| x.0).collect();
    let pts: Vec<Vec3> = f.shapes.iter().flat_map(|s| s.chunks.values().flat_map(|c| s.keys.iter().zip(&c.keys)).filter(|(k, _)| keys.contains(k)).flat_map(|(_, d)| d.0.iter()).zip(s.chunks.values().flat_map(|c| &c.pos))).filter(|(d, _)| d.length() > 1e-5).map(|x| *x.1).collect();
    let mid = pts.iter().copied().reduce(Vec3::min).zip(pts.iter().copied().reduce(Vec3::max)).map_or(f.bones[head].place, |(a, b)| (a + b) / 2.0); let map = json!({"inputMaxValue": 45.0, "outputScale": 1.0});
    Ok(json!({"type": "expression", "offsetFromHeadBone": (f.bones[head].turn.inverse() * (mid - f.bones[head].place)).to_array(), "rangeMapHorizontalInner": map, "rangeMapHorizontalOuter": map, "rangeMapVerticalDown": map, "rangeMapVerticalUp": map}))
}
/// Meshes with shape keys get their own materials, without outline: where the face moves, the line would poke through.
fn faces_apart(j: &mut Value) {
    let mats = j["materials"].as_array().cloned().unwrap_or_default(); let mut new: Vec<Value> = vec![]; let mut to: BTreeMap<u64, usize> = default();
    for m in j["meshes"].as_array_mut().into_iter().flatten() { for p in m["primitives"].as_array_mut().into_iter().flatten().filter(|p| !p["targets"].is_null()) {
        let Some(k) = p["material"].as_u64() else { continue };
        let n = *to.entry(k).or_insert_with(|| { let mut c = mats[k as usize].clone(); c["name"] = json!(format!("{}_face", c["name"].as_str().unwrap_or(""))); new.push(c); mats.len() + new.len() - 1 }); p["material"] = json!(n);
    } }
    // the ones nobody uses any more leave
    let all: Vec<Value> = mats.into_iter().chain(new).collect(); let mut keep: Vec<usize> = vec![];
    for m in j["meshes"].as_array_mut().into_iter().flatten() { for p in m["primitives"].as_array_mut().into_iter().flatten() { let Some(k) = p["material"].as_u64().map(|x| x as usize) else { continue }; let at = keep.iter().position(|x| *x == k).unwrap_or_else(|| { keep.push(k); keep.len() - 1 }); p["material"] = json!(at) } }
    j["materials"] = keep.into_iter().map(|k| all[k].clone()).collect();
}
/// The app's cel shading, in the format's words (MToon). Eyes and mouth have no shadow.
fn toon(j: &mut Value, k: &crate::Cel) {
    if !k.on { return }
    for m in j["materials"].as_array_mut().into_iter().flatten() {
        let n = m["name"].as_str().unwrap_or("").to_string(); let pbr = &m["pbrMetallicRoughness"]; let tex = pbr["baseColorTexture"].clone(); let c = v3(&pbr["baseColorFactor"]).unwrap_or(Vec3::ONE); let color = LinearRgba::rgb(c.x, c.y, c.z);
        let flat = n.starts_with("palette_") || !(n.starts_with("skin") || n.starts_with("fabric_")); let shade = if flat { color } else { cel::shadow(color, k) };
        // the app: light where dot * 0.5 + 0.5 passes `cut`, in a band of `softness` to each side
        let mut t = json!({"specVersion": "1.0", "shadeColorFactor": [shade.red, shade.green, shade.blue], "shadingShiftFactor": if flat { 0.0 } else { 1.0 - 2.0 * k.cut }, "shadingToonyFactor": if flat { 0.9 } else { (1.0 - 2.0 * k.softness).clamp(0.0, 0.99) }, "giEqualizationFactor": 0.9});
        if !tex.is_null() { t["shadeMultiplyTexture"] = tex.clone() }
        if !flat && !n.ends_with("_face") && k.outline > 0.05 {
            let l = if tex.is_null() || !k.own_line { cel::line(color, k) } else { LinearRgba::rgb(color.red, color.green, color.blue) * (0.10 + k.line_light).powi(3) };
            t["outlineWidthMode"] = json!("worldCoordinates"); t["outlineWidthFactor"] = json!(k.outline * 0.001); t["outlineColorFactor"] = json!([l.red, l.green, l.blue]); t["outlineLightingMixFactor"] = json!(0.0); // 1 mm for each pixel
        }
        m["extensions"] = json!({"VRMC_materials_mtoon": t});
    }
}
/// The sway. In the format each joint is pulled to its rest place at a speed, not by a spring: this is the speed that gives a spring's rhythm.
/// The limit of each joint's turn is an extension of the format: programs that do not know it skip it.
fn springs(f: &Finished) -> Option<Value> {
    let colliders: Vec<Value> = f.colliders.iter().map(|c| { let b = &f.bones[c.bone]; let l = |p: Vec3| (b.turn.inverse() * (p - b.place)).to_array(); json!({"node": c.bone, "shape": {"capsule": {"offset": l(c.from), "tail": l(c.until), "radius": c.radius}}}) }).collect();
    let groups: Vec<Value> = f.colliders.iter().enumerate().map(|(i, c)| json!({"name": f.bones[c.bone].name, "colliders": [i]})).collect(); let mut r = vec![];
    for s in f.springs.iter().filter(|s| s.motion > 0.01) { for chain in &s.chains {
        let at = |k: usize| f.bones[chain[k].0].place; let near = |c: &glb::Collider, p: Vec3| { let d = c.until - c.from; (p - (c.from + d * ((p - c.from).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0))).length() };
        // like the app: nothing may push a lock that is at rest. What already touches it stays out, and the thickness fits the gap
        let hits: Vec<usize> = (0..f.colliders.len()).filter(|i| { let c = &f.colliders[*i]; (!c.arm || s.legs || !c.leg) && (1..chain.len()).all(|k| near(c, at(k)) > c.radius + 0.001) }).collect();
        let gap = |k: usize| hits.iter().map(|i| near(&f.colliders[*i], at(k)) - f.colliders[*i].radius).fold(f32::MAX, f32::min); let w = FIRM * std::f32::consts::TAU * s.freq / s.motion.max(0.2).sqrt();
        // the app's cone counts from the body; here each joint only has its part of it, the first one the largest
        let total = (s.cone * s.motion.max(1.0)).min(80.0).to_radians(); let cone = |k: usize| if chain.len() < 3 { total } else if k == 0 { total * 0.6 } else { total * 0.4 / (chain.len() - 2) as f32 };
        let joints: Vec<Value> = (0..chain.len()).map(|k| { let n = (k + 1).min(chain.len() - 1); let l = if n > k { at(n).distance(at(k)) } else { 0.0 };
            let mut j = json!({"node": chain[k].0, "hitRadius": if n > k { chain[n].1.min(gap(n)).max(0.0) } else { 0.0 }, "stiffness": w * w * l * FRAME, "gravityPower": 0.0, "gravityDir": [0.0, -1.0, 0.0], "dragForce": (2.0 * s.damping.max(CALM) * w * FRAME).clamp(0.0, 1.0)}); if n > k { j["extensions"] = json!({"VRMC_springBone_limit": {"specVersion": "1.0", "limit": {"cone": {"angle": cone(k)}}}}) } j }).collect();
        r.push(json!({"name": f.bones[chain[0].0].name, "joints": joints, "colliderGroups": hits}));
    } }
    (!r.is_empty()).then(|| json!({"specVersion": "1.0", "colliders": colliders, "colliderGroups": groups, "springs": r}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glb::{tests::{app, valid}, Src};
    use std::collections::{BTreeSet, HashMap};
    fn node(v: &Value) -> usize { v.as_u64().unwrap() as usize }
    fn arr(v: &Value) -> &Vec<Value> { v.as_array().unwrap() }
    /// What the format asks for, whatever the character.
    fn check(d: &[u8], who: &str) -> Src {
        let g = valid(d, who); let (j, e) = (&g.j, &g.j["extensions"]); let v = &e["VRMC_vrm"]; assert!(j["animations"].is_null());
        assert_eq!(v["specVersion"], "1.0"); assert_eq!(v["meta"]["licenseUrl"], "https://vrm.dev/licenses/1.0/"); assert!(v["meta"]["authors"][0].as_str().is_some_and(|x| !x.is_empty()) && v["meta"]["name"].as_str().is_some_and(|x| !x.is_empty()));
        let bones = v["humanoid"]["humanBones"].as_object().unwrap(); let at: BTreeSet<usize> = bones.values().map(|b| node(&b["node"])).collect(); assert_eq!(at.len(), bones.len());
        for n in ["hips", "spine", "head", "leftUpperLeg", "leftLowerLeg", "leftFoot", "rightUpperLeg", "rightLowerLeg", "rightFoot", "leftUpperArm", "leftLowerArm", "leftHand", "rightUpperArm", "rightLowerArm", "rightHand"] { assert!(bones.contains_key(n), "{n}") }
        // T pose, facing +Z
        let w = g.places(|i| g.nodes[i].t); let p = |n: &str| w[node(&bones[n]["node"])].w_axis.truncate(); let points = |a: &str, b: &str, to: Vec3| { let d = (p(b) - p(a)).normalize(); assert!(d.dot(to.normalize()) > 0.9999, "{who}: {a} {b} {d}") };
        for (s, x) in [("left", Vec3::X), ("right", Vec3::NEG_X)] { let n = |b: &str| format!("{s}{b}");
            for (a, b) in [("UpperArm", "LowerArm"), ("LowerArm", "Hand"), ("Hand", "MiddleProximal"), ("IndexProximal", "IndexIntermediate"), ("IndexIntermediate", "IndexDistal"), ("LittleIntermediate", "LittleDistal")] { points(&n(a), &n(b), x) }
            points(&n("ThumbMetacarpal"), &n("ThumbProximal"), x + Vec3::Z); points(&n("UpperLeg"), &n("LowerLeg"), Vec3::NEG_Y); points(&n("LowerLeg"), &n("Foot"), Vec3::NEG_Y);
            let t = p(&n("Toes")) - p(&n("Foot")); assert!(t.x.abs() < 1e-4 && t.z > 0.0, "{who}: {t}"); let k = (p(&n("IndexProximal")) - p(&n("LittleProximal"))).normalize(); assert!(k.z > 0.9, "{who}: the palm should face down: {k}"); // index in front of the little finger
        }
        // faces: every key exists, and each face moves something
        let ex = &v["expressions"]; for k in ["happy", "angry", "sad", "relaxed", "surprised", "aa", "ih", "ou", "ee", "oh", "blink", "blinkLeft", "blinkRight", "lookUp", "lookDown", "lookLeft", "lookRight", "neutral"] { assert!(!ex["preset"][k].is_null(), "{k}") }
        for (k, x) in ex["preset"].as_object().unwrap().iter().chain(ex["custom"].as_object().unwrap()) { if who == "factory" && k != "neutral" { assert!(!arr(&x["morphTargetBinds"]).is_empty(), "{k}") } // some eyes cannot blink
            for b in arr(&x["morphTargetBinds"]) { let m = &j["meshes"][node(&j["nodes"][node(&b["node"])]["mesh"])]; let n = arr(&m["extras"]["targetNames"]).len(); assert!(node(&b["index"]) < n && arr(&m["primitives"]).iter().all(|p| arr(&p["targets"]).len() == n)); assert!((0.0..=1.0).contains(&b["weight"].as_f64().unwrap())) } }
        for m in arr(&j["meshes"]) { for p in arr(&m["primitives"]) { let t = &j["materials"][node(&p["material"])]["extensions"]["VRMC_materials_mtoon"]; assert_eq!(t["specVersion"], "1.0"); if !p["targets"].is_null() { assert!(t["outlineWidthMode"].is_null()) } } }
        // sway: each joint in a single chain, each one hanging from the previous
        let s = &e["VRMC_springBone"]; if s.is_null() { return g } let mut seen = BTreeSet::new(); let mut parent = HashMap::new(); for (i, n) in arr(&j["nodes"]).iter().enumerate() { for c in n["children"].as_array().into_iter().flatten() { parent.insert(node(c), i); } }
        for x in arr(&s["springs"]) { let js: Vec<usize> = arr(&x["joints"]).iter().map(|b| node(&b["node"])).collect(); for (k, b) in js.iter().enumerate() { assert!(seen.insert(*b) && !at.contains(b)); if k > 0 { assert_eq!(parent[b], js[k - 1]) } }
            for c in arr(&x["colliderGroups"]) { assert!(node(c) < arr(&s["colliderGroups"]).len()) } for b in arr(&x["joints"]) { for k in ["hitRadius", "stiffness", "dragForce"] { let v = b[k].as_f64().unwrap(); assert!(v.is_finite() && v >= 0.0, "{k}") } } }
        g
    }
    /// VRM_OUT=folder leaves the files there, to look at them.
    #[test] fn soft_parts_sway() {
        let (e, mut m, s) = app("female"); let count = |m: &Measures| { let f = glb::make(&e, m, &s).unwrap(); springs(&f).map_or(0, |j| arr(&j["springs"]).iter().filter(|x| f.bones[x["joints"][0]["node"].as_u64().unwrap() as usize].name.contains("soft_")).count()) };
        assert_eq!(count(&m), 2); m.set_measures(&[("breast_motion", 0.0)]); assert_eq!(count(&m), 0, "strength 0: no spring"); let (e, m, s) = app("male"); assert!(glb::make(&e, &m, &s).unwrap().bones.iter().all(|b| !b.name.contains("soft_")));
    }
    #[test] fn saved_characters_export() {
        for n in crate::sheet::listing() { let (mut e, mut m, mut s) = app(crate::BODIES[0].0); crate::character::open_file(&crate::sheet::file(&n), &m, &s).unwrap().wear(&mut s, &mut m, &mut e).unwrap(); let d = build(&e, &m, &s).unwrap(); check(&d, &n); println!("{n}: {} KB", d.len() / 1024); if let Ok(p) = std::env::var("VRM_OUT") { std::fs::write(format!("{p}/{n}.vrm"), &d).unwrap() } }
    }
    #[test] fn every_piece_exports() {
        for (b, _) in crate::BODIES.iter() { let (e, m, s) = app(b); for p in &m.cat.parts { for v in &p.variants { if !s.fits(b, &p.slots()[0], &v.id) { continue } let mut e = State { body: b.to_string(), parts: e.parts.clone(), ..default() }; m.cat.wear(&mut e.parts, &p.base, &v.id); check(&build(&e, &m, &s).unwrap(), &format!("{b} {}/{}", p.base, v.id)); } } }
    }
    #[test] fn factory_has_every_face() { for (b, _) in crate::BODIES.iter() { let (e, m, s) = app(b); check(&build(&e, &m, &s).unwrap(), "factory"); } }
    #[test] fn left_is_left() {
        let (e, m, s) = app("male"); let f = glb::make(&e, &m, &s).unwrap(); let mid = |n: &str| { let x = f.shapes.iter().find(|x| x.name.starts_with(n)).unwrap(); let p: Vec<Vec3> = x.chunks.values().flat_map(|c| c.pos.clone()).collect(); p.iter().sum::<Vec3>() / p.len() as f32 }; assert!(mid("eye_L").x > 0.01 && mid("eye_R").x < -0.01 && mid("eye_L").z > 0.05);
        for (k, way) in [("gaze_left", Vec3::X), ("gaze_up", Vec3::Y)] { let d: Vec3 = f.shapes.iter().flat_map(|x| x.chunks.values().flat_map(|c| x.keys.iter().zip(&c.keys)).filter(|z| z.0 == k).flat_map(|z| z.1.0.clone()).collect::<Vec<_>>()).sum(); assert!(d.normalize().dot(way) > 0.8, "{k} {d}") }
        let l = look_at(&f).unwrap(); let o = f.bones[find(&f.bones, "mixamorig:Head").unwrap()].turn * v3(&l["offsetFromHeadBone"]).unwrap(); println!("eyes {} {}", mid("eye_L"), mid("eye_R")); assert!(o.x.abs() < 0.02 && o.z > 0.03, "{o}");
    }
    #[test] fn author_and_permissions() {
        let (mut e, m, s) = app("female"); let v = |e: &State| check(&build(e, &m, &s).unwrap(), "x").j["extensions"]["VRMC_vrm"]["meta"].clone(); assert_eq!(v(&e)["authors"][0], "unknown"); e.author = " Ana ".into(); m.cat.wear(&mut e.parts, "hat", "cowboy"); let x = v(&e); assert_eq!(x["authors"][0], "Ana"); assert!(x["thirdPartyLicenses"].as_str().unwrap().contains("hat/cowboy")); assert_eq!((&x["avatarPermission"], &x["allowRedistribution"]), (&json!("onlyAuthor"), &json!(false)));
    }
    /// The format's own math, as in its specification: pushed to the side and let go, the lock goes back to its place soon and stays. And the turns of a chain never add up to more than the app's cone.
    #[test] fn sways_and_settles() {
        let (mut e, m, s) = app("female"); for (b, v) in [("hair-back", "twintails"), ("pants", "skirt"), ("back", "cape")] { m.cat.wear(&mut e.parts, b, v) } let f = glb::make(&e, &m, &s).unwrap(); let j = springs(&f).unwrap(); assert!(f.springs.len() > 15);
        for (sp, x) in f.springs.iter().zip(arr(&j["springs"])) {
            let chain = &sp.chains[0]; let (a, b) = (f.bones[chain[0].0].place, f.bones[chain[1].0].place); let (d, k) = (&x["joints"][0], b - a); let (l, axis) = (k.length(), k.normalize()); let num = |v: &Value| v.as_f64().unwrap() as f32;
            let side = axis.any_orthonormal_vector(); let mut cur = a + (axis + side * 0.3).normalize() * l; let mut prev = cur; let turns: f32 = arr(&x["joints"]).iter().filter_map(|b| b["extensions"]["VRMC_springBone_limit"]["limit"]["cone"]["angle"].as_f64()).sum::<f64>() as f32; assert!((turns.to_degrees() - sp.cone).abs() < 0.01);
            for i in 0..90 { let next = cur + (cur - prev) * (1.0 - num(&d["dragForce"])) + axis * num(&d["stiffness"]) * FRAME; let next = a + (next - a).normalize() * l; prev = cur; cur = next; let z = (cur - a).dot(side); assert!(z.is_finite() && z.abs() <= 0.3 * l); if i == 2 { assert!(z > 0.05 * l, "too stiff") } if i > 60 { assert!(z.abs() < 0.03 * l, "still moving") } }
        }
    }
}
