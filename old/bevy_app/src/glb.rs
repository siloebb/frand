//! The finished character in one .glb, for games and other programs. Reads the models straight from the .frand files; needs neither Blender nor the screen.
//!  - one skeleton, one skin; the body measures become part of the mesh, so no bone has scale
//!  - the "_shape" bones, which only exist for the measures, give their weight to the bone they belong to
//!  - the spring bones go along (chained, to sway in the program that has it) and follow the body in the animation
//!  - the colors chosen become materials, the painted palettes become images, the expressions stay as shape keys
//! Stays out: the sway itself and the cel shading, which a .glb cannot hold.
use crate::{expression, frand, measures::Measures, parts::{self, Paint}, standalone::{Skin, Standalones}, State};
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};
use serde_json::{json, Map, Value};
use std::{collections::{BTreeMap, BTreeSet, HashMap}, io::Cursor};

pub const EXT: &str = "glb";
const SHAPE: &str = "_shape";

// ---------- reading ----------
#[derive(Clone)] pub struct Node { pub name: String, parent: Option<usize>, pub t: Transform }
/// A .glb in memory.
pub struct Src { pub j: Value, bin: Vec<u8>, pub nodes: Vec<Node> }
fn idx(v: &Value) -> Option<usize> { v.as_u64().map(|x| x as usize) }
fn list(v: &Value) -> &[Value] { v.as_array().map_or(&[], |x| x) }
fn nums<const N: usize>(v: &Value, or: [f32; N]) -> [f32; N] { std::array::from_fn(|i| v[i].as_f64().map_or(or[i], |x| x as f32)) }
fn text(v: &Value) -> &str { v.as_str().unwrap_or("") }
impl Src {
    fn new(d: &[u8]) -> Option<Self> {
        let u = |i: usize| d.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
        if d.get(..4)? != b"glTF" { return None } let n = u(12)?; let j: Value = serde_json::from_slice(d.get(20..20 + n)?).ok()?;
        let bin = match u(20 + n) { Some(m) => d.get(28 + n..28 + n + m)?.to_vec(), None => vec![] };
        let mut nodes: Vec<Node> = list(&j["nodes"]).iter().map(|x| Node { name: text(&x["name"]).into(), parent: None, t: Transform { translation: nums(&x["translation"], [0.0; 3]).into(), rotation: Quat::from_array(nums(&x["rotation"], [0.0, 0.0, 0.0, 1.0])).normalize(), scale: nums(&x["scale"], [1.0; 3]).into() } }).collect();
        for (i, x) in list(&j["nodes"]).iter().enumerate() { for c in list(&x["children"]) { nodes.get_mut(idx(c)?)?.parent = Some(i) } }
        Some(Self { j, bin, nodes })
    }
    fn view(&self, i: &Value) -> Option<(&[u8], usize)> { let v = &self.j["bufferViews"][idx(i)?]; let o = idx(&v["byteOffset"]).unwrap_or(0); Some((self.bin.get(o..o + idx(&v["byteLength"])?)?, idx(&v["byteStride"]).unwrap_or(0))) }
    fn raw(&self, view: &Value, from: usize, kind: u64, n: usize, width: usize, norm: bool) -> Option<Vec<f32>> {
        let size = match kind { 5120 | 5121 => 1, 5122 | 5123 => 2, _ => 4 }; let (d, stride) = self.view(view)?; let stride = if stride == 0 { size * width } else { stride }; let mut r = Vec::with_capacity(n * width);
        for i in 0..n { for k in 0..width {
            let o = from + i * stride + k * size; let b = d.get(o..o + size)?; let div = |x: f32, m: f32| if norm { (x / m).max(-1.0) } else { x };
            r.push(match kind { 5120 => div(b[0] as i8 as f32, 127.0), 5121 => div(b[0] as f32, 255.0), 5122 => div(i16::from_le_bytes([b[0], b[1]]) as f32, 32767.0), 5123 => div(u16::from_le_bytes([b[0], b[1]]) as f32, 65535.0), 5125 => u32::from_le_bytes(b.try_into().ok()?) as f32, _ => f32::from_le_bytes(b.try_into().ok()?) });
        } }
        Some(r)
    }
    /// The numbers of a list, all in a row.
    fn numbers(&self, i: &Value) -> Option<Vec<f32>> {
        let a = &self.j["accessors"][idx(i)?]; let n = idx(&a["count"])?; let w = match text(&a["type"]) { "SCALAR" => 1, "VEC2" => 2, "VEC3" => 3, "VEC4" => 4, "MAT4" => 16, _ => return None }; let kind = a["componentType"].as_u64()?; let norm = a["normalized"] == true;
        let mut r = if a["bufferView"].is_null() { vec![0.0; n * w] } else { self.raw(&a["bufferView"], idx(&a["byteOffset"]).unwrap_or(0), kind, n, w, norm)? };
        let s = &a["sparse"]; if !s.is_null() {
            let m = idx(&s["count"])?; let at = |k: &str| idx(&s[k]["byteOffset"]).unwrap_or(0);
            let places = self.raw(&s["indices"]["bufferView"], at("indices"), s["indices"]["componentType"].as_u64()?, m, 1, false)?; let v = self.raw(&s["values"]["bufferView"], at("values"), kind, m, w, norm)?;
            for (k, p) in places.iter().enumerate() { r.get_mut(*p as usize * w..(*p as usize + 1) * w)?.copy_from_slice(&v[k * w..(k + 1) * w]) }
        }
        Some(r)
    }
    fn vec3(&self, i: &Value) -> Option<Vec<Vec3>> { Some(self.numbers(i)?.as_chunks::<3>().0.iter().map(|x| Vec3::from_array(*x)).collect()) }
    /// Where each node is, with each one's place given by `f`.
    pub fn places(&self, f: impl Fn(usize) -> Transform) -> Vec<Mat4> {
        let own: Vec<Mat4> = (0..self.nodes.len()).map(|i| f(i).to_matrix()).collect();
        (0..own.len()).map(|i| { let (mut m, mut p) = (own[i], self.nodes[i].parent); for _ in 0..own.len() { let Some(x) = p else { break }; m = own[x] * m; p = self.nodes[x].parent } m }).collect()
    }
    /// The animation's curves: node, what it moves, times, values, and whether it jumps from one value to the next.
    fn curves(&self) -> Option<Vec<Curve>> {
        let a = &self.j["animations"][0]; list(&a["channels"]).iter().map(|c| { let s = &a["samplers"][idx(&c["sampler"])?]; Some(Curve { node: idx(&c["target"]["node"])?, path: text(&c["target"]["path"]).into(), times: self.numbers(&s["input"])?, values: self.numbers(&s["output"])?, step: s["interpolation"] == "STEP" }) }).collect()
    }
}
pub struct Curve { node: usize, path: String, times: Vec<f32>, values: Vec<f32>, step: bool }
impl Curve {
    fn at(&self, t: f32) -> [f32; 4] {
        let w = if self.path == "rotation" { 4 } else { 3 }; let v = |i: usize| -> [f32; 4] { std::array::from_fn(|k| if k < w { self.values[i * w + k] } else { 0.0 }) };
        let j = self.times.partition_point(|x| *x <= t); if j == 0 { return v(0) } if j == self.times.len() || self.step { return v(j - 1) }
        let f = (t - self.times[j - 1]) / (self.times[j] - self.times[j - 1]); let (a, b) = (v(j - 1), v(j));
        if w == 4 { Quat::from_array(a).slerp(Quat::from_array(b), f).to_array() } else { std::array::from_fn(|k| a[k] + (b[k] - a[k]) * f) }
    }
}
fn posed(src: &Src, curves: &[Curve], t: f32) -> Vec<Transform> {
    let mut r: Vec<Transform> = src.nodes.iter().map(|n| n.t).collect();
    for c in curves { let v = c.at(t); match c.path.as_str() { "rotation" => r[c.node].rotation = Quat::from_array(v).normalize(), "translation" => r[c.node].translation = Vec3::from_slice(&v[..3]), _ => {} } } r
}

// ---------- the character ----------
/// A bone of the finished skeleton: no scale, `place` and `turn` in the world.
pub struct Bone { pub name: String, pub parent: Option<usize>, pub place: Vec3, pub turn: Quat }
/// A joint of a loose lock or cloth: the body bones it follows, how much, and where it is as seen from each.
/// What pushes the cloth, and the chains that sway: each joint's bone and thickness. Only the .vrm can hold it (vrm.rs).
pub struct Collider { pub bone: usize, pub from: Vec3, pub until: Vec3, pub radius: f32, pub arm: bool, pub leg: bool }
pub struct Spring { pub freq: f32, pub damping: f32, pub cone: f32, pub motion: f32, pub legs: bool, pub chains: Vec<Vec<(usize, f32)>> }
struct Sway { bone: usize, follows: Vec<(usize, f32, Mat4)> }
#[derive(Default)] pub struct Chunk { pub pos: Vec<Vec3>, nor: Vec<Vec3>, uv: Vec<f32>, joints: Vec<[u16; 4]>, weights: Vec<[f32; 4]>, tri: Vec<u32>, pub keys: Vec<(Vec<Vec3>, Vec<Vec3>)> }
/// A mesh: its name, shape keys and chunks, one for each material.
pub struct Shape { pub name: String, pub keys: Vec<String>, pub chunks: BTreeMap<usize, Chunk> }
/// What a model's mesh may use: the skin matrix and the finished bone of each joint.
type Joints = Vec<(Mat4, usize)>;

pub fn build(est: &State, med: &Measures, loose_res: &Standalones) -> Result<Vec<u8>, String> {
    let f = make(est, med, loose_res)?; let idle: Vec<_> = f.bones.iter().map(|b| (b.turn, b.place)).collect(); let (j, bin) = f.json(&est.name, &idle); Ok(pack(&j, &bin))
}
pub struct Finished { pub bones: Vec<Bone>, pub shapes: Vec<Shape>, mats: Vec<Value>, images: Vec<(String, Vec<u8>, &'static str)>, textures: Vec<Value>, samplers: Vec<Value>, pub curves: Vec<Curve>, pub weights: expression::Look, pub credits: Vec<String>, pub colliders: Vec<Collider>, pub springs: Vec<Spring> }

pub fn make(est: &State, med: &Measures, loose_res: &Standalones) -> Result<Finished, String> {
    let id = loose_res.id(&est.body).ok_or("this body does not exist")?; let body = &frand::read(&frand::body_file(id), "body.glb").and_then(|d| Src::new(&d)).ok_or("broken body model")?; let broken = |n: &str| format!("broken model: {n}"); let measured = |n: &Node, t: Transform| { let (scale, translation) = med.place(&est.body, &n.name, t.scale, t.translation); Transform { scale, translation, ..t } };
    let idle = body.places(|i| body.nodes[i].t); let mut now = body.places(|i| measured(&body.nodes[i], body.nodes[i].t));
    let rules = rules(&est.body); let skeleton = skeleton(body, &idle, &now, &soft(&rules).map(|e| text(&e["bone"])).collect());
    let mut f = Finished { bones: skeleton.0, shapes: vec![], mats: vec![], images: vec![], textures: vec![], samplers: vec![], curves: vec![], weights: default(), credits: vec![], colliders: vec![], springs: vec![] }; let mut to = skeleton.1;
    let bone: HashMap<&str, usize> = body.nodes.iter().enumerate().map(|(i, n)| (n.name.as_str(), i)).collect();
    let (covered, off) = (med.cat.covered(&est.parts), med.cat.off(&est.parts)); let mut ink = Ink { paints: med.cat.paints(&est.parts, est.skin), skin: est.skin, done: default() };
    let (mut skins, mut sways): (Vec<Skin>, Vec<Sway>) = default(); let num = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
    // the soft parts of the body: like the loose locks, but the skin itself goes along
    for m in list(&rules["soft"]["springs"]) { for chain in list(&m["chains"]) {
        let (mut parent, mut links) = (None, vec![]);
        for e in list(chain) {
            let n = text(&e["bone"]); let i = *bone.get(n).ok_or_else(|| broken("body"))?; let mut follows = follows(e, &bone, &idle, idle[i]); follows.sort_by(|a, b| b.1.total_cmp(&a.1)); let strongest = follows.first().map(|x| to[x.0]).ok_or_else(|| broken("body"))?;
            now[i] = blend(&follows, &now) * Mat4::from_scale(med.grows(n)); let k = f.bones.len(); to[i] = k; parent = Some(parent.unwrap_or(strongest));
            f.bones.push(Bone { name: n.into(), parent, place: now[i].w_axis.truncate(), turn: idle[i].to_scale_rotation_translation().1 }); sways.push(Sway { bone: k, follows }); parent = Some(k); links.push((k, num(&e["radius"])));
        }
        f.springs.push(Spring { freq: num(&m["freq"]), damping: num(&m["damping"]), cone: num(&m["cone"]), motion: med.value.get(text(&m["motion"])).copied().unwrap_or(1.0), legs: false, chains: vec![links] });
    } }
    // the pieces, in the same order always
    for (slot, u) in &est.parts {
        let b = parts::base(slot); if covered.iter().any(|x| x == b) || loose_res.file(&est.body, slot, &u.piece).is_none() { continue }
        let file = frand::piece_file(b, &u.piece); let who = format!("{b}/{}", u.piece);
        let src = frand::read(&file, &format!("{id}.glb")).and_then(|d| Src::new(&d)).ok_or_else(|| broken(&who))?; let j = frand::read_json(&file, &format!("{id}.json")).unwrap_or_default();
        if let Some(s) = Skin::load(&j["skin"]) { skins.push(s) }
        if let Some(c) = loose_res.sheet(b, &u.piece).and_then(|x| x["credit"].as_str()).filter(|c| !c.is_empty()) { let c = format!("{who}: {c}"); if !f.credits.contains(&c) { f.credits.push(c) } }
        let spots = src.places(|i| src.nodes[i].t); let mut spring: HashMap<String, (Mat4, usize)> = HashMap::new(); let used = used_joints(&src, &format!("{slot}__{}", u.piece)).ok_or_else(|| broken(&who))?;
        for (m, chain) in list(&j["springs"]).iter().flat_map(|m| list(&m["chains"]).iter().map(move |c| (m, c))) {
            if !list(chain).iter().any(|e| used.contains(text(&e["bone"]))) { continue } // the other side's
            let (mut parent, mut links) = (None, vec![]); let before = f.bones.len();
            for e in list(chain) {
                let n = text(&e["bone"]); let i = src.nodes.iter().position(|x| x.name == n).ok_or_else(|| broken(&who))?;
                let mut follows = follows(e, &bone, &idle, spots[i]);
                follows.sort_by(|a, b| b.1.total_cmp(&a.1)); let strongest = follows.first().map(|x| to[x.0]).ok_or_else(|| broken(&who))?; let home = blend(&follows, &now);
                let k = f.bones.iter().position(|x| x.name == n).unwrap_or_else(|| { f.bones.push(Bone { name: n.into(), parent: Some(parent.unwrap_or(strongest)), place: home.w_axis.truncate(), turn: spots[i].to_scale_rotation_translation().1 }); sways.push(Sway { bone: f.bones.len() - 1, follows }); f.bones.len() - 1 });
                spring.insert(n.into(), (home, k)); parent = Some(k); links.push((k, num(&e["radius"]) * home.x_axis.truncate().length()));
            }
            if f.bones.len() > before && links.len() > 1 { f.springs.push(Spring { freq: num(&m["freq"]), damping: num(&m["damping"]), cone: num(&m["cone"]), motion: med.cat.motion(&est.parts, slot), legs: m["legs"] == true, chains: vec![links] }) }
        }
        for (i, n) in src.nodes.iter().enumerate().filter(|x| x.1.name == format!("{slot}__{}", u.piece)) {
            let joints = joints(&src, i, |n| spring.get(n).copied().or_else(|| bone.get(n).map(|b| (now[*b], to[*b])))).ok_or_else(|| broken(&who))?;
            f.take(&src, i, &n.name, &joints, &mut ink, |m| !off.contains(m), None).ok_or_else(|| broken(&who))?;
        }
    }
    // the body, without the skin the clothes hide
    for (i, n) in body.nodes.iter().enumerate() {
        if idx(&body.j["nodes"][i]["mesh"]).is_none() { continue }
        let joints = joints(body, i, |n| bone.get(n).map(|b| (now[*b], to[*b]))).ok_or_else(|| broken("body"))?;
        f.take(body, i, &n.name, &joints, &mut ink, |m| !m.strip_prefix("part_").is_some_and(|c| covered.iter().any(|x| x == c)), Some(&skins)).ok_or_else(|| broken("body"))?;
    }
    for c in list(&rules["colliders"]) {
        let node = |k: &str| bone.get(text(&c[k])).copied(); let (Some(a), Some(b), Some(s)) = (node("from"), node("until"), node("scale")) else { continue }; let at = |i: usize| now[i].w_axis.truncate();
        f.colliders.push(Collider { bone: to[a], from: at(a), until: at(b), radius: c["radius"].as_f64().unwrap_or(0.0) as f32 * now[s].x_axis.truncate().length(), arm: c["arm"] == true, leg: c["leg"] == true });
    }
    f.shapes.retain(|s| !s.chunks.is_empty());
    let face = med.expressions.clean(&est.face); f.weights = med.expressions.controls.iter().map(|k| (k.clone(), expression::weight(k, &face, &med.expressions))).collect();
    f.animate(body, &now, &to, &sways, &measured).ok_or_else(|| broken("animation"))?; Ok(f)
}
/// The body's character.json.
fn rules(body: &str) -> Value { crate::BODIES.iter().find(|x| x.0 == body).and_then(|x| serde_json::from_str(x.1).ok()).unwrap_or_default() }
/// The joints of the soft parts.
fn soft(rules: &Value) -> impl Iterator<Item = &Value> { list(&rules["soft"]["springs"]).iter().flat_map(|m| list(&m["chains"])).flat_map(list) }
/// The body bones a joint follows, how much, and where it is (`home`, idle) as seen from each.
fn follows(e: &Value, bone: &HashMap<&str, usize>, idle: &[Mat4], home: Mat4) -> Vec<(usize, f32, Mat4)> { e["follows"].as_object().into_iter().flatten().filter_map(|(s, w)| { let (s, w) = (*bone.get(s.as_str())?, w.as_f64()? as f32); (w > 0.0).then(|| (s, w, idle[s].inverse() * home)) }).collect() }
fn blend(follows: &[(usize, f32, Mat4)], now: &[Mat4]) -> Mat4 { follows.iter().fold(Mat4::ZERO, |m, (s, w, rel)| m + now[*s] * *rel * *w) }
/// The body's bones, without the "_shape" ones and the soft parts', and which of them each node became.
fn skeleton(body: &Src, idle: &[Mat4], now: &[Mat4], soft: &BTreeSet<&str>) -> (Vec<Bone>, Vec<usize>) {
    let is = |i: usize| body.j["nodes"][i]["mesh"].is_null() && body.nodes[i].parent.is_some() && !body.nodes[i].name.ends_with(SHAPE) && !soft.contains(body.nodes[i].name.as_str());
    // parents first
    let deep = |i: usize| std::iter::successors(body.nodes[i].parent, |p| body.nodes[*p].parent).count(); let mut order: Vec<usize> = (0..body.nodes.len()).filter(|i| is(*i)).collect(); order.sort_by_key(|i| (deep(*i), *i));
    let at: HashMap<usize, usize> = order.iter().enumerate().map(|(k, i)| (*i, k)).collect();
    let bones = order.iter().map(|i| Bone { name: body.nodes[*i].name.clone(), parent: body.nodes[*i].parent.and_then(|p| at.get(&p).copied()), place: now[*i].w_axis.truncate(), turn: idle[*i].to_scale_rotation_translation().1 }).collect();
    let to = (0..body.nodes.len()).map(|i| std::iter::successors(Some(i), |p| body.nodes[*p].parent).find_map(|p| at.get(&p).copied()).unwrap_or(0)).collect(); (bones, to)
}
fn joints(src: &Src, node: usize, find: impl Fn(&str) -> Option<(Mat4, usize)>) -> Option<Joints> {
    let s = &src.j["skins"][idx(&src.j["nodes"][node]["skin"])?]; let inv = src.numbers(&s["inverseBindMatrices"])?;
    list(&s["joints"]).iter().zip(inv.as_chunks::<16>().0).map(|(o, m)| { let (g, k) = find(&src.nodes.get(idx(o)?)?.name)?; Some((g * Mat4::from_cols_array(m), k)) }).collect()
}
/// Names of the bones that really hold some point of the mesh.
fn used_joints(src: &Src, mesh: &str) -> Option<BTreeSet<String>> {
    let mut r = BTreeSet::new();
    for (i, _) in src.nodes.iter().enumerate().filter(|x| x.1.name == mesh) { let x = &src.j["nodes"][i]; let os = list(&src.j["skins"][idx(&x["skin"])?]["joints"]);
        for p in list(&src.j["meshes"][idx(&x["mesh"])?]["primitives"]) { for (o, w) in src.numbers(&p["attributes"]["JOINTS_0"])?.iter().zip(src.numbers(&p["attributes"]["WEIGHTS_0"])?) { if w > 0.0 { r.insert(src.nodes.get(idx(os.get(*o as usize)?)?)?.name.clone()); } } } }
    Some(r)
}
/// The materials: what was chosen, and which ones are already in the file.
struct Ink { paints: BTreeMap<String, Paint>, skin: [f32; 3], done: BTreeMap<String, usize> }
fn png(side: usize, px: Vec<u8>) -> Option<Vec<u8>> {
    let im = Image::new(Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 }, TextureDimension::D2, px, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default()); let mut d = Cursor::new(vec![]);
    im.try_into_dynamic().ok()?.to_rgb8().write_to(&mut d, bevy::image::ImageFormat::Png.as_image_crate_format()?).ok()?; Some(d.into_inner())
}
impl Finished {
    fn image(&mut self, name: &str, d: Vec<u8>, kind: &'static str, sampler: Value) -> usize {
        let s = self.samplers.iter().position(|x| *x == sampler).unwrap_or_else(|| { self.samplers.push(sampler); self.samplers.len() - 1 });
        self.images.push((name.into(), d, kind)); self.textures.push(json!({"sampler": s, "source": self.images.len() - 1})); self.textures.len() - 1
    }
    /// The material by the file's name. All the skin is the same one.
    fn material(&mut self, src: &Src, m: &Value, ink: &mut Ink) -> Option<usize> {
        let m = &src.j["materials"][idx(m)?]; let n = text(&m["name"]); let skin = n.starts_with("part_"); let key = if skin { "skin" } else { n };
        if let Some(k) = ink.done.get(key) { return Some(*k) }
        let pbr = &m["pbrMetallicRoughness"]; let mut p = Map::from_iter([("metallicFactor".into(), json!(0)), ("roughnessFactor".into(), pbr.get("roughnessFactor").cloned().unwrap_or(json!(0.7)))]); let mut r = json!({"name": key, "doubleSided": m["doubleSided"] == true});
        let palette = if let Some(Paint::Palette(side, cels)) = ink.paints.get(n) { let x = parts::palette(*side, cels); Some((*side, x.0.data?, x.1.data?, ink.paints[n].glows())) } else { None };
        if let Some((side, color, light, glows)) = palette {
            let smooth = json!({"magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071}); let cut = |mut d: Vec<u8>| { d.truncate(side * side * 4); d }; // only the largest size
            p.insert("baseColorTexture".into(), json!({"index": self.image(n, png(side, cut(color))?, "image/png", smooth.clone())}));
            if glows { r["emissiveTexture"] = json!({"index": self.image(&format!("{n}_glow"), png(side, cut(light))?, "image/png", smooth)}); r["emissiveFactor"] = json!([1, 1, 1]) }
        } else {
            let cloth = if let Some(Paint::Fabric(l)) = ink.paints.get(n) { Some(png(parts::CLOTH, { let mut d = parts::fabric(l).data?; d.truncate(parts::CLOTH * parts::CLOTH * 4); d })?) } else { None };
            let c = if skin { Some(ink.skin) } else if cloth.is_some() { Some([1.0; 3]) } else if let Some(Paint::Color(c)) = ink.paints.get(n) { Some(*c) } else { None };
            p.insert("baseColorFactor".into(), match c { Some(c) => json!([c[0], c[1], c[2], 1.0]), None => pbr.get("baseColorFactor").cloned().unwrap_or(json!([1, 1, 1, 1])) });
            if let Some(d) = cloth { let k = self.image(n, d, "image/png", json!({"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497})); p.insert("baseColorTexture".into(), json!({"index": k})); }
            else if let Some(t) = idx(&pbr["baseColorTexture"]["index"]) {
                let t = &src.j["textures"][t]; let im = &src.j["images"][idx(&t["source"])?]; let d = src.view(&im["bufferView"])?.0.to_vec(); let kind = if im["mimeType"] == "image/jpeg" { "image/jpeg" } else { "image/png" };
                let s = idx(&t["sampler"]).map_or(json!({}), |i| src.j["samplers"][i].clone()); let k = self.image(text(&im["name"]), d, kind, s); p.insert("baseColorTexture".into(), json!({"index": k}));
            }
        }
        r["pbrMetallicRoughness"] = Value::Object(p); self.mats.push(r); ink.done.insert(key.into(), self.mats.len() - 1); Some(self.mats.len() - 1)
    }
    /// Takes one mesh of a model, already with the measures. `keep`: materials that show. `skins`: what hides the body.
    fn take(&mut self, src: &Src, node: usize, name: &str, joints: &Joints, ink: &mut Ink, keep: impl Fn(&str) -> bool, skins: Option<&[Skin]>) -> Option<()> {
        let mesh = &src.j["meshes"][idx(&src.j["nodes"][node]["mesh"])?]; let mut s = Shape { name: name.into(), keys: list(&mesh["extras"]["targetNames"]).iter().map(|x| text(x).to_string()).collect(), chunks: default() };
        for p in list(&mesh["primitives"]) {
            let mat = text(&src.j["materials"][idx(&p["material"])?]["name"]).to_string(); if !keep(&mat) { continue }
            let a = &p["attributes"]; let (pos, nor) = (src.vec3(&a["POSITION"])?, src.vec3(&a["NORMAL"])?); let n = pos.len(); let uv = if a["TEXCOORD_0"].is_null() { vec![0.0; n * 2] } else { src.numbers(&a["TEXCOORD_0"])? };
            let (os, ws) = (src.numbers(&a["JOINTS_0"])?, src.numbers(&a["WEIGHTS_0"])?); let keys: Vec<(Vec<Vec3>, Vec<Vec3>)> = list(&p["targets"]).iter().map(|t| Some((src.vec3(&t["POSITION"])?, if t["NORMAL"].is_null() { vec![Vec3::ZERO; n] } else { src.vec3(&t["NORMAL"])? }))).collect::<Option<_>>()?;
            if uv.len() < n * 2 || os.len() < n * 4 || ws.len() < n * 4 || nor.len() < n || keys.iter().any(|k| k.0.len() < n || k.1.len() < n) { return None }
            let mut tri: Vec<u32> = if p["indices"].is_null() { (0..n as u32).collect() } else { src.numbers(&p["indices"])?.iter().map(|x| *x as u32).collect() }; if tri.iter().any(|i| *i as usize >= n) { return None }
            if let Some(skins) = skins.filter(|_| !a["TEXCOORD_1"].is_null()) { let point = src.numbers(&a["TEXCOORD_1"])?; tri = tri.as_chunks::<3>().0.iter().filter(|t| !skins.iter().any(|s| s.hide(t.map(|i| (1.0 - point[i as usize * 2 + 1]).round() as u32)))).flatten().copied().collect() }
            if tri.is_empty() { continue }
            let k = self.material(src, &p["material"], ink)?; let c = s.chunks.entry(k).or_insert_with(|| Chunk { keys: vec![default(); keys.len()], ..default() }); if c.keys.len() != keys.len() { return None }
            let mut place: HashMap<u32, u32> = HashMap::new(); // only the points still in use
            for i in tri {
                let at = match place.get(&i) { Some(x) => *x, None => {
                    let (x, v) = (c.pos.len() as u32, i as usize); let mut m = Mat4::ZERO; let mut w: BTreeMap<usize, f32> = BTreeMap::new();
                    for q in v * 4..v * 4 + 4 { if ws[q] > 0.0 { let (g, b) = joints.get(os[q] as usize)?; m += *g * ws[q]; *w.entry(*b).or_default() += ws[q] } }
                    let total: f32 = w.values().sum(); if total <= 0.0 { return None } m *= 1.0 / total; let turn = Mat3::from_mat4(m); let face = turn.inverse().transpose(); let t = face * nor[v]; let l = t.length().max(1e-9);
                    c.pos.push(m.transform_point3(pos[v])); c.nor.push(t / l); c.uv.extend(&uv[v * 2..v * 2 + 2]); for (o, k) in keys.iter().zip(&mut c.keys) { k.0.push(turn * o.0[v]); k.1.push(face * o.1[v] / l) }
                    let mut w: Vec<(usize, f32)> = w.into_iter().collect(); w.sort_by(|a, b| b.1.total_cmp(&a.1)); c.joints.push(std::array::from_fn(|k| w.get(k).map_or(0, |x| x.0 as u16))); c.weights.push(std::array::from_fn(|k| w.get(k).map_or(0.0, |x| x.1 / total)));
                    place.insert(i, x); x
                } }; c.tri.push(at);
            }
        }
        self.shapes.push(s); Some(())
    }
    /// The body's own animation, plus what the loose locks and cloths do by following the body.
    fn animate(&mut self, body: &Src, now: &[Mat4], to: &[usize], sways: &[Sway], measured: &impl Fn(&Node, Transform) -> Transform) -> Option<()> {
        let curves = body.curves()?; let times: Vec<f32> = curves.iter().map(|c| &c.times).max_by_key(|t| t.len()).cloned().unwrap_or_default(); let mut keys: Vec<Vec<(Quat, Vec3)>> = vec![vec![]; sways.len()];
        let home: Vec<Mat4> = sways.iter().map(|s| blend(&s.follows, now)).collect();
        for t in &times {
            let at = body.places({ let p = posed(body, &curves, *t); move |i| measured(&body.nodes[i], p[i]) });
            let mut spot: Vec<(Quat, Vec3)> = self.bones.iter().map(|b| (b.turn, b.place)).collect(); // how each finished bone is in this moment
            for i in 0..body.nodes.len() { if self.bones[to[i]].name == body.nodes[i].name { spot[to[i]] = (turn(at[i] * now[i].inverse()) * self.bones[to[i]].turn, at[i].w_axis.truncate()) } }
            for (s, h) in sways.iter().zip(&home) { let m = blend(&s.follows, &at); spot[s.bone] = (turn(m * h.inverse()) * self.bones[s.bone].turn, m.w_axis.truncate()) }
            for (s, k) in sways.iter().zip(&mut keys) { let (q, v) = spot[s.bone]; let (pq, pv) = spot[self.bones[s.bone].parent?]; k.push(((pq.inverse() * q).normalize(), pq.inverse() * (v - pv))) }
        }
        for c in curves {
            let Node { name, parent, t } = &body.nodes[c.node]; if name.ends_with(SHAPE) || self.bones[to[c.node]].name != *name { continue } // it goes with its owner
            let values = match c.path.as_str() { "rotation" => c.values, "translation" => {
                let up = parent.map_or(Mat4::IDENTITY, |p| now[p]); let l = Mat3A::from_quat(turn(up).inverse()) * Mat3A::from_mat4(up); // what the measures do to the place
                c.values.as_chunks::<3>().0.iter().flat_map(|v| (l * Vec3A::from(measured(&body.nodes[c.node], Transform { translation: Vec3::from_array(*v), ..*t }).translation)).to_array()).collect()
            } _ => continue };
            self.curves.push(Curve { node: to[c.node], path: c.path, times: c.times, values, step: c.step });
        }
        for (s, k) in sways.iter().zip(keys) {
            let (q, v) = self.local(s.bone);
            if k.iter().any(|x| x.0.angle_between(q) > 0.002) { self.curves.push(Curve { node: s.bone, path: "rotation".into(), times: times.clone(), values: k.iter().scan(q, |b, x| { let n = if b.dot(x.0) < 0.0 { -x.0 } else { x.0 }; *b = n; Some(n) }).flat_map(|x| x.to_array()).collect(), step: false }) }
            if k.iter().any(|x| x.1.distance(v) > 1e-4) { self.curves.push(Curve { node: s.bone, path: "translation".into(), times: times.clone(), values: k.iter().flat_map(|x| x.1.to_array()).collect(), step: false }) }
        }
        Some(())
    }
    /// The bone as seen from its parent.
    fn local(&self, i: usize) -> (Quat, Vec3) { let b = &self.bones[i]; match b.parent { Some(p) => { let p = &self.bones[p]; ((p.turn.inverse() * b.turn).normalize(), p.turn.inverse() * (b.place - p.place)) } None => (b.turn, b.place) } }
    /// The file's text and data. `rest`: where each bone is (turn, place) when nothing moves it.
    pub fn json(&self, name: &str, rest: &[(Quat, Vec3)]) -> (Value, Vec<u8>) {
        let mut o = Out::default(); let n = self.bones.len();
        let mut nodes: Vec<Value> = (0..n).map(|i| { let (q, v) = match self.bones[i].parent { Some(p) => ((rest[p].0.inverse() * rest[i].0).normalize(), rest[p].0.inverse() * (rest[i].1 - rest[p].1)), None => rest[i] }; let kids: Vec<usize> = (0..n).filter(|k| self.bones[*k].parent == Some(i)).collect(); let mut x = json!({"name": self.bones[i].name, "rotation": q.to_array(), "translation": v.to_array()}); if !kids.is_empty() { x["children"] = json!(kids) } x }).collect();
        let inv: Vec<f32> = self.bones.iter().flat_map(|b| Mat4::from_rotation_translation(b.turn, b.place).inverse().to_cols_array()).collect();
        let skin = json!({"name": "Skeleton", "joints": (0..n).collect::<Vec<_>>(), "inverseBindMatrices": o.floats(&inv, "MAT4", None, false), "skeleton": 0});
        let mut meshes = vec![]; let mut top: Vec<usize> = (0..n).filter(|i| self.bones[*i].parent.is_none()).collect();
        for s in &self.shapes {
            let prims: Vec<Value> = s.chunks.iter().map(|(mat, c)| {
                let flat = |v: &[Vec3]| v.iter().flat_map(|x| x.to_array()).collect::<Vec<f32>>();
                let mut p = json!({"material": mat, "attributes": {"POSITION": o.floats(&flat(&c.pos), "VEC3", Some(34962), true), "NORMAL": o.floats(&flat(&c.nor), "VEC3", Some(34962), false), "TEXCOORD_0": o.floats(&c.uv, "VEC2", Some(34962), false), "JOINTS_0": o.ints(&c.joints.concat(), n > 255), "WEIGHTS_0": o.floats(&c.weights.concat(), "VEC4", Some(34962), false)}});
                p["indices"] = json!(o.indices(&c.tri, c.pos.len()));
                if !c.keys.is_empty() { p["targets"] = c.keys.iter().map(|k| json!({"POSITION": o.floats(&flat(&k.0), "VEC3", Some(34962), true), "NORMAL": o.floats(&flat(&k.1), "VEC3", Some(34962), false)})).collect() }
                p
            }).collect();
            let mut m = json!({"name": s.name, "primitives": prims}); if !s.keys.is_empty() { m["weights"] = s.keys.iter().map(|k| json!(self.weights.get(k).copied().unwrap_or(0.0))).collect(); m["extras"] = json!({"targetNames": s.keys}) }
            meshes.push(m); top.push(nodes.len()); nodes.push(json!({"name": s.name, "mesh": meshes.len() - 1, "skin": 0}));
        }
        nodes.push(json!({"name": if name.trim().is_empty() { "character" } else { name.trim() }, "children": top}));
        let (mut channels, mut samplers) = (vec![], vec![]); let mut times: Vec<(Vec<f32>, usize)> = vec![];
        for c in &self.curves {
            let t = match times.iter().find(|x| x.0 == c.times) { Some(x) => x.1, None => { let k = o.floats(&c.times, "SCALAR", None, true); times.push((c.times.clone(), k)); k } };
            let v = o.floats(&c.values, if c.path == "rotation" { "VEC4" } else { "VEC3" }, None, false); samplers.push(json!({"input": t, "output": v, "interpolation": if c.step { "STEP" } else { "LINEAR" }})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": c.node, "path": c.path}}));
        }
        let images: Vec<Value> = self.images.iter().map(|(n, d, k)| json!({"name": n, "mimeType": k, "bufferView": o.bytes(d, None)})).collect();
        let mut asset = json!({"version": "2.0", "generator": "frand2"}); if !self.credits.is_empty() { asset["copyright"] = json!(self.credits.join("; ")) }
        let mut j = json!({"asset": asset, "scene": 0, "scenes": [{"name": "Scene", "nodes": [nodes.len() - 1]}], "nodes": nodes, "meshes": meshes, "skins": [skin], "materials": self.mats, "accessors": o.accessors, "bufferViews": o.views, "buffers": [{"byteLength": o.bin.len()}]});
        if !channels.is_empty() { j["animations"] = json!([{"name": "walk", "channels": channels, "samplers": samplers}]) }
        for (k, v) in [("images", images), ("textures", self.textures.clone()), ("samplers", self.samplers.clone())] { if !v.is_empty() { j[k] = json!(v) } }
        (j, o.bin)
    }
}
pub fn pack(j: &Value, bin: &[u8]) -> Vec<u8> {
    let mut t = serde_json::to_vec(j).unwrap_or_default(); while !t.len().is_multiple_of(4) { t.push(b' ') }
    let mut r = b"glTF".to_vec(); for x in [2, (28 + t.len() + bin.len()) as u32, t.len() as u32, 0x4E4F534A] { r.extend(u32::to_le_bytes(x)) } r.extend(t); r.extend((bin.len() as u32).to_le_bytes()); r.extend(b"BIN\0"); r.extend(bin); r
}
/// The turn inside a matrix that may be a little stretched.
fn turn(m: Mat4) -> Quat { let x = m.x_axis.truncate().normalize_or(Vec3::X); let z = x.cross(m.y_axis.truncate()).normalize_or(Vec3::Z); Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z)).normalize() }
#[derive(Default)] struct Out { bin: Vec<u8>, views: Vec<Value>, accessors: Vec<Value> }
impl Out {
    fn bytes(&mut self, d: &[u8], target: Option<u32>) -> usize {
        let mut v = json!({"buffer": 0, "byteOffset": self.bin.len(), "byteLength": d.len()}); if let Some(t) = target { v["target"] = json!(t) }
        self.bin.extend(d); while !self.bin.len().is_multiple_of(4) { self.bin.push(0) } self.views.push(v); self.views.len() - 1
    }
    fn add(&mut self, d: &[u8], target: Option<u32>, kind: u32, shape: &str, n: usize) -> usize { let v = self.bytes(d, target); self.accessors.push(json!({"bufferView": v, "componentType": kind, "type": shape, "count": n})); self.accessors.len() - 1 }
    fn floats(&mut self, d: &[f32], shape: &str, target: Option<u32>, limits: bool) -> usize {
        let w = match shape { "SCALAR" => 1, "VEC2" => 2, "VEC3" => 3, "VEC4" => 4, _ => 16 }; let k = self.add(&d.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>(), target, 5126, shape, d.len() / w);
        if limits { let by = |f: fn(f32, f32) -> f32| (0..w).map(|q| d.iter().skip(q).step_by(w).copied().reduce(f).unwrap_or(0.0)).collect::<Vec<f32>>(); self.accessors[k]["min"] = json!(by(f32::min)); self.accessors[k]["max"] = json!(by(f32::max)) } k
    }
    fn ints(&mut self, d: &[u16], wide: bool) -> usize { let b: Vec<u8> = if wide { d.iter().flat_map(|x| x.to_le_bytes()).collect() } else { d.iter().map(|x| *x as u8).collect() }; self.add(&b, Some(34962), if wide { 5123 } else { 5121 }, "VEC4", d.len() / 4) }
    fn indices(&mut self, d: &[u32], points: usize) -> usize { if points < 65535 { self.add(&d.iter().flat_map(|x| (*x as u16).to_le_bytes()).collect::<Vec<u8>>(), Some(34963), 5123, "SCALAR", d.len()) } else { self.add(&d.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>(), Some(34963), 5125, "SCALAR", d.len()) } }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::character;
    pub fn app(body: &str) -> (State, Measures, Standalones) { let m = Measures::load(&crate::BODIES); let e = State { body: body.into(), parts: m.cat.factory(), ..default() }; (e, m, Standalones::load()) }
    fn extremes(m: &mut Measures, high: impl Fn(usize) -> bool) { for (i, (k, a, z)) in m.limits.clone().into_iter().enumerate() { m.value.insert(k, if high(i) { z } else { a }); } }
    fn body_src(e: &State, s: &Standalones) -> Src { Src::new(&frand::read(&frand::body_file(s.id(&e.body).unwrap()), "body.glb").unwrap()).unwrap() }
    /// Every corner of every triangle, by material: where it is with the bones in `at`, and one shape key fully on.
    fn corners(src: &Src, node: usize, key: Option<usize>, at: &dyn Fn(&str) -> Mat4) -> BTreeMap<String, Vec<Vec3>> {
        let x = &src.j["nodes"][node]; let s = &src.j["skins"][idx(&x["skin"]).unwrap()]; let inv = src.numbers(&s["inverseBindMatrices"]).unwrap(); let mut r: BTreeMap<String, Vec<Vec3>> = default();
        let ms: Vec<Mat4> = list(&s["joints"]).iter().zip(inv.as_chunks::<16>().0).map(|(o, m)| at(&src.nodes[idx(o).unwrap()].name) * Mat4::from_cols_array(m)).collect();
        for p in list(&src.j["meshes"][idx(&x["mesh"]).unwrap()]["primitives"]) {
            let a = &p["attributes"]; let (mut v, o, w) = (src.vec3(&a["POSITION"]).unwrap(), src.numbers(&a["JOINTS_0"]).unwrap(), src.numbers(&a["WEIGHTS_0"]).unwrap());
            if let Some(k) = key && !p["targets"][k].is_null() { for (v, d) in v.iter_mut().zip(src.vec3(&p["targets"][k]["POSITION"]).unwrap()) { *v += d } }
            let v: Vec<Vec3> = v.iter().enumerate().map(|(i, v)| { let m = (i * 4..i * 4 + 4).fold(Mat4::ZERO, |m, q| m + ms[o[q] as usize] * w[q]); m.transform_point3(*v) / (i * 4..i * 4 + 4).map(|q| w[q]).sum::<f32>() }).collect();
            let n = text(&src.j["materials"][idx(&p["material"]).unwrap()]["name"]); r.entry(if n.starts_with("part_") { "skin".into() } else { n.into() }).or_default().extend(src.numbers(&p["indices"]).unwrap().iter().map(|i| v[*i as usize]));
        }
        r
    }
    /// The biggest distance between the app and the exported file: (idle, walking).
    fn far(e: &State, m: &Measures, s: &Standalones, only: &dyn Fn(&str) -> bool) -> (f32, f32) {
        let d = build(e, m, s).unwrap(); let out = Src::new(&d).unwrap(); let body = body_src(e, s); let (c, c2) = (body.curves().unwrap(), out.curves().unwrap()); let id = s.id(&e.body).unwrap(); let mut r = (0.0f32, 0.0f32);
        let idle = body.places(|i| body.nodes[i].t); let moments: [Option<f32>; 4] = [None, Some(0.0), Some(0.3), Some(0.71)];
        for t in moments {
            let p = t.map_or_else(|| body.nodes.iter().map(|n| n.t).collect(), |t| posed(&body, &c, t)); let p2 = t.map_or_else(|| out.nodes.iter().map(|n| n.t).collect(), |t| posed(&out, &c2, t));
            let at = body.places(|i| { let (scale, translation) = m.place(&e.body, &body.nodes[i].name, p[i].scale, p[i].translation); Transform { scale, translation, ..p[i] } }); let at2 = out.places(|i| p2[i]);
            let bone: HashMap<&str, usize> = body.nodes.iter().enumerate().map(|(i, n)| (n.name.as_str(), i)).collect(); let bone2: HashMap<&str, usize> = out.nodes.iter().enumerate().map(|(i, n)| (n.name.as_str(), i)).collect();
            for (i2, n2) in out.nodes.iter().enumerate() {
                if out.j["nodes"][i2]["mesh"].is_null() || !only(&n2.name) { continue }
                let (src, springs) = match n2.name.split_once("__") { Some((slot, piece)) => { let f = frand::piece_file(parts::base(slot), piece); (Src::new(&frand::read(&f, &format!("{id}.glb")).unwrap()).unwrap(), frand::read_json(&f, &format!("{id}.json")).unwrap_or_default()) } None => (body_src(e, s), Value::Null) };
                let spots = src.places(|i| src.nodes[i].t); let i = src.nodes.iter().position(|n| n.name == n2.name && !src.j["nodes"][src.nodes.iter().position(|x| x.name == n.name).unwrap()]["mesh"].is_null()).unwrap();
                let rules = rules(&e.body); let place = |n: &str| -> Mat4 {
                    if let Some(x) = soft(&rules).find(|x| x["bone"] == n) { return blend(&follows(x, &bone, &idle, idle[bone[n]]), &at) * Mat4::from_scale(m.grows(n)) }
                    if let Some(b) = bone.get(n) { return at[*b] }
                    let e = list(&springs["springs"]).iter().flat_map(|x| list(&x["chains"])).flat_map(list).find(|x| x["bone"] == n).unwrap(); let home = spots[src.nodes.iter().position(|x| x.name == n).unwrap()];
                    e["follows"].as_object().unwrap().iter().fold(Mat4::ZERO, |m, (f, w)| m + at[bone[f.as_str()]] * idle[bone[f.as_str()]].inverse() * home * w.as_f64().unwrap() as f32) };
                let keys = list(&src.j["meshes"][idx(&src.j["nodes"][i]["mesh"]).unwrap()]["extras"]["targetNames"]).len();
                for key in std::iter::once(None).chain((0..keys).map(Some)) {
                    let (a, b) = (corners(&src, i, key, &place), corners(&out, i2, key, &|n| at2[bone2[n]]));
                    for (k, v) in &b { let a = &a[k]; assert_eq!(a.len(), v.len(), "{} {k}", n2.name); for (x, y) in a.iter().zip(v) { let d = x.distance(*y); if t.is_none() { r.0 = r.0.max(d) } else { r.1 = r.1.max(d) } } }
                }
            }
        }
        r
    }
    pub fn valid(d: &[u8], who: &str) -> Src {
        let g = gltf::Gltf::from_slice(d).unwrap_or_else(|e| panic!("{who}: {e}")); assert_eq!(g.skins().count(), 1, "{who}"); let n = g.skins().next().unwrap().joints().count(); let blob = g.blob.clone().unwrap();
        let mut names = BTreeSet::new(); for x in g.nodes() { assert!(names.insert(x.name().unwrap().to_string()), "{who}: two nodes called {}", x.name().unwrap()); assert_eq!(x.transform().decomposed().2, [1.0; 3], "{who}") }
        for p in g.meshes().flat_map(|m| m.primitives().collect::<Vec<_>>()) {
            let r = p.reader(|_| Some(&blob)); let pos: Vec<_> = r.read_positions().unwrap().collect(); assert!(pos.iter().flatten().all(|x| x.is_finite())); assert!(r.read_indices().unwrap().into_u32().all(|i| (i as usize) < pos.len()));
            assert!(r.read_normals().unwrap().all(|x| (Vec3::from(x).length() - 1.0).abs() < 1e-3), "{who}: normals");
            for (o, w) in r.read_joints(0).unwrap().into_u16().zip(r.read_weights(0).unwrap().into_f32()) { assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-4, "{who}"); let o: Vec<u16> = (0..4).filter(|k| w[*k] > 0.0).map(|k| o[k]).collect(); assert!(o.iter().all(|x| (*x as usize) < n) && o.iter().collect::<BTreeSet<_>>().len() == o.len(), "{who}: {o:?}") }
        }
        Src::new(d).unwrap()
    }
    /// Idle it must be exactly the app; walking, the measures baked into the mesh may differ a bit where two bones meet.
    #[test] fn body_is_the_same_as_in_the_app() {
        for (b, _) in crate::BODIES.iter() { for way in 0..4 {
            let (mut e, mut m, s) = app(b); for p in m.cat.parts.clone() { if p.clothing { m.cat.wear(&mut e.parts, &p.base, "none") } } if way > 0 { extremes(&mut m, |i| way == 1 || way == 2 && i % 2 == 0) }
            let (idle, walk) = far(&e, &m, &s, &|_| true); println!("{b} {way}: idle {idle} walking {walk}"); assert!(idle < 2e-5, "{b} {way}: {idle}"); assert!(walk < if way == 0 { 2e-4 } else { 0.012 }, "{b} {way}: {walk}");
        } }
    }
    #[test] fn every_piece_is_the_same_as_in_the_app() {
        for (b, _) in crate::BODIES.iter() {
            let (e, mut m, s) = app(b); extremes(&mut m, |i| i % 3 == 0); let mut worst = (0.0f32, 0.0f32, String::new());
            for p in m.cat.parts.clone() { for v in &p.variants { if !s.fits(b, &p.slots()[0], &v.id) { continue }
                let mut e = State { body: b.to_string(), parts: e.parts.clone(), ..default() }; m.cat.wear(&mut e.parts, &p.base, &v.id); let n = format!("__{}", v.id);
                let (idle, walk) = far(&e, &m, &s, &|x| x.ends_with(&n) && parts::base(x.split("__").next().unwrap()) == p.base); assert!(idle < 2e-5, "{b} {}/{}: {idle}", p.base, v.id); worst.0 = worst.0.max(idle); if walk > worst.1 { worst.1 = walk; worst.2 = format!("{}/{}", p.base, v.id) } if walk > 0.004 { println!("{b} {}/{} {walk}", p.base, v.id) }
            } }
            println!("{b} {worst:?}"); assert!(worst.1 < 0.02, "{worst:?}");
        }
    }
    /// GLB_OUT=folder leaves the files there, to look at them.
    #[test] fn saved_characters_export() {
        for n in crate::sheet::listing() {
            let (mut e, mut m, mut s) = app(crate::BODIES[0].0); character::open_file(&crate::sheet::file(&n), &m, &s).unwrap().wear(&mut s, &mut m, &mut e).unwrap(); let d = build(&e, &m, &s).unwrap(); let g = valid(&d, &n);
            println!("{n}: {} KB, {} materials, {} images, {} bones", d.len() / 1024, list(&g.j["materials"]).len(), list(&g.j["images"]).len(), list(&g.j["skins"][0]["joints"]).len());
            if let Ok(p) = std::env::var("GLB_OUT") { std::fs::write(format!("{p}/{n}.glb"), &d).unwrap() }
        }
    }
    #[test] fn hidden_things_stay_out() {
        let (mut e, m, s) = app("male"); m.cat.wear(&mut e.parts, "hat", "none"); let count = |e: &State| { let g = Src::new(&build(e, &m, &s).unwrap()).unwrap(); let b = list(&g.j["meshes"]).iter().find(|x| x["name"] == "Body").unwrap().clone(); list(&b["primitives"]).iter().map(|p| idx(&g.j["accessors"][idx(&p["indices"]).unwrap()]["count"]).unwrap()).sum::<usize>() };
        let dressed = count(&e); for p in &m.cat.parts { if p.clothing { m.cat.wear(&mut e.parts, &p.base, "none") } } assert!(dressed < count(&e));
        let g = Src::new(&build(&e, &m, &s).unwrap()).unwrap(); assert!(!g.nodes.iter().any(|n| n.name.ends_with(SHAPE)) && !g.nodes.iter().any(|n| n.name.starts_with("spring_shirt")));
        let off = m.cat.off(&e.parts); assert!(!off.is_empty() && !list(&g.j["materials"]).iter().any(|x| off.contains(text(&x["name"]))));
    }
    #[test] fn pattern_goes_along() {
        let (mut e, m, s) = app("male"); e.parts = parts::read_in(&m.cat, Some(&json!({"shirt": {"piece": "tshirt", "pattern": {"drawing": "stripes"}}})), &mut vec![]); let d = build(&e, &m, &s).unwrap(); let g = valid(&d, "pattern");
        if let Ok(p) = std::env::var("GLB_OUT") { std::fs::write(format!("{p}/pattern.glb"), &d).unwrap() }
        let x = list(&g.j["materials"]).iter().find(|x| x["name"] == "fabric_shirt").unwrap(); let t = &g.j["textures"][idx(&x["pbrMetallicRoughness"]["baseColorTexture"]["index"]).unwrap()]; assert_eq!(g.j["samplers"][idx(&t["sampler"]).unwrap()]["wrapS"], 10497); assert_eq!(x["pbrMetallicRoughness"]["baseColorFactor"], json!([1.0, 1.0, 1.0, 1.0]));
    }
    #[test] fn expression_and_credit_go_along() {
        let (mut e, m, s) = app("female"); e.face.insert("mouth_smile".into(), 1.0); m.cat.wear(&mut e.parts, "hat", "cowboy"); let g = valid(&build(&e, &m, &s).unwrap(), "face"); assert!(text(&g.j["asset"]["copyright"]).contains("hat/cowboy"));
        let x = list(&g.j["meshes"]).iter().find(|x| list(&x["extras"]["targetNames"]).iter().any(|k| k == "mouth_smile")).unwrap(); let i = list(&x["extras"]["targetNames"]).iter().position(|k| k == "mouth_smile").unwrap(); assert_eq!(x["weights"][i], json!(1.0));
    }
}
