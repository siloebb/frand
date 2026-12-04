//! A whole character in one .frand: the sheet, a photo, and the pieces that did not come with the app.
//!  sheet.json                  body, skin, pieces, colors, measures and face (sheet.rs)
//!  photo.png                   taken by the app right after saving
//!  credits.txt                 who made the pieces that ask for credit
//!  pieces/<slot>/<piece>.frand the same files of the pieces folder, whole. Factory pieces stay out: every app has them
//!  drawings/<folder>/<code>.frand   the same, for drawings
//! The file may come from anyone: each piece inside goes through the same checks as a loose one (package.rs).
use crate::{camera::CamView, drawing::{self, Drawing}, frand, glb, lang::tr, measures::Measures, package::{self, Package, Rules}, sheet, standalone::Standalones, vrm, State};
use bevy::{camera::RenderTarget, core_pipeline::tonemapping::Tonemapping, ecs::system::NonSendMarker, prelude::*, render::{render_resource::{TextureFormat, TextureUsages}, view::screenshot::{Screenshot, ScreenshotCaptured}}, tasks::{block_on, poll_once, IoTaskPool, Task}};
use std::{collections::BTreeMap, fs, io::{Cursor, Read, Seek}, path::{Path, PathBuf}};

pub const SHEET: &str = "sheet.json";
pub type Files = BTreeMap<String, Vec<u8>>;
/// `notes`: what is worth telling the person. `new`: pieces the app does not have yet.
#[derive(Debug)] pub struct Character { pub name: String, pub photo: Option<Vec<u8>>, pub new: Vec<Package>, pub drawings: Vec<Drawing>, pub notes: Vec<String>, sheet: String }

/// Everything the .frand takes, except the photo.
pub fn pack(est: &State, med: &Measures, loose_res: &Standalones) -> Result<Files, String> {
    let mut r: Files = [(SHEET.to_string(), sheet::write_out(est, med).into_bytes())].into(); let mut credits = vec![];
    let used: std::collections::BTreeSet<(&str, &str)> = est.parts.iter().map(|(s, u)| (crate::parts::base(s), u.piece.as_str())).collect();
    for (slot, id) in used {
        let Some(j) = loose_res.sheet(slot, id) else { continue };
        if let Some(c) = j["credit"].as_str().filter(|c| !c.is_empty()) { credits.push(format!("{slot}/{id}: {c}\n")) }
        if j["origin"] == "factory" { continue }
        r.insert(format!("pieces/{slot}/{id}.{}", frand::EXT), fs::read(frand::piece_file(slot, id)).map_err(|e| format!("{slot}/{id}: {e}"))?);
    }
    for (f, i) in drawing::used(&med.cat, &est.parts) { let d = drawing::bytes(&f, &i)?; r.insert(format!("drawings/{f}/{i}.{}", frand::EXT), d); }
    if !credits.is_empty() { r.insert("credits.txt".into(), credits.concat().into_bytes()); }
    Ok(r)
}
/// Is this .frand a character? (It may also be a piece.)
pub fn is_one(p: &Path) -> bool { frand::entries(p).iter().any(|x| x.0 == SHEET) }
pub fn open(r: impl Read + Seek, name: &str, rules: &Rules) -> Result<Character, String> {
    let mut left = package::MAX_TOTAL; let mut files = package::read_zip(r, true, &mut left)?;
    let sheet = files.remove(SHEET).and_then(|d| String::from_utf8(d).ok()).ok_or("sheet.json is missing or has an error")?;
    let j: serde_json::Value = serde_json::from_str(&sheet).map_err(|_| "sheet.json is missing or has an error")?; sheet::check(&j)?;
    let mut c = Character { name: sheet::clean_name(name), photo: files.get("photo.png").filter(|d| package::photo_ok(d)).cloned(), new: vec![], drawings: vec![], notes: vec![], sheet };
    for (n, d) in &files {
        if let Some(place) = n.strip_prefix("drawings/").and_then(|x| x.strip_suffix(&format!(".{}", frand::EXT))) {
            let x = drawing::open(Cursor::new(d), rules.cat, &mut left).map_err(|e| format!("{place}: {e}"))?; if format!("{}/{}", x.folder, x.id) != place { return Err(format!("{n}: it says it is {}/{}", x.folder, x.id)) }
            if !x.exists() { c.drawings.push(x) } else if x.different() { c.notes.push(format!("there is already another drawing called {place}: the one from the app was used")) } continue
        }
        let Some((slot, id)) = n.strip_prefix("pieces/").and_then(|x| x.strip_suffix(&format!(".{}", frand::EXT))).and_then(|x| x.split_once('/')) else { continue };
        if rules.loose_res.has(slot, id) { if different(d, slot, id, &mut left) { c.notes.push(format!("there is already another piece called {slot}/{id}: the one from the app was used")) } continue }
        let p = package::opens(Cursor::new(d), rules, &mut left).map_err(|e| format!("{slot}/{id}: {e}"))?;
        if (p.slot.as_str(), p.id.as_str()) != (slot, id) { return Err(format!("{n}: it says it is {}/{}", p.slot, p.id)) }
        c.new.push(p);
    }
    Ok(c)
}
/// Same code as a piece of the app, but another model?
fn different(d: &[u8], slot: &str, id: &str, left: &mut u64) -> bool {
    let Ok(f) = package::read_zip(Cursor::new(d), false, left) else { return true };
    f.iter().filter(|x| x.0.ends_with("_body.glb")).any(|(n, d)| frand::read(&frand::piece_file(slot, id), n).as_deref() != Some(d))
}
impl Character {
    /// Saves the new pieces (all or none) and puts the character on the screen.
    pub fn wear(self, loose_res: &mut Standalones, med: &mut Measures, est: &mut State) -> Result<String, String> {
        let dir = frand::folder().join("pieces"); let mut saved: Vec<PathBuf> = vec![];
        for p in &self.new { match p.install(&dir) { Ok(()) => saved.push(frand::piece_file(&p.slot, &p.id)), Err(e) => { for x in saved { let _ = fs::remove_file(x); } return Err(e) } } }
        for (k, d) in self.drawings.iter().enumerate() { if let Err(e) = d.install(&mut med.cat) { for x in saved { let _ = fs::remove_file(x); } for x in &self.drawings[..k] { x.remove(&mut med.cat) } return Err(e) } }
        if !saved.is_empty() { *loose_res = Standalones::load(); loose_res.complete(&mut med.cat) }
        let mut notes = self.notes; notes.extend(sheet::read_in(&self.sheet, est, med)?); est.name = self.name.clone();
        Ok(if notes.is_empty() { format!("loaded: {}", self.name) } else { format!("loaded: {} ({})", self.name, notes.join("; ")) })
    }
}
/// From the characters folder, or any other place.
pub fn open_file(p: &Path, med: &Measures, loose_res: &Standalones) -> Result<Character, String> {
    let f = fs::File::open(p).map_err(|e| e.to_string())?; let n = p.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    open(f, &n, &Rules { cat: &med.cat, loose_res, bones: &package::bones_of })
}

// ---------- saving, exporting and the photo ----------
/// `ask`: opens the window that asks where to export, for this kind of file. `shot`: photo on its way to a file.
#[derive(Resource, Default)] pub struct Saver { pub ask: Option<&'static str>, win: Option<(&'static str, Task<Option<PathBuf>>)>, shot: Option<Shot> }
struct Shot { file: PathBuf, frames: u32, cam: Option<Entity>, target: Handle<Image> }
const SIDE: u32 = 256;
impl Saver {
    /// The file is complete right away; the photo joins it some frames later.
    pub fn save(&mut self, p: PathBuf, est: &State, med: &Measures, loose_res: &Standalones) -> Result<(), String> {
        let mut f = pack(est, med, loose_res)?; if let Some(d) = frand::read(&p, "photo.png").filter(|d| package::photo_ok(d)) { f.insert("photo.png".into(), d); } // the old one stays until the new one arrives
        frand::write(&p, &f)?; if self.shot.is_none() { self.shot = Some(Shot { file: p, frames: 0, cam: None, target: default() }) } Ok(())
    }
}
pub fn ask(_here: NonSendMarker, mut s: ResMut<Saver>, mut est: ResMut<State>, med: Res<Measures>, loose_res: Res<Standalones>) {
    if let Some(ext) = s.ask.take().filter(|_| s.win.is_none()) {
        let n = sheet::clean_name(&est.name); let d = rfd::AsyncFileDialog::new().set_title(tr("Export character")).add_filter(ext, &[ext]).set_file_name(format!("{}.{ext}", if n.is_empty() { "character" } else { &n })).save_file();
        s.win = Some((ext, IoTaskPool::get().spawn(async move { d.await.map(|f| f.path().to_path_buf()) })));
    }
    let Some((ext, t)) = &mut s.win else { return }; let ext = *ext; let Some(r) = block_on(poll_once(t)) else { return }; s.win = None;
    if let Some(p) = r { let p = p.with_extension(ext); let model = match ext { glb::EXT => Some(glb::build(&est, &med, &loose_res)), vrm::EXT => Some(vrm::build(&est, &med, &loose_res)), _ => None };
        let r = match model { Some(d) => d.and_then(|d| fs::write(&p, d).map_err(|e| e.to_string())), None => s.save(p.clone(), &est, &med, &loose_res) }; est.message = match r { Ok(()) => format!("exported: {}", p.display()), Err(e) => format!("not exported: {e}") } }
}
/// A second camera, which draws to an image: it works even with the window hidden.
pub fn shoot(mut c: Commands, mut s: ResMut<Saver>, loose_res: Res<Standalones>, med: Res<Measures>, mut imgs: ResMut<Assets<Image>>) {
    if s.shot.is_none() || loose_res.wait { return } let Some(x) = &mut s.shot else { return }; x.frames += 1;
    if x.frames == 1 {
        let mut im = Image::new_target_texture(SIDE, SIDE, TextureFormat::Rgba8UnormSrgb, None); im.texture_descriptor.usage |= TextureUsages::COPY_SRC; x.target = imgs.add(im);
        let h = med.value.get("height").copied().unwrap_or(1.0); let v = CamView { zoom: 1.75 * h, target: Vec3::new(0.0, 0.53 * h, 0.0), ..default() };
        x.cam = Some(c.spawn((Camera3d::default(), Camera { order: -1, ..default() }, RenderTarget::Image(x.target.clone().into()), Tonemapping::None, v.place())).id());
    }
    if x.frames == 8 { let file = x.file.clone(); c.spawn(Screenshot::image(x.target.clone())).observe(move |p: On<ScreenshotCaptured>| if let Err(e) = attach(&file, &p.image) { eprintln!("PHOTO {}: {e}", file.display()) }); }
    if x.frames >= 30 { if let Some(e) = x.cam { c.entity(e).despawn(); } s.shot = None }
}
fn attach(p: &Path, im: &Image) -> Result<(), String> {
    let f = bevy::image::ImageFormat::Png.as_image_crate_format().ok_or("png")?; let mut d = Cursor::new(vec![]);
    im.clone().try_into_dynamic().map_err(|e| e.to_string())?.to_rgb8().write_to(&mut d, f).map_err(|e| e.to_string())?;
    let mut files: Files = frand::entries(p).into_iter().filter_map(|(n, _)| { let d = frand::read(p, &n)?; Some((n, d)) }).collect(); if !files.contains_key(SHEET) { return Err("the file is gone".into()) }
    files.insert("photo.png".into(), d.into_inner()); frand::write(p, &files)
}
/// PHOTO_SAVE="folder|character[|piece/id,...]": opens a character, dresses the extra pieces, saves it in the folder as the Save button does, and closes. Only for checking.
pub fn rehearsal(mut n: Local<usize>, mut s: ResMut<Saver>, mut est: ResMut<State>, (mut med, mut loose_res): (ResMut<Measures>, ResMut<Standalones>), mut sair: MessageWriter<AppExit>) {
    let Ok(t) = std::env::var("PHOTO_SAVE") else { return }; let t: Vec<&str> = t.split('|').collect(); *n += 1;
    if *n == 60 && let Ok(c) = open_file(&sheet::file(t[1]), &med, &loose_res).map_err(|e| println!("SAVE {e}")) { println!("SAVE {:?}", c.wear(&mut loose_res, &mut med, &mut est)); for (b, v) in t.get(2).unwrap_or(&"").split(',').filter_map(|x| x.split_once('/')) { med.cat.wear(&mut est.parts, b, v) } }
    if *n == 120 { println!("SAVE {:?}", s.save(Path::new(t[0]).join(format!("{}.{}", t[1], frand::EXT)), &est, &med, &loose_res)) }
    if *n > 121 && s.shot.is_none() { sair.write(AppExit::Success); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn zip(f: &Files) -> Cursor<Vec<u8>> { let mut z = zip::ZipWriter::new(Cursor::new(vec![])); for (n, d) in f { z.start_file(n.as_str(), zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(d).unwrap(); } let mut c = z.finish().unwrap(); c.set_position(0); c }
    fn app() -> (State, Measures, Standalones) { let mut e = State::default(); let m = Measures::load(&crate::BODIES); e.parts = m.cat.factory(); (e, m, Standalones::load()) }
    fn opens(f: &Files, m: &Measures, s: &Standalones) -> Result<Character, String> { open(zip(f), " ../Zé", &Rules { cat: &m.cat, loose_res: s, bones: &package::bones_of }) }
    fn with_hat() -> Files { let (mut e, m, s) = app(); m.cat.wear(&mut e.parts, "hat", "cowboy"); pack(&e, &m, &s).unwrap() }
    /// An app that does not have some pieces.
    fn without(l: &[(&str, &str)]) -> (Measures, Standalones) { let (_, mut m, mut s) = app(); for (b, v) in l { s.remove(b, v); m.cat.parts.iter_mut().find(|p| p.base == *b).unwrap().variants.retain(|x| x.id != *v) } (m, s) }
    #[test] fn factory_pieces_stay_out() { let (e, m, s) = app(); assert_eq!(pack(&e, &m, &s).unwrap().keys().collect::<Vec<_>>(), [SHEET]); }
    #[test] fn pieces_and_credit_go_along() { let f = with_hat(); assert_eq!(f.keys().collect::<Vec<_>>(), ["credits.txt", "pieces/hat/cowboy.frand", SHEET]); assert!(String::from_utf8_lossy(&f["credits.txt"]).starts_with("hat/cowboy: ")); }
    #[test] fn same_app_installs_nothing() { let (_, m, s) = app(); let c = opens(&with_hat(), &m, &s).unwrap(); assert!(c.new.is_empty() && c.notes.is_empty()); assert_eq!(c.name, "Zé"); }
    /// Every piece that is not from the factory can travel inside a character.
    #[test] fn other_app_gets_the_pieces() {
        let (_, m, s) = app();
        for p in &m.cat.parts { for v in &p.variants { if s.sheet(&p.base, &v.id).unwrap()["origin"] == "factory" { continue }
            let (mut e, ..) = app(); m.cat.wear(&mut e.parts, &p.base, &v.id); let f = pack(&e, &m, &s).unwrap(); let (m2, s2) = without(&[(&p.base, &v.id)]);
            let c = opens(&f, &m2, &s2).unwrap_or_else(|e| panic!("{}/{}: {e}", p.base, v.id)); assert_eq!(c.new.iter().map(|x| (x.slot.as_str(), x.id.as_str())).collect::<Vec<_>>(), [(p.base.as_str(), v.id.as_str())]);
        } }
    }
    #[test] fn another_piece_with_the_same_code_warns() {
        let (_, m, s) = app(); let mut f = with_hat(); let straw = fs::read(frand::piece_file("hat", "straw")).unwrap(); f.insert("pieces/hat/cowboy.frand".into(), straw);
        let c = opens(&f, &m, &s).unwrap(); assert!(c.notes[0].contains("another piece"), "{:?}", c.notes);
        let (m2, s2) = without(&[("hat", "cowboy"), ("hat", "straw")]); let e = opens(&f, &m2, &s2).unwrap_err(); assert!(e.contains("it says it is hat/straw"), "{e}");
    }
    #[test] fn bad_files_do_not_open() {
        let (_, m, s) = app(); let e = |k: &str, d: &[u8]| { let mut f = with_hat(); f.insert(k.into(), d.to_vec()); opens(&f, &m, &s).unwrap_err() };
        assert!(e(SHEET, b"{").contains("sheet.json")); assert!(e(SHEET, br#"{"version": 9}"#).contains("version")); assert!(e(SHEET, br#"{"version": 2, "body": "dragon"}"#).contains("dragon"));
        for n in ["../x.json", "pieces/../x.frand", "pieces/hat/../../x.frand", "pieces/hat/a/b.frand", "pieces/x.frand", "/pieces/hat/x.frand", "other/hat/x.frand", "pieces/hat/x.exe"] { let x = e(n, b"x"); assert!(x.contains("unexpected"), "{n}: {x}") }
        assert!(e("pieces/hat/new.frand", b"junk").contains("hat/new")); let mut f = with_hat(); f.remove(SHEET); assert!(opens(&f, &m, &s).is_err());
    }
    #[test] fn drawing_comes_along() {
        use crate::drawing::tests::{png, zip as z}; let (_, m, s) = app(); let one = |id: &str, px: u8| z(&[("drawing.json", format!(r#"{{"file_format":1,"folder":"iris","id":"{id}","name":"New"}}"#).into_bytes()), ("drawing.png", png(16, 16, |_, _| [px; 4]))]).into_inner();
        let mut f = with_hat(); f.insert("drawings/iris/new_one.frand".into(), one("new_one", 200)); let c = opens(&f, &m, &s).unwrap(); assert_eq!((c.drawings.len(), c.notes.len()), (1, 0)); assert_eq!(c.drawings[0].id, "new_one");
        f.insert("drawings/iris/rays.frand".into(), one("rays", 200)); let c = opens(&f, &m, &s).unwrap(); assert_eq!(c.drawings.len(), 1); assert!(c.notes[0].contains("another drawing"), "the app's own stays");
        f.insert("drawings/iris/other.frand".into(), one("new_one", 200)); assert!(opens(&f, &m, &s).unwrap_err().contains("it says it is"));
        for n in ["drawings/../x.frand", "drawings/iris/a/b.frand", "drawings/x.frand"] { let mut f = with_hat(); f.insert(n.into(), b"x".to_vec()); assert!(opens(&f, &m, &s).unwrap_err().contains("unexpected"), "{n}") }
    }
    /// A small file that unpacks into something huge stops, even hidden one zip inside the other.
    #[test] fn bomb_inside_a_piece() {
        let (m2, s2) = without(&[("hat", "cowboy")]); let mut f = with_hat(); let big = vec![0u8; 23 << 20];
        for i in 0..4 { f.insert(format!("pieces/hat/b{i}.frand"), zip(&[("piece.json".to_string(), b"{}".to_vec()), ("original.glb".into(), big.clone())].into()).into_inner()); }
        let e = opens(&f, &m2, &s2).unwrap_err(); assert!(e.contains("big") || e.contains("format"), "{e}");
        let (_, m, s) = app(); let mut left = 10u64 << 20; let bomb = zip(&[("a.glb".to_string(), big)].into()); assert!(package::read_zip(bomb, false, &mut left).unwrap_err().contains("big")); let _ = (m, s);
    }
    #[test] fn saved_characters_open() { let (_, m, s) = app(); let l = sheet::listing(); assert!(l.len() >= 7); for n in l { let c = open_file(&sheet::file(&n), &m, &s).unwrap_or_else(|e| panic!("{n}: {e}")); assert!(c.photo.is_some(), "{n}: no photo") } }
}
