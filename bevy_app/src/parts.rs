//! The character's parts: which pieces each has and what can be changed. It all comes from Blender: the parts in the body's .frand, each piece in its own (recipes: blender/parts/*.json).
//! Nothing here knows "eye" or "hair": new parts, pieces and fields show up on their own.
use crate::State;
use bevy::{asset::RenderAssetUsages, camera::Hdr, image::{CompressedImageFormats, ImageType}, post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter}, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};
use serde_json::{json, Map, Value};
use std::{collections::{BTreeMap, BTreeSet}, sync::LazyLock};

#[derive(Clone, Copy, PartialEq, Debug)] pub enum FieldValue { Color([f32; 3]), Number(f32), Nothing, /** Drawing: which of the options list. */ Choice(usize) }
/// A field: a color or a number. "iris.top" lives in the Iris group.
#[derive(Clone, PartialEq)]
pub struct Field { pub id: String, pub group: Vec<String>, pub name: String, pub kind: String, pub default_val: FieldValue, pub on: [f32; 3], pub limits: (f32, f32), /** It goes in steps of this (0 = any number). */ pub step: f32, pub options: Vec<String>, folder: String, pub targets: Vec<String>, palette: bool, pub channel: String, pub follows: String }
#[derive(Clone, PartialEq)] pub struct Variant { pub id: String, pub name: String, pub covers: Vec<String>, pub fields: Vec<Field> }
#[derive(Clone, PartialEq)] pub struct Part { pub base: String, pub name: String, pub tab: String, pub sides: bool, pub clothing: bool, pub optional: bool, pub default_val: String, pub variants: Vec<Variant> }
#[derive(Clone, PartialEq, Default)] pub struct Catalog { pub parts: Vec<Part>, palettes: BTreeMap<String, Palette> }
/// A slot's image: size, place of each color and the layers of the painted areas.
#[derive(Clone, PartialEq)] struct Palette { side: usize, cells: BTreeMap<String, [usize; 4]>, paints: BTreeMap<String, Vec<Value>> }
/// What a slot (eye_L, mouth, pants...) is using. A field that is not in `values` is at its factory value.
#[derive(Clone, PartialEq, Debug)] pub struct Use { pub piece: String, pub values: BTreeMap<String, FieldValue> }
pub type Uses = BTreeMap<String, Use>;

pub fn base(slot: &str) -> &str { slot.split('_').next().unwrap() }
pub fn color(h: &str) -> Option<[f32; 3]> { let c = LinearRgba::from(Srgba::hex(h).ok()?); Some([c.red, c.green, c.blue]) }
pub fn hexa(c: [f32; 3]) -> String { Srgba::from(LinearRgba::rgb(c[0], c[1], c[2])).to_hex()[..7].to_string() }
fn field(d: &Value) -> Field {
    let t = |k: &str| d[k].as_str().unwrap_or("").to_string(); let n = |k: &str| d[k].as_f64().unwrap_or(0.0) as f32; let l = |k: &str| -> Vec<String> { d[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect() };
    let options: Vec<String> = l("options");
    let default_val = match &d["default"] { Value::String(x) if t("kind") == "drawing" => FieldValue::Choice(options.iter().position(|o| o == x).expect("drawing")), Value::String(h) => FieldValue::Color(color(h).expect("color")), Value::Number(_) => FieldValue::Number(n("default")), _ => FieldValue::Nothing };
    Field { id: t("id"), group: l("group"), name: t("name"), kind: t("kind"), default_val, on: color(&t("on")).unwrap_or_default(), limits: (n("min"), n("max")), step: n("step"), options, folder: t("folder"), targets: l("targets"), palette: d["palette"] == json!(true), channel: t("channel"), follows: t("follows") }
}
impl Field {
    /// Only the part's own pieces know how to use it: painted on the palette, inside a group or a drawing.
    pub fn special(&self) -> bool { self.palette || !self.group.is_empty() || self.kind == "drawing" }
    /// Is it this same field, whatever its name, factory value and drawings?
    pub fn like(&self, c: &Value) -> bool {
        let mut d = c.clone(); d["default"] = Value::Null; let (mut a, mut b) = (field(&d), self.clone()); a.default_val = FieldValue::Nothing; b.default_val = FieldValue::Nothing; a.options.clear(); b.options.clear(); a.name.clone_from(&b.name); a == b
    }
}
impl Variant {
    pub fn load(v: &Value) -> Self { let t = |k: &str| v[k].as_str().unwrap_or("").to_string(); Self { id: t("id"), name: t("name"), covers: v["covers"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect(), fields: v["fields"].as_array().into_iter().flatten().map(field).collect() } }
}
impl Use {
    pub fn value(&self, d: &Field) -> FieldValue { self.values.get(&d.id).copied().unwrap_or(d.default_val) }
    pub fn by(&mut self, d: &Field, v: FieldValue) { if v == d.default_val { self.values.remove(&d.id); } else { self.values.insert(d.id.clone(), v); } }
}
impl Part {
    pub fn slots(&self) -> Vec<String> { if self.sides { vec![format!("{}_L", self.base), format!("{}_R", self.base)] } else { vec![self.base.clone()] } }
    /// The piece's fields. With no piece ("none"), the color stays stored.
    pub fn fields(&self, piece: &str) -> Vec<&Field> {
        match self.variants.iter().find(|v| v.id == piece) { Some(v) => v.fields.iter().collect(), None => self.variants.first().into_iter().flat_map(|v| &v.fields).filter(|d| d.id == "color").collect() }
    }
    pub fn has(&self, piece: &str) -> bool { self.clothing && piece == "none" || self.variants.iter().any(|v| v.id == piece) }
}
impl Catalog {
    pub fn load(parts: &Value, palettes: &Value) -> Self {
        let t = |d: &Value, k: &str| d[k].as_str().unwrap_or("").to_string();
        Self { parts: parts.as_array().expect("parts").iter().map(|p| Part { base: t(p, "base"), name: t(p, "name"), tab: t(p, "tab"), sides: p["sides"] == json!(true), clothing: p["clothing"] == json!(true), optional: p["optional"] == json!(true), default_val: t(p, "default"), variants: vec![] }).collect(), palettes: palettes.as_object().expect("palettes").iter().map(|(b, p)| (b.clone(), Palette { side: p["side"].as_u64().unwrap() as usize, cells: serde_json::from_value(p["cells"].clone()).unwrap(), paints: serde_json::from_value(p["paints"].clone()).unwrap() })).collect() }
    }
    pub fn part(&self, b: &str) -> Option<&Part> { self.parts.iter().find(|p| p.base == b) }
    pub fn factory(&self) -> Uses { self.parts.iter().flat_map(|p| p.slots().into_iter().map(|s| (s, Use { piece: p.default_val.clone(), values: default() }))).collect() }
    pub fn wear(&self, u: &mut Uses, b: &str, piece: &str) { for s in self.part(b).into_iter().flat_map(Part::slots) { if let Some(x) = u.get_mut(&s) { x.piece = piece.into() } } }
    pub fn fields(&self, u: &Uses, slot: &str) -> Vec<&Field> { match (self.part(base(slot)), u.get(slot)) { (Some(p), Some(x)) => p.fields(&x.piece), _ => vec![] } }
    /// The color that shows: the field's or, when off, the one it follows. `None` = the chunk vanishes.
    fn color(&self, u: &Uses, skin: [f32; 3], slot: &str, id: &str, turns: u8) -> Option<[f32; 3]> {
        let d = self.fields(u, slot).into_iter().find(|d| d.id == id)?;
        match u[slot].value(d) { FieldValue::Color(c) => return Some(c), FieldValue::Number(_) | FieldValue::Choice(_) => return None, FieldValue::Nothing if d.follows.is_empty() || turns == 0 => return None, _ => {} }
        if d.follows == "skin" { return Some(skin) }
        let (b, k) = d.follows.split_once('.')?; if b.is_empty() { return self.color(u, skin, slot, k, turns - 1) }
        let ss = self.part(b)?.slots(); let side = slot.rsplit_once('_').map(|x| x.1).unwrap_or("");
        self.color(u, skin, ss.iter().find(|s| s.ends_with(&format!("_{side}"))).unwrap_or(&ss[0]), k, turns - 1)
    }
    /// How much this part sways (1 = factory).
    pub fn motion(&self, u: &Uses, slot: &str) -> f32 { match self.fields(u, slot).into_iter().find(|d| d.channel == "motion").map(|d| u[slot].value(d)) { Some(FieldValue::Number(n)) => n, _ => 1.0 } }
    /// Skin that vanishes under what is worn.
    pub fn covered(&self, u: &Uses) -> Vec<String> { u.iter().filter_map(|(s, x)| self.part(base(s))?.variants.iter().find(|v| v.id == x.piece)).flat_map(|v| v.covers.clone()).collect() }
    /// Optional chunks that do not show (an uncolored nail, for example), by material name.
    pub fn off(&self, u: &Uses) -> BTreeSet<String> {
        u.keys().flat_map(|s| self.fields(u, s).into_iter().filter(|d| !d.palette && d.kind == "optional_color" && d.follows.is_empty() && u[s].value(d) == FieldValue::Nothing).flat_map(move |d| d.targets.iter().map(move |m| format!("fabric_{s}+{m}")))).collect()
    }
    /// Material -> how it looks.
    pub fn paints(&self, u: &Uses, skin: [f32; 3]) -> BTreeMap<String, Paint> {
        let mut r: BTreeMap<String, Paint> = BTreeMap::new();
        for (s, x) in u {
            let (fields, pal) = (self.fields(u, s), &self.palettes.get(base(s))); let mut cels = vec![];
            for d in fields.iter().filter(|d| d.channel == "color") {
                let Some(c) = self.color(u, skin, s, &d.id, 4) else { continue };
                for m in &d.targets {
                    if d.palette { if let Some(l) = pal.and_then(|p| p.cells.get(m)) { cels.push(Cel { place: *l, layers: vec![Layer { shape: Shape::Full, color: c, glow: 0.0 }] }) } }
                    else { r.insert(if m == "fabric" { format!("fabric_{s}") } else { format!("fabric_{s}+{m}") }, Paint::Color(c)); }
                }
            }
            let Some(pal) = pal else { continue };
            let color = |k: &Value| self.color(u, skin, s, k.as_str()?, 4); let found = |k: &Value| fields.iter().find(|d| Some(d.id.as_str()) == k.as_str()).map(|d| (*d, x.value(d)));
            let num = |k: &Value, without: f32| if k.is_null() { Some(without) } else { match found(k)?.1 { FieldValue::Number(n) => Some(n), _ => None } };
            let four = |v: &Value| -> [f32; 4] { std::array::from_fn(|i| v[i].as_f64().unwrap_or(0.0) as f32) };
            for (m, cs) in &pal.paints {
                // a layer using a field the piece does not have is left out
                let layers: Vec<Layer> = cs.iter().filter_map(|c| { let glow = num(&c["glow"], 0.0)?; Some(
                    if c["gradient"].is_array() { Layer { shape: Shape::Gradient(color(&c["gradient"][0])?), color: color(&c["gradient"][1])?, glow } }
                    else if c["ellipse"].is_array() { Layer { shape: Shape::Ellipse(four(&c["ellipse"]), false), color: color(&c["color"])?, glow } }
                    else if c["outside"].is_array() { Layer { shape: Shape::Ellipse(four(&c["outside"]), true), color: color(&c["color"])?, glow } }
                    else { let (d, FieldValue::Choice(i)) = found(&c["drawing"])? else { return None }; if d.options[i] == "none" { return None } let file = format!("{}/{}", d.folder, d.options[i]);
                        if !c["repeat"].is_null() { return Some(Layer { shape: Shape::Pattern(file, (num(&c["repeat"], 1.0)?.round() as usize).max(1)), color: color(&c["color"])?, glow }) }
                        let mut at = four(&c["at"]); let e = num(&c["scale"], 1.0)?; at[2] *= e; at[3] *= e; Layer { shape: Shape::Drawing(file, at), color: color(&c["color"])?, glow } }) }).collect();
                if layers.is_empty() { continue }
                if m == "fabric" { let k = format!("fabric_{s}"); if let Some(Paint::Color(c)) = r.get(&k) { let c = *c; r.insert(k, Paint::Fabric(std::iter::once(Layer { shape: Shape::Full, color: c, glow: 0.0 }).chain(layers).collect())); } continue }
                if let Some(l) = pal.cells.get(m) { cels.push(Cel { place: *l, layers }) }
            }
            if !cels.is_empty() { r.insert(format!("palette_{s}"), Paint::Palette(pal.side, cels)); }
        }
        r
    }
    /// Runs every frame: only looks at the glow numbers, paints nothing.
    pub fn glows(&self, u: &Uses) -> bool {
        u.iter().any(|(s, x)| self.palettes.get(base(s)).is_some_and(|p| p.paints.values().flatten().filter_map(|c| c["glow"].as_str()).any(|k| self.fields(u, s).iter().any(|d| d.id == k && matches!(x.value(d), FieldValue::Number(n) if n > 0.0)))))
    }
}
/// One paint layer. Measures from -1 to 1 inside the area.
#[derive(Clone, PartialEq, Debug)] pub struct Layer { shape: Shape, color: [f32; 3], glow: f32 }
#[derive(Clone, PartialEq, Debug)] pub enum Shape { Full, /** bottom color */ Gradient([f32; 3]), /** x, y, width, height; paint outside? */ Ellipse([f32; 4], bool), /** file and place */ Drawing(String, [f32; 4]), /** file, side by side this many times */ Pattern(String, usize) }
/// A chunk of the palette and what is painted on it, back to front.
#[derive(Clone, PartialEq, Debug)] pub struct Cel { place: [usize; 4], layers: Vec<Layer> }
#[derive(Clone, PartialEq, Debug)] pub enum Paint { Color([f32; 3]), Palette(usize, Vec<Cel>), /** Cloth with a pattern. */ Fabric(Vec<Layer>) }
impl Paint { pub fn glows(&self) -> bool { matches!(self, Paint::Palette(_, cs) if cs.iter().any(|c| c.layers.iter().any(|x| x.glow > 0.0))) } }
/// The PNGs in the bodies' .frand, read once: "iris/rays" -> width, height, pixels.
static DRAWINGS: LazyLock<BTreeMap<String, (usize, usize, Vec<u8>)>> = LazyLock::new(|| {
    let mut r = BTreeMap::new();
    for (n, b) in crate::frand::drawings() {
        let loaded = Image::from_buffer(&b, ImageType::Extension("png"), CompressedImageFormats::NONE, true, default(), RenderAssetUsages::default()).ok().and_then(|im| im.convert(TextureFormat::Rgba8UnormSrgb));
        match loaded { Some(im) if im.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb => { let t = im.size(); r.insert(n, (t.x as usize, t.y as usize, im.data.unwrap_or_default())); } _ => eprintln!("DRAWING with error: {n}") }
    }
    r
});
impl Layer {
    /// Color (0 to 1, as on screen) and how much it covers the point (x, y from -1 to 1). The same math is in Blender (pieces_panel.py, "layer").
    fn point(&self, des: Option<&(usize, usize, Vec<u8>)>, x: f32, y: f32, w: f32, h: f32) -> ([f32; 3], f32) {
        let s = |c: [f32; 3]| { let x = Srgba::from(LinearRgba::rgb(c[0], c[1], c[2])); [x.red, x.green, x.blue] };
        match &self.shape {
            Shape::Full => (self.color, 1.0), // already done (see palette)
            Shape::Gradient(a) => { let (a, z) = (s(*a), self.color); let t = (((y + 1.0) / 2.0 - 0.15) / 0.7).clamp(0.0, 1.0); let t = t * t * (3.0 - 2.0 * t); (std::array::from_fn(|i| a[i] + (z[i] - a[i]) * t), 1.0) }
            Shape::Ellipse([cx, cy, rx, ry], outside) => { let d = (1.0 - (((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2)).sqrt()) * (rx * w).min(ry * h) / 2.0; (self.color, (if *outside { -d } else { d } + 0.5).clamp(0.0, 1.0)) }
            Shape::Drawing(_, [cx, cy, rx, ry]) => {
                let (u, v) = ((x - cx) / rx, (y - cy) / ry); if u.abs() > 1.0 || v.abs() > 1.0 { return (self.color, 0.0) }
                self.at(des, (u + 1.0) / 2.0, (v + 1.0) / 2.0)
            }
            // the average of 4 spots: a small drawing does not get jagged
            Shape::Pattern(_, n) => {
                let n = *n as f32; let (mut k, mut a) = ([0.0; 3], 0.0f32);
                for (i, j) in [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] { let go = |x: f32, d: f32, side: f32| (((x + 1.0) / 2.0 + d / side) * n).rem_euclid(1.0); let (q, z) = self.at(des, go(x, i, w), go(y, j, h)); for p in 0..3 { k[p] += q[p] * z } a += z }
                (if a > 0.0 { k.map(|x| x / a) } else { self.color }, a / 4.0)
            }
        }
    }
    /// The drawing at a point (0 to 1).
    fn at(&self, des: Option<&(usize, usize, Vec<u8>)>, u: f32, v: f32) -> ([f32; 3], f32) {
                let Some((dw, dh, px)) = des else { return (self.color, 0.0) };
                let (fx, fy) = ((u * *dw as f32 - 0.5).clamp(0.0, (dw - 1) as f32), (v * *dh as f32 - 0.5).clamp(0.0, (dh - 1) as f32)); let (i, j) = (fx as usize, fy as usize); let (i2, j2) = ((i + 1).min(dw - 1), (j + 1).min(dh - 1)); let (fx, fy) = (fx - i as f32, fy - j as f32);
                let p = |i: usize, j: usize, q: usize| px[((dh - 1 - j) * dw + i) * 4 + q] as f32 / 255.0; // in the file the first row is the top one
                let q = |q: usize| (p(i, j, q) * (1.0 - fx) + p(i2, j, q) * fx) * (1.0 - fy) + (p(i, j2, q) * (1.0 - fx) + p(i2, j2, q) * fx) * fy;
                ([q(0) * self.color[0], q(1) * self.color[1], q(2) * self.color[2]], q(3))
    }
}
/// A slot's palette and only the part that glows. In the first one's alpha: how much it glows (cel shading uses it).
pub fn palette(side: usize, cs: &[Cel]) -> (Image, Image) {
    let s = |c: [f32; 3]| { let x = Srgba::from(LinearRgba::rgb(c[0], c[1], c[2])); [x.red, x.green, x.blue] }; let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    let (mut color, mut light) = (vec![255u8; side * side * 4], vec![0u8; side * side * 4]);
    for p in color.chunks_exact_mut(4) { p[3] = 0 } for p in light.chunks_exact_mut(4) { p[3] = 255 }
    for c in cs {
        let [x0, y0, w, h] = c.place; let layers: Vec<(Layer, Option<&(usize, usize, Vec<u8>)>)> = c.layers.iter().map(|k| (Layer { color: s(k.color), ..k.clone() }, if let Shape::Drawing(n, _) | Shape::Pattern(n, _) = &k.shape { DRAWINGS.get(n) } else { None })).collect();
        for j in 0..h { for i in 0..w {
            let (x, y) = ((i as f32 + 0.5) / w as f32 * 2.0 - 1.0, (j as f32 + 0.5) / h as f32 * 2.0 - 1.0); let (mut k, mut br) = ([1.0f32; 3], 0.0f32);
            for (c, d) in &layers { let (q, a) = c.point(*d, x, y, w as f32, h as f32); for n in 0..3 { k[n] += (q[n] - k[n]) * a } br += (c.glow - br) * a }
            let o = ((side - 1 - y0 - j) * side + x0 + i) * 4; for n in 0..3 { color[o + n] = b(k[n]) } color[o + 3] = b(br);
            if br > 0.0 { let l = LinearRgba::from(Srgba::rgb(k[0], k[1], k[2])) * br; let l = s([l.red, l.green, l.blue]); for n in 0..3 { light[o + n] = b(l[n]) } }
        } }
    }
    (picture(side, color, 8), picture(side, light, 8))
}
/// A cloth's image, that goes side by side all over it.
pub fn fabric(layers: &[Layer]) -> Image {
    let n = CLOTH; let mut px = palette(n, &[Cel { place: [0, 0, n, n], layers: layers.to_vec() }]).0.data.unwrap_or_default(); px.truncate(n * n * 4); for p in px.chunks_exact_mut(4) { p[3] = 255 } repeated(picture(n, px, 1))
}
pub const CLOTH: usize = 512;
fn repeated(mut im: Image) -> Image { let mut s = bevy::image::ImageSamplerDescriptor::linear(); s.set_address_mode(bevy::image::ImageAddressMode::Repeat); s.anisotropy_clamp = 8; im.sampler = bevy::image::ImageSampler::Descriptor(s); im }
/// A piece's texture with smaller versions. Only square and with side 2, 4, 8... (the importer leaves it so).
pub fn with_mips(im: &Image) -> Option<Image> {
    let t = im.size(); let px = im.data.clone()?;
    if t.x != t.y || !t.x.is_power_of_two() || im.texture_descriptor.format != TextureFormat::Rgba8UnormSrgb || px.len() != (t.x * t.y * 4) as usize { return None }
    let mut r = picture(t.x as usize, px, 1); let mut s = bevy::image::ImageSamplerDescriptor::linear(); s.set_address_mode(bevy::image::ImageAddressMode::Repeat); r.sampler = bevy::image::ImageSampler::Descriptor(s); Some(r)
}
/// With smaller versions (does not flicker from afar). Stops when a chunk (in the palette, a little square: 1/8 of the side) would have less than 4 pixels.
fn picture(side: usize, px: Vec<u8>, chunks: usize) -> Image {
    let (mut all_items, mut level, mut l, mut n) = (px.clone(), px, side, 1u32);
    while l / 2 / chunks >= 4 {
        let m = l / 2; let mut v = vec![0u8; m * m * 4];
        for j in 0..m { for i in 0..m { for q in 0..4 { let p = |a: usize, b: usize| level[((j * 2 + b) * l + i * 2 + a) * 4 + q] as u32; v[(j * m + i) * 4 + q] = ((p(0, 0) + p(1, 0) + p(0, 1) + p(1, 1) + 2) / 4) as u8 } } }
        all_items.extend(&v); level = v; l = m; n += 1;
    }
    let mut im = Image::new_uninit(Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    im.texture_descriptor.mip_level_count = n; im.data = Some(all_items); im.sampler = bevy::image::ImageSampler::linear(); im
}
// ---------- in the sheet: {"eye": {"piece": ..., "iris": {"top": ...}}}, or "eye_L" and "eye_R" when the sides differ. Only what is not at factory values ----------
fn write_one(cat: &Catalog, u: &Uses, s: &str) -> Value {
    let mut j = json!({ "piece": u[s].piece });
    for d in cat.fields(u, s) {
        let v = match (u[s].value(d), d.default_val) {
            (FieldValue::Color(a), FieldValue::Color(b)) if hexa(a) == hexa(b) => continue, (FieldValue::Color(a), _) => json!(hexa(a)),
            (FieldValue::Number(a), FieldValue::Number(b)) if (a - b).abs() < 0.0005 => continue, (FieldValue::Number(a), _) => json!((a as f64 * 1000.0).round() / 1000.0),
            (FieldValue::Choice(a), b) => if b == FieldValue::Choice(a) { continue } else { json!(d.options[a]) },
            (FieldValue::Nothing, FieldValue::Nothing) => continue, (FieldValue::Nothing, _) => Value::Null,
        };
        let mut x = &mut j; let ids: Vec<&str> = d.id.split('.').collect(); for g in &ids[..ids.len() - 1] { if x.get(g).is_none() { x[*g] = json!({}) } x = &mut x[*g]; } x[ids[ids.len() - 1]] = v;
    }
    j
}
pub fn write_out(cat: &Catalog, u: &Uses) -> Value {
    let mut r = Map::new();
    for p in &cat.parts {
        if p.optional && u[&p.base].piece == "none" { continue }
        let ss = p.slots(); let js: Vec<Value> = ss.iter().map(|s| write_one(cat, u, s)).collect();
        if js.iter().all(|x| *x == js[0]) { r.insert(p.base.clone(), js[0].clone()); } else { for (s, x) in ss.into_iter().zip(js) { r.insert(s, x); } }
    }
    Value::Object(r)
}
fn joint(a: &mut Value, b: &Value) { match (a, b) { (Value::Object(a), Value::Object(b)) => for (k, v) in b { joint(a.entry(k.clone()).or_insert(Value::Null), v) }, (a, b) => *a = b.clone() } }
fn ids(j: &Value, before: &str, r: &mut Vec<String>) { for (k, v) in j.as_object().into_iter().flatten() { if v.is_object() { ids(v, &format!("{before}{k}."), r) } else { r.push(format!("{before}{k}")) } } }
/// What is missing stays at factory values; what does not exist is ignored and becomes a warning.
pub fn read_in(cat: &Catalog, j: Option<&Value>, warnings: &mut Vec<String>) -> Uses {
    let mut u = cat.factory(); let empty = json!({}); let j = j.filter(|x| x.is_object()).unwrap_or(&empty);
    for k in j.as_object().unwrap().keys() { if cat.part(k).is_none() && !u.contains_key(k) { warnings.push(format!("part '{k}' does not exist")) } }
    for p in &cat.parts { for s in p.slots() {
        let mut x = json!({}); for k in [&p.base, &s] { if let Some(y) = j.get(k).filter(|y| y.is_object()) { joint(&mut x, y) } }
        let use_ = u.get_mut(&s).unwrap();
        if let Some(v) = x.as_object_mut().unwrap().remove("piece") { let v = v.as_str().unwrap_or(""); if p.has(v) { use_.piece = v.into() } else { warnings.push(format!("{s} '{v}' does not exist")) } }
        let cs = p.fields(&use_.piece).into_iter().cloned().collect::<Vec<_>>(); let mut has = vec![]; ids(&x, "", &mut has);
        for k in &has { if !cs.iter().any(|d| &d.id == k) { warnings.push(format!("'{s}.{k}' does not apply to {}", use_.piece)) } }
        for d in &cs {
            let Some(y) = x.pointer(&format!("/{}", d.id.replace('.', "/"))) else { continue };
            let v = if y.is_null() && d.kind == "optional_color" { Some(FieldValue::Nothing) } else if d.kind == "number" { y.as_f64().map(|n| { let n = n as f32; if n < d.limits.0 || n > d.limits.1 { warnings.push(format!("{s}.{} out of limits", d.id)) } FieldValue::Number(n.clamp(d.limits.0, d.limits.1)) }) } else if d.kind == "drawing" { d.options.iter().position(|o| y.as_str() == Some(o)).map(FieldValue::Choice) } else { y.as_str().and_then(color).map(FieldValue::Color) };
            match v { Some(v) => use_.by(d, v), None => warnings.push(format!("{s}.{} has an error", d.id)) }
        }
    } }
    u
}
/// The halo around glowing things only turns on when something glows: without glow, the image is the same as always.
pub fn halo(mut c: Commands, est: Res<State>, med: Res<crate::Measures>, cams: Query<(Entity, Has<Bloom>), With<crate::Gaze>>) {
    let glows = med.cat.glows(&est.parts);
    // without cel shading light skin goes above 1: the limit rises so only the eye glows
    let bound = if est.cel.on { 1.0 } else { 2.2 };
    for (e, has) in &cams {
        if glows && (!has || est.is_changed()) { c.entity(e).insert(Bloom { intensity: 0.7, low_frequency_boost: 0.1, high_pass_frequency: 0.6, prefilter: BloomPrefilter { threshold: bound, threshold_softness: 0.0 }, composite_mode: BloomCompositeMode::Additive, ..Bloom::NATURAL }); }
        if !glows && has { c.entity(e).remove::<(Bloom, Hdr)>(); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn cat() -> Catalog { crate::Measures::load(&crate::BODIES).cat }
    fn loaded(j: Value) -> (Uses, Vec<String>) { let mut a = vec![]; (read_in(&cat(), Some(&j), &mut a), a) }
    #[test] fn round_trip() {
        let c = cat(); let wanted = json!({"eye_L": {"piece": "angry", "iris": {"bottom": "#FF8800", "incandescence": 0.5}}, "eye_R": {"piece": "anime"}, "hand": {"piece": "default", "nail": "#FF0000"}, "hair-back": {"piece": "twintails", "motion": 1.7, "elastic": {"color": "#00FF00"}}, "eyebrow": {"piece": "normal", "color": null}});
        let (u, a) = loaded(wanted.clone()); assert!(a.is_empty(), "{a:?}"); let e = write_out(&c, &u); for (k, v) in wanted.as_object().unwrap() { assert_eq!(&e[k], v, "{k}") } assert_eq!(read_in(&c, Some(&e), &mut vec![]), u);
        for (_, v) in write_out(&c, &c.factory()).as_object().unwrap() { assert_eq!(v.as_object().unwrap().len(), 1, "at factory values it only stores the piece: {v}") }
    }
    #[test] fn side_overrides_pair() { let (u, a) = loaded(json!({"eye": {"piece": "round", "iris": {"top": "#FF0000"}}, "eye_R": {"iris": {"top": "#0000FF"}}})); assert!(a.is_empty()); assert_eq!((u["eye_L"].piece.as_str(), u["eye_R"].piece.as_str()), ("round", "round")); assert_eq!(u["eye_R"].values["iris.top"], FieldValue::Color([0.0, 0.0, 1.0])); assert_eq!(u["eye_L"].values["iris.top"], FieldValue::Color([1.0, 0.0, 0.0])); }
    #[test] fn bad_input_warns() { let (u, a) = loaded(json!({"wing": {}, "eye": {"piece": "laser", "iris": {"top": "zz", "incandescence": 9, "x": 1}}, "foot_L": {"nail": "#FF0000"}, "mouth": 3})); assert_eq!(a.len(), 10, "{a:?}"); assert_eq!(u["eye_L"].piece, "anime"); assert_eq!(u["eye_L"].values["iris.incandescence"], FieldValue::Number(1.0)); }
    #[test] fn each_piece_shows_only_what_it_has() {
        let c = cat(); let ids = |b: &str, v: &str| c.part(b).unwrap().fields(v).iter().map(|d| d.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids("hair-back", "short"), ["color"]); assert_eq!(ids("hair-back", "ponytail"), ["color", "motion"]); assert_eq!(ids("hair-back", "twintails"), ["color", "motion", "elastic.color"]); let p = ["color", "pattern.drawing", "pattern.color", "pattern.repeat"]; assert_eq!(ids("pants", "skirt"), [&p[..], &["motion"]].concat()); assert_eq!(ids("pants", "pants"), p); assert_eq!(ids("shirt", "corset")[0], "color"); assert!(!ids("shirt", "corset").contains(&p[1].to_string()));
        assert_eq!(ids("hand", "default"), ["nail"]); assert_eq!(ids("hand", "hook"), ["paint"]); assert!(ids("eye", "smooth").is_empty() && ids("mouth", "smooth").is_empty()); assert_eq!(ids("glove", "none"), ["color"]);
    }
    #[test] fn follows_another_color() {
        let c = cat(); let mut u = c.factory(); let skin = [0.1, 0.2, 0.3]; let p = |u: &Uses, m: &str| c.paints(u, skin).get(m).cloned();
        u.get_mut("hair-base").unwrap().values.insert("color".into(), FieldValue::Color([1.0, 0.0, 0.0])); assert_eq!(p(&u, "fabric_hair-back"), Some(Paint::Color([1.0, 0.0, 0.0])));
        u.get_mut("hair-base").unwrap().piece = "none".into(); assert_eq!(p(&u, "fabric_hair-back"), Some(Paint::Color([1.0, 0.0, 0.0])));
        let s = u.get_mut("eyebrow_R").unwrap(); s.values.insert("color".into(), FieldValue::Nothing); assert_eq!(p(&u, "fabric_eyebrow_R"), Some(Paint::Color([1.0, 0.0, 0.0]))); assert_ne!(p(&u, "fabric_eyebrow_L"), p(&u, "fabric_eyebrow_R"));
        u.get_mut("hand_L").unwrap().piece = "hook".into(); assert_eq!(p(&u, "fabric_hand_L+piece"), Some(Paint::Color(skin)));
    }
    #[test] fn nail_without_color_hides() { let c = cat(); let mut u = c.factory(); assert!(c.off(&u).contains("fabric_hand_L+nail")); u.get_mut("hand_L").unwrap().values.insert("nail".into(), FieldValue::Color([1.0, 0.0, 0.0])); let f = c.off(&u); assert!(!f.contains("fabric_hand_L+nail") && f.contains("fabric_hand_R+nail")); }
    #[test] fn palette_paints_in_place() {
        let full = |color| Layer { shape: Shape::Full, color, glow: 0.0 };
        let (a, l) = palette(64, &[Cel { place: [0, 0, 32, 64], layers: vec![Layer { shape: Shape::Gradient([0.0; 3]), color: [1.0; 3], glow: 1.0 }] }, Cel { place: [32, 8, 8, 8], layers: vec![full([1.0, 0.0, 0.0])] }]);
        let (a, l) = (a.data.unwrap(), l.data.unwrap()); let px = |d: &[u8], x: usize, y: usize| { let o = ((63 - y) * 64 + x) * 4; [d[o], d[o + 1], d[o + 2], d[o + 3]] };
        assert_eq!(px(&a, 5, 63), [255, 255, 255, 255]); assert_eq!(px(&a, 5, 0), [0, 0, 0, 255]); assert_eq!(px(&a, 33, 9), [255, 0, 0, 0]); assert_eq!(px(&l, 33, 9), [0, 0, 0, 255]); assert_eq!(px(&l, 5, 63), [255; 4]); assert_eq!(px(&a, 33, 7), [255, 255, 255, 0]);
        assert_eq!(a.len(), (64 * 64 + 32 * 32) * 4); assert_eq!(palette(256, &[]).0.texture_descriptor.mip_level_count, 4);
    }
    #[test] fn layers_stack() {
        let k = |shape, color| Layer { shape, color, glow: 0.0 }; let (a, _) = palette(64, &[Cel { place: [0, 0, 64, 64], layers: vec![k(Shape::Full, [0.0, 0.0, 1.0]), k(Shape::Ellipse([0.0, 0.0, 0.5, 0.5], false), [1.0, 0.0, 0.0]), k(Shape::Ellipse([0.0, 0.0, 0.9, 0.9], true), [0.0, 1.0, 0.0]), k(Shape::Drawing("pupil/round".into(), [0.0, 0.0, 0.2, 0.2]), [1.0; 3])] }]);
        let a = a.data.unwrap(); let px = |x: usize, y: usize| { let o = ((63 - y) * 64 + x) * 4; [a[o], a[o + 1], a[o + 2]] };
        assert_eq!(px(32, 32), [255; 3]); assert_eq!(px(42, 32), [255, 0, 0]); assert_eq!(px(54, 32), [0, 0, 255]); assert_eq!(px(0, 0), [0, 255, 0]);
    }
    #[test] fn every_listed_drawing_exists() { for p in &cat().parts { for v in &p.variants { for d in v.fields.iter().filter(|d| d.kind == "drawing") { for o in d.options.iter().filter(|o| *o != "none") { assert!(DRAWINGS.contains_key(&format!("{}/{o}", d.folder)), "{o}") } } } } }
    #[test] fn pattern_goes_over_the_cloth() {
        let c = cat(); let (mut u, a) = loaded(json!({"shirt": {"piece": "tshirt", "color": "#FF0000", "pattern": {"drawing": "stripes", "color": "#0000FF", "repeat": 3}}})); assert!(a.is_empty(), "{a:?}");
        let p = c.paints(&u, [0.1; 3]); let Some(Paint::Fabric(l)) = p.get("fabric_shirt") else { panic!("{:?}", p.get("fabric_shirt")) }; assert_eq!((l.len(), &l[0].shape, &l[1].shape), (2, &Shape::Full, &Shape::Pattern("pattern/stripes".into(), 3)));
        let im = fabric(l).data.unwrap(); let px = |x: usize, y: usize| { let o = (y * CLOTH + x) * 4; [im[o], im[o + 1], im[o + 2], im[o + 3]] };
        let column: Vec<[u8; 4]> = (0..CLOTH).map(|y| px(7, y)).collect(); let turns = (0..CLOTH).filter(|y| (column[*y][0] > 127) != (column[(y + 1) % CLOTH][0] > 127)).count(); assert_eq!(turns, 12, "3 times 2 stripes, also at the seam"); assert!(column.iter().all(|x| x[3] == 255));
        for x in 1..CLOTH { assert_eq!(px(x, 100), px(0, 100)) }
        c.wear(&mut u, "shirt", "striped"); assert!(!c.paints(&u, [0.1; 3]).values().any(|p| matches!(p, Paint::Fabric(_))), "an imported piece has no pattern");
        let (u, _) = loaded(json!({"shirt": {"pattern": {"color": "#00FF00"}}})); assert!(matches!(c.paints(&u, [0.1; 3])["fabric_shirt"], Paint::Color(_)), "no drawing, plain cloth");
    }
    #[test] fn drawing_goes_in_the_sheet() { let (u, a) = loaded(json!({"eye": {"piece": "anime", "iris": {"drawing": "rays"}, "pupil": {"shape": "cat", "size": 1.3}}})); assert!(a.is_empty(), "{a:?}"); assert_eq!(write_out(&cat(), &u)["eye"], json!({"piece": "anime", "iris": {"drawing": "rays"}, "pupil": {"shape": "cat", "size": 1.3}})); assert_eq!(loaded(json!({"eye": {"pupil": {"shape": "dragon"}}})).1.len(), 2); }
}
