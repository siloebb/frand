//! Drawings (iris, pupil, fabric pattern...). The factory ones come in the body's .frand; each one that came later is a .frand of its own:
//!  assets/frand/drawings/<folder>/<code>.frand     drawing.json (folder, code, name, credit) and drawing.png (square)
//! Nothing here knows "iris": the folders are those that the fields of the parts ask for. The file may come from anyone: it is checked before being saved.
use crate::{frand, importer::code, package, parts::{Catalog, FieldValue, Uses}};
use bevy::{asset::RenderAssetUsages, image::{CompressedImageFormats, ImageType}, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};
use serde_json::{json, Value};
use std::{collections::BTreeMap, io::{Cursor, Read, Seek}, path::PathBuf, sync::{Arc, LazyLock, RwLock}};

pub const SHEET: &str = "drawing.json";
const IMAGE: &str = "drawing.png";
const SIDE: usize = 512;
/// Width, height and pixels.
pub type Pixels = (usize, usize, Vec<u8>);
struct One { folder: String, id: String, name: Option<String>, px: Arc<Pixels> } // name: only those that came later
static SHELF: LazyLock<RwLock<Vec<One>>> = LazyLock::new(|| {
    let mut r = vec![]; let mut add = |n: &str, name: Option<String>, d: &[u8]| match (n.split_once('/'), pixels(d)) { (Some((f, i)), Some(px)) => r.push(One { folder: f.into(), id: i.into(), name, px: Arc::new(px) }), _ => eprintln!("DRAWING with error: {n}") };
    let mut factory = frand::drawings(); factory.sort(); for (n, d) in factory { add(&n, None, &d) }
    for (folder, id, p) in frand::loose_drawings() { if let (Some(j), Some(d)) = (frand::read_json(&p, SHEET), frand::read(&p, IMAGE)) && package::photo_ok(&d) { add(&format!("{folder}/{id}"), Some(j["name"].as_str().unwrap_or(&id).to_string()), &d) } }
    RwLock::new(r)
});
fn find<T>(folder: &str, id: &str, f: impl Fn(&One) -> T) -> Option<T> { SHELF.read().ok()?.iter().find(|x| x.folder == folder && x.id == id).map(f) }
/// "iris/rays"
pub fn get(n: &str) -> Option<Arc<Pixels>> { let (f, i) = n.split_once('/')?; find(f, i, |x| x.px.clone()) }
/// The name someone typed. The factory ones have none: the code is the name.
pub fn title(folder: &str, id: &str) -> Option<String> { find(folder, id, |x| x.name.clone()).flatten() }
fn file(folder: &str, id: &str) -> PathBuf { frand::folder().join("drawings").join(folder).join(format!("{id}.{}", frand::EXT)) }
fn pixels(d: &[u8]) -> Option<Pixels> {
    let im = Image::from_buffer(d, ImageType::Extension("png"), CompressedImageFormats::NONE, true, default(), RenderAssetUsages::default()).ok()?.convert(TextureFormat::Rgba8UnormSrgb)?; let t = im.size();
    (im.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb).then_some((t.x as usize, t.y as usize, im.data?))
}
/// Every piece offers the same drawings, in the same order: a choice survives changing the piece.
pub fn complete(cat: &mut Catalog) {
    let Ok(all) = SHELF.read() else { return };
    for d in cat.parts.iter_mut().flat_map(|p| &mut p.variants).flat_map(|v| &mut v.fields).filter(|d| d.kind == "drawing") {
        let now: Vec<String> = std::iter::once("none".to_string()).chain(all.iter().filter(|x| x.folder == d.folder).map(|x| x.id.clone())).collect(); if now == d.options { continue }
        if let FieldValue::Choice(i) = d.default_val { d.default_val = FieldValue::Choice(now.iter().position(|o| *o == d.options[i]).unwrap_or(0)) } d.options = now;
    }
}
/// Where a drawing may go: (folder, the name of the fields that use it).
pub fn places(cat: &Catalog) -> Vec<(String, String, String)> {
    let mut r: Vec<(String, String, String)> = vec![];
    for d in cat.parts.iter().flat_map(|p| &p.variants).flat_map(|v| &v.fields).filter(|d| d.kind == "drawing") { if !r.iter().any(|x| x.0 == d.folder) { r.push((d.folder.clone(), d.group.last().cloned().unwrap_or_default(), d.name.clone())) } }
    r
}
/// Uses it on the first part that has a place for it.
pub fn wear(cat: &Catalog, u: &mut Uses, folder: &str, id: &str) {
    for p in &cat.parts { let mut did = false;
        for s in p.slots() { let Some(x) = u.get_mut(&s) else { continue }; if let Some(d) = p.fields(&x.piece).into_iter().find(|d| d.folder == folder && !folder.is_empty()) && let Some(i) = d.options.iter().position(|o| o == id) { x.by(d, FieldValue::Choice(i)); did = true } }
        if did { return }
    }
}
/// The drawings in use that did not come with the app.
pub fn used(cat: &Catalog, u: &Uses) -> Vec<(String, String)> {
    let mut r: Vec<(String, String)> = u.iter().flat_map(|(s, x)| cat.fields(u, s).into_iter().filter_map(move |d| match x.value(d) { FieldValue::Choice(i) => Some((d.folder.clone(), d.options.get(i)?.clone())), _ => None })).filter(|(f, i)| title(f, i).is_some()).collect();
    r.sort(); r.dedup(); r
}
pub fn bytes(folder: &str, id: &str) -> Result<Vec<u8>, String> { std::fs::read(file(folder, id)).map_err(|e| format!("{folder}/{id}: {e}")) }

/// A drawing that came from outside, already checked.
#[derive(Debug)] pub struct Drawing { pub folder: String, pub id: String, pub name: String, pub credit: String, pub png: Vec<u8> }
/// From an image. The notes are what is worth telling the person.
pub fn from_image(d: &[u8], folder: &str, name: &str, cat: &Catalog) -> Result<(Drawing, Vec<String>), String> {
    let size = |i: usize| d.get(i..i + 4).and_then(|b| b.try_into().ok()).map_or(0, u32::from_be_bytes); if !d.starts_with(b"\x89PNG\r\n\x1a\n") || ![size(16), size(20)].iter().all(|x| (1..=8192).contains(x)) { return Err("it is not a PNG the app can read".into()) }
    let (w, h, px) = pixels(d).ok_or("it is not a PNG the app can read")?; let mut notes = vec![]; let n = w.max(h).min(SIDE);
    if w.abs_diff(h) * 50 > w.max(h) { notes.push("the image is not square: it was stretched".to_string()) }
    if px.chunks_exact(4).all(|p| p[3] > 250) { notes.push("the image has nothing transparent: it covers everything under it".into()) }
    let mut px = if (w, h) == (n, n) { px } else { fit(&px, w, h, n) };
    for p in px.chunks_exact_mut(4) { if p[3] == 0 { p[..3].fill(255) } }
    let im = Image::new(Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 }, TextureDimension::D2, px, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default()); let mut png = Cursor::new(vec![]);
    im.try_into_dynamic().map_err(|e| e.to_string())?.write_to(&mut png, bevy::image::ImageFormat::Png.as_image_crate_format().ok_or("png")?).map_err(|e| e.to_string())?;
    let r = Drawing { folder: folder.into(), id: code(name), name: name.trim().into(), credit: String::new(), png: png.into_inner() }; r.check(cat)?; Ok((r, notes))
}
/// Each new pixel is the average of the ones under it (a transparent one has no say in the color).
fn fit(px: &[u8], w: usize, h: usize, n: usize) -> Vec<u8> {
    let span = |i: usize, t: usize| { let a = i * t / n; (a, ((i + 1) * t).div_ceil(n).clamp(a + 1, t)) }; let mut r = Vec::with_capacity(n * n * 4);
    for j in 0..n { for i in 0..n {
        let ((x0, x1), (y0, y1)) = (span(i, w), span(j, h)); let (mut c, mut a) = ([0u64; 3], 0u64);
        for y in y0..y1 { for x in x0..x1 { let p = &px[(y * w + x) * 4..][..4]; for q in 0..3 { c[q] += p[q] as u64 * p[3] as u64 } a += p[3] as u64 } }
        r.extend(c.map(|c| if a > 0 { (c / a) as u8 } else { 255 })); r.push((a / ((x1 - x0) * (y1 - y0)) as u64) as u8);
    } }
    r
}
/// Is this .frand a drawing?
pub fn is_one(p: &std::path::Path) -> bool { frand::entries(p).iter().any(|x| x.0 == SHEET) }
pub fn open(r: impl Read + Seek, cat: &Catalog, left: &mut u64) -> Result<Drawing, String> {
    let mut files = package::read_zip(r, false, left)?; let j: Value = files.get(SHEET).and_then(|d| serde_json::from_slice(d).ok()).ok_or("drawing.json is missing or has an error")?;
    match j["file_format"].as_u64() { Some(1) => {} Some(n) if n > 1 => return Err("it was made for a newer version of the app".into()), _ => return Err("the format number is missing".into()) }
    let t = |k: &str| j[k].as_str().unwrap_or("").trim().to_string(); let png = files.remove(IMAGE).filter(|d| package::photo_ok(d) && pixels(d).is_some()).ok_or("the image is missing or broken")?;
    let d = Drawing { folder: t("folder"), id: t("id"), name: t("name"), credit: t("credit"), png }; d.check(cat)?; Ok(d)
}
impl Drawing {
    fn check(&self, cat: &Catalog) -> Result<(), String> {
        if !places(cat).iter().any(|x| x.0 == self.folder) { return Err(format!("the app has no place for '{}'", self.folder)) }
        if self.id.is_empty() || self.id.len() > 30 || code(&self.id) != self.id || self.id == "none" { return Err("wrong code".into()) }
        if self.name.is_empty() || self.name.chars().count() > 40 { return Err("wrong name".into()) } if self.credit.chars().count() > 400 { return Err("'credit' has an error".into()) } Ok(())
    }
    pub fn exists(&self) -> bool { get(&format!("{}/{}", self.folder, self.id)).is_some() }
    /// Same code as one of the app, but another image?
    pub fn different(&self) -> bool { find(&self.folder, &self.id, |x| pixels(&self.png).is_none_or(|p| p != *x.px)).unwrap_or(true) }
    /// Saves it and puts it among the options.
    pub fn install(&self, cat: &mut Catalog) -> Result<(), String> {
        if self.exists() { return Err("there is already a drawing with that name".into()) } let px = pixels(&self.png).ok_or("the image is missing or broken")?;
        let j = json!({"file_format": 1, "folder": self.folder, "id": self.id, "name": self.name, "credit": self.credit}); let text = serde_json::to_string_pretty(&j).unwrap_or_default() + "\n";
        let files: BTreeMap<String, Vec<u8>> = [(SHEET.to_string(), text.into_bytes()), (IMAGE.to_string(), self.png.clone())].into(); frand::write(&file(&self.folder, &self.id), &files)?;
        if let Ok(mut s) = SHELF.write() { s.push(One { folder: self.folder.clone(), id: self.id.clone(), name: Some(self.name.clone()), px: Arc::new(px) }) } complete(cat); Ok(())
    }
    /// Takes it back (the rest of what came along failed).
    pub fn remove(&self, cat: &mut Catalog) { let _ = std::fs::remove_file(file(&self.folder, &self.id)); if let Ok(mut s) = SHELF.write() { s.retain(|x| x.folder != self.folder || x.id != self.id || x.name.is_none()) } complete(cat) }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    fn cat() -> Catalog { crate::Measures::load(&crate::BODIES).cat }
    pub fn png(w: usize, h: usize, f: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        let px = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| f(x, y)).collect(); let im = Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, px, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
        let mut d = Cursor::new(vec![]); im.try_into_dynamic().unwrap().write_to(&mut d, bevy::image::ImageFormat::Png.as_image_crate_format().unwrap()).unwrap(); d.into_inner()
    }
    pub fn zip(f: &[(&str, Vec<u8>)]) -> Cursor<Vec<u8>> { use std::io::Write; let mut z = zip::ZipWriter::new(Cursor::new(vec![])); for (n, d) in f { z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(d).unwrap(); } let mut c = z.finish().unwrap(); c.set_position(0); c }
    #[test] fn image_becomes_square() {
        let (d, notes) = from_image(&png(1200, 600, |x, _| if x < 600 { [255, 0, 0, 255] } else { [0, 0, 0, 0] }), "iris", "Meu olho", &cat()).unwrap(); let (w, h, px) = pixels(&d.png).unwrap(); assert_eq!((w, h, d.id.as_str(), d.name.as_str(), notes.len()), (512, 512, "meu_olho", "Meu olho", 1));
        assert_eq!(px[..4], [255, 0, 0, 255]); assert_eq!(px[511 * 4..512 * 4], [255, 255, 255, 0]); let (d, notes) = from_image(&png(64, 64, |_, _| [9, 9, 9, 255]), "pattern", "X", &cat()).unwrap(); assert_eq!((pixels(&d.png).unwrap().0, notes.len()), (64, 1));
        assert!(from_image(b"junk", "iris", "X", &cat()).is_err()); assert!(from_image(&png(8, 8, |_, _| [0; 4]), "nowhere", "X", &cat()).unwrap_err().contains("nowhere")); assert!(from_image(&png(8, 8, |_, _| [0; 4]), "iris", " ../ ", &cat()).is_err());
    }
    #[test] fn bad_files_do_not_open() {
        let good = json!({"file_format": 1, "folder": "iris", "id": "new_one", "name": "New", "credit": ""}); let im = png(16, 16, |_, _| [255; 4]); let o = |j: &Value, im: &[u8]| open(zip(&[(SHEET, j.to_string().into_bytes()), (IMAGE, im.to_vec())]), &cat(), &mut package::MAX_TOTAL.clone());
        assert_eq!(o(&good, &im).unwrap().id, "new_one"); assert!(o(&good, b"x").is_err()); assert!(o(&good, &png(1025, 8, |_, _| [0; 4])).is_err());
        for (k, v) in [("file_format", json!(9)), ("folder", json!("../x")), ("folder", json!("hat")), ("id", json!("../x")), ("id", json!("A")), ("id", json!("none")), ("name", json!("")), ("credit", json!("x".repeat(500)))] { let mut j = good.clone(); j[k] = v; assert!(o(&j, &im).is_err(), "{k}") }
        assert!(open(zip(&[("../drawing.json", vec![])]), &cat(), &mut package::MAX_TOTAL.clone()).is_err());
    }
    #[test] fn every_place_is_known() { let c = cat(); let p: Vec<String> = places(&c).into_iter().map(|x| x.0).collect(); assert_eq!(p, ["iris", "iris_ready", "pupil", "pattern"]); for d in c.parts.iter().flat_map(|p| &p.variants).flat_map(|v| &v.fields).filter(|d| d.kind == "drawing") { assert_eq!(d.options[0], "none"); assert!(d.options.len() > 1) } }
    #[test] fn wears_on_the_first_part() { let c = cat(); let mut u = c.factory(); wear(&c, &mut u, "pupil", "cat"); wear(&c, &mut u, "pattern", "dots"); let w = crate::parts::write_out(&c, &u); assert_eq!(w["eye"]["pupil"]["shape"], "cat"); assert_eq!(w["shirt"]["pattern"]["drawing"], "dots"); assert!(w["pants"].get("pattern").is_none()); assert!(used(&c, &u).is_empty(), "factory ones stay out"); }
}
