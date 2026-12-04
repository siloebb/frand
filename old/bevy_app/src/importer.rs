//! Import tab: brings in a 3D model and puts it on the puppet without closing the program. Blender does the work (blender/import.sh).
//! An image becomes a drawing without Blender (drawing.rs); a 3D model may be photographed and become one (blender/import_drawing.sh).
use crate::lang::tr;
use crate::{character::{self, Character}, drawing::{self, Drawing}, frand, standalone::Standalones, measures::Measures, package::{self, Package, Rules}, parts::Catalog, State};
use bevy::{ecs::system::NonSendMarker, prelude::*, tasks::{block_on, poll_once, IoTaskPool, Task}, window::FileDragAndDrop};
use bevy_egui::egui::{self, RichText};
use std::{io::{BufRead, BufReader}, path::{Path, PathBuf}, process::{Command, Stdio}, sync::{mpsc::{channel, Receiver}, Mutex}};

pub const KINDS: [&str; 5] = ["glb", "gltf", "fbx", "obj", "blend"];
pub const FRAND: &str = frand::EXT;
const IMAGE: &str = "png";
const SEWN: [&str; 4] = ["nose", "ear", "hand", "foot"];
const CLOTHES: &str = "Clothes"; // tab of the pieces that may be sleeveless
const STIFF: [&str; 3] = ["eyebrow", "eye", "mouth"];
#[derive(Clone, Copy, PartialEq, Debug)] enum Sway { Alone, Not, Bottom }
#[derive(Debug, PartialEq)] enum Warning { Step(String), Note(String), Error(String), Ready }
#[derive(Resource)]
pub struct Importer { pub file: String, pub part: String, pub title: String, size: f32, spin: [f32; 3], move_: [f32; 3], sway: Sway, bottom: f32, settle: bool, no_arms: bool, only_this: bool, /** Where the drawing goes; none = it is a piece. */ pub place: Option<String>, without: String, choose: bool, win: Option<Task<Option<PathBuf>>>, job: Option<Job>, pub message: String, notes: Vec<String>, failed: bool, pub package: Option<Package>, pub character: Option<Character>, pub drawing: Option<Drawing>, photo: Option<egui::TextureHandle>, open_up: bool }
struct Job { slot: String, name: String, /** The PNG Blender is making. */ out: Option<PathBuf>, step: String, listen: Mutex<Receiver<Warning>> }
impl Default for Importer { fn default() -> Self { Self { file: String::new(), part: "hat".into(), title: String::new(), size: 1.0, spin: [0.0; 3], move_: [0.0; 3], sway: Sway::Alone, bottom: 0.85, settle: false, no_arms: false, only_this: false, place: None, without: String::new(), choose: false, win: None, job: None, message: String::new(), notes: vec![], failed: false, package: None, character: None, drawing: None, photo: None, open_up: false } } }

/// Piece code, taken from the typed name: it becomes a folder name, so only plain letters, numbers and _.
pub fn code(t: &str) -> String {
    let mut r = String::new();
    for c in t.to_lowercase().chars() {
        let c = match c { 'á' | 'à' | 'â' | 'ã' | 'ä' => 'a', 'é' | 'ê' | 'è' => 'e', 'í' => 'i', 'ó' | 'ô' | 'õ' | 'ö' => 'o', 'ú' | 'ü' => 'u', 'ç' => 'c', c => c };
        if c.is_ascii_alphanumeric() { r.push(c) } else if !r.is_empty() && !r.ends_with('_') { r.push('_') }
    }
    r.truncate(30); r.trim_matches('_').to_string()
}
fn read_line(l: &str) -> Option<Warning> {
    let (a, b) = l.split_once(' ').unwrap_or((l, "")); let b = b.trim().to_string();
    match a { "STEP" => Some(Warning::Step(b.split_once(' ').map_or(b.clone(), |x| x.1.to_string()))), "WARNING" => Some(Warning::Note(b)), "ERROR" => Some(Warning::Error(b)), "DONE" => Some(Warning::Ready), _ => None }
}
impl Importer {
    fn options(&self, cat: &Catalog) -> Vec<String> {
        let n = |x: f32| format!("{x:.4}"); let mut r = vec!["--title".to_string(), self.title.trim().to_string()];
        if self.size != 1.0 { r.extend(["--scale".into(), n(self.size)]) }
        for (k, v) in [("--spin", self.spin), ("--move", self.move_)] { if v != [0.0; 3] { r.push(k.into()); r.extend(v.map(n)) } }
        if self.only_this { r.push("--only-this-body".into()) } if self.no_arms && cat.part(&self.part).is_some_and(|p| p.tab == CLOTHES) { r.push("--no-arms".into()) }
        if self.settle && SEWN.contains(&self.part.as_str()) { r.push("--settle".into()) }
        match self.sway { _ if STIFF.contains(&self.part.as_str()) => {} Sway::Alone => {} Sway::Not => r.extend(["--sways".into(), "no".into()]), Sway::Bottom => r.extend(["--sways".into(), format!("{:.2}", self.bottom)]) }
        r
    }
    fn photo_options(&self) -> Vec<String> {
        let mut r = vec![]; let w: Vec<&str> = self.without.split(',').map(str::trim).filter(|x| !x.is_empty()).collect(); if !w.is_empty() { r.extend(["--without".to_string(), w.join(",")]) }
        if self.spin != [0.0; 3] { r.push("--spin".into()); r.extend(self.spin.map(|x| format!("{x:.4}"))) } r
    }
    fn is_image(&self) -> bool { Path::new(self.file.trim()).extension().is_some_and(|x| x.eq_ignore_ascii_case(IMAGE)) }
    /// What is still missing before importing.
    fn missing(&self, cat: &Catalog) -> Option<String> {
        let p = Path::new(self.file.trim()); let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        if self.file.trim().is_empty() { return Some("Choose a file".into()) }
        if !KINDS.contains(&ext.as_str()) && ext != IMAGE { return Some(format!("Use a file of type {}", KINDS.iter().chain(&[IMAGE]).map(|x| format!(".{x}")).collect::<Vec<_>>().join(", "))) }
        if !p.is_file() { return Some("That file does not exist".into()) }
        let c = code(&self.title); if c.is_empty() { return Some("Type a name for the piece".into()) }
        if let Some(f) = &self.place { return drawing::get(&format!("{f}/{c}")).is_some().then(|| "There is already a drawing with that name".into()) }
        if ext == IMAGE { return Some("Choose where the drawing goes".into()) }
        if cat.part(&self.part).is_none_or(|p| p.has(&c)) { return Some("There is already a piece with that name".into()) }
        None
    }
    pub fn start(&mut self, body: &str, cat: &Catalog) {
        if self.job.is_some() { return }
        if self.package.is_some() || self.character.is_some() || self.drawing.is_some() { self.open_up = true; return }
        self.notes.clear(); self.failed = false; self.message.clear();
        if let Some(x) = self.missing(cat) { self.message = x; self.failed = true; return }
        if self.is_image() { // no Blender needed
            let f = self.place.clone().unwrap_or_default(); match std::fs::read(self.file.trim()).map_err(|e| e.to_string()).and_then(|d| drawing::from_image(&d, &f, &self.title, cat)) { Ok((d, n)) => { self.notes = n; self.drawing = Some(d); self.open_up = true } Err(e) => { self.message = e; self.failed = true } } return
        }
        let (dispatch, listen) = channel(); let name = code(&self.title); let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../blender/"); let out = self.place.as_ref().map(|_| std::env::temp_dir().join(format!("frand_drawing_{}.png", std::process::id())));
        let mut cmd = match &out {
            Some(o) => { let _ = std::fs::remove_file(o); let mut c = Command::new(format!("{root}import_drawing.sh")); c.arg(self.file.trim()).arg(o).args(self.photo_options()); c }
            None => { let mut c = Command::new(format!("{root}import.sh")); c.args([body, self.file.trim(), &self.part, &name]).args(self.options(cat)); c }
        };
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        self.job = Some(Job { slot: self.place.clone().unwrap_or(self.part.clone()), name, out, step: "opening Blender".into(), listen: Mutex::new(listen) });
        std::thread::spawn(move || {
            let mut child = match cmd.spawn() { Ok(f) => f, Err(e) => { let _ = dispatch.send(Warning::Error(format!("could not start Blender: {e}"))); return } };
            let mut end = false;
            for l in BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok) { if let Some(a) = read_line(&l) { end |= matches!(a, Warning::Error(_) | Warning::Ready); let _ = dispatch.send(a); } }
            let _ = child.wait(); if !end { let _ = dispatch.send(Warning::Error("Blender stopped halfway".into())); }
        });
    }
    /// A .frand already says everything: it is opened and checked right away. The other formats ask the person to fill things in.
    fn receive(&mut self, p: PathBuf, med: &Measures, loose_res: &Standalones) {
        let cat = &med.cat; self.message.clear(); self.notes.clear(); self.package = None; self.character = None; self.drawing = None; self.photo = None; self.failed = false;
        if p.extension().is_some_and(|x| x.eq_ignore_ascii_case(FRAND)) {
            self.file.clear(); self.title.clear();
            if character::is_one(&p) { match character::open_file(&p, med, loose_res) { Ok(x) => { self.notes = x.notes.clone(); self.character = Some(x); self.file = p.to_string_lossy().into() } Err(e) => { self.message = format!("Could not open: {e}"); self.failed = true } } return }
            if drawing::is_one(&p) { match std::fs::File::open(&p).map_err(|e| e.to_string()).and_then(|f| drawing::open(f, cat, &mut package::MAX_TOTAL.clone())) { Ok(x) => { self.drawing = Some(x); self.file = p.to_string_lossy().into() } Err(e) => { self.message = format!("Could not open: {e}"); self.failed = true } } return }
            match std::fs::File::open(&p).map_err(|e| e.to_string()).and_then(|f| package::opens(f, &Rules { cat, loose_res, bones: &package::bones_of }, &mut package::MAX_TOTAL.clone())) { Ok(x) => { self.package = Some(x); self.file = p.to_string_lossy().into() } Err(e) => { self.message = format!("Could not open: {e}"); self.failed = true } }
            return
        }
        if self.title.trim().is_empty() && let Some(n) = p.file_stem() { let mut n: Vec<char> = n.to_string_lossy().replace(['_', '-'], " ").chars().collect(); if let Some(c) = n.first_mut() { *c = c.to_ascii_uppercase() } self.title = n.into_iter().collect() }
        self.file = p.to_string_lossy().into();
        self.place = if self.is_image() { self.place.take().or_else(|| drawing::places(cat).first().map(|x| x.0.clone())) } else { None };
    }
    pub fn busy(&self) -> bool { self.job.is_some() }
}
/// Listens to Blender. When the piece is ready it joins the catalog and is worn right away.
pub fn follow(mut im: ResMut<Importer>, mut loose_res: ResMut<Standalones>, mut med: ResMut<Measures>, mut est: ResMut<State>, mut loose_one: MessageReader<FileDragAndDrop>) {
    for x in loose_one.read() { if let FileDragAndDrop::DroppedFile { path_buf, .. } = x && im.job.is_none() { im.receive(path_buf.clone(), &med, &loose_res) } }
    if im.win.is_none() && im.job.is_none() && !im.open_up { return }
    let im = &mut *im;
    if let Some(t) = &mut im.win && let Some(r) = block_on(poll_once(t)) { im.win = None; if let Some(p) = r { im.receive(p, &med, &loose_res) } }
    if im.open_up && let Some(p) = im.character.take() {
        im.photo = None; im.file.clear(); im.open_up = false; im.notes.clear();
        match p.wear(&mut loose_res, &mut med, &mut est) { Ok(t) => { im.message = t; im.failed = false } Err(e) => { im.message = e; im.failed = true } } est.message = im.message.clone();
    }
    if im.open_up && let Some(d) = im.drawing.take() { im.open_up = false; put(im, &mut med, &mut est, d) }
    if std::mem::take(&mut im.open_up) && let Some(p) = im.package.take() {
        im.photo = None; im.file.clear();
        match p.install(&frand::folder().join("pieces")) { Ok(()) => arrived(im, &mut loose_res, &mut med, &mut est, &p.slot, &p.id, &p.name), Err(e) => { im.message = e; im.failed = true } }
    }
    let Some(o) = &mut im.job else { return }; let new_list: Vec<Warning> = o.listen.lock().unwrap().try_iter().collect();
    for a in new_list { match a {
        Warning::Step(t) => if let Some(o) = &mut im.job { o.step = t },
        Warning::Note(t) => im.notes.push(t),
        Warning::Error(t) => { im.message = t; im.failed = true; im.job = None }
        Warning::Ready => { let Some(o) = im.job.take() else { continue };
            let t = im.title.trim().to_string();
            if let Some(p) = o.out { match std::fs::read(&p).map_err(|e| e.to_string()).and_then(|d| drawing::from_image(&d, &o.slot, &t, &med.cat)) { Ok((d, n)) => { im.notes.extend(n); put(im, &mut med, &mut est, d) } Err(e) => { im.message = e; im.failed = true } } let _ = std::fs::remove_file(p); continue }
            arrived(im, &mut loose_res, &mut med, &mut est, &o.slot, &o.name, &t);
        }
    } }
}
/// New drawing: joins the options and is used right away.
fn put(im: &mut Importer, med: &mut Measures, est: &mut State, d: Drawing) {
    match d.install(&mut med.cat) { Ok(()) => { drawing::wear(&med.cat, &mut est.parts, &d.folder, &d.id); im.message = format!("Done: {}", d.name); im.failed = false; im.file.clear(); im.title.clear(); im.photo = None } Err(e) => { im.message = e; im.failed = true } }
}
/// New piece in the folder: joins the catalog and is worn right away.
fn arrived(im: &mut Importer, loose_res: &mut Standalones, med: &mut Measures, est: &mut State, slot: &str, id: &str, title: &str) {
    *loose_res = Standalones::load(); loose_res.complete(&mut med.cat);
    if med.cat.part(slot).is_some_and(|p| p.has(id)) { med.cat.wear(&mut est.parts, slot, id); im.message = format!("Done: {title}"); im.failed = false; im.file.clear(); im.title.clear() }
    else { im.message = "the piece was made, but the program could not read it".into(); im.failed = true }
}
/// The file picker must be created on the program's main thread.
pub fn pick(_here: NonSendMarker, mut im: ResMut<Importer>) {
    if !im.choose { return } im.choose = false; if im.win.is_some() { return }
    let j = rfd::AsyncFileDialog::new().set_title(tr("3D model of the piece")).add_filter(tr("Piece or 3D model"), &[&[FRAND, IMAGE], &KINDS[..]].concat()).pick_file();
    im.win = Some(IoTaskPool::get().spawn(async move { j.await.map(|f| f.path().to_path_buf()) }));
}
/// What the fields call that drawing.
fn place_name(cat: &Catalog, f: &str) -> String { drawing::places(cat).into_iter().find(|x| x.0 == f).map(|x| if x.1.is_empty() { tr(&x.2) } else { format!("{}: {}", tr(&x.1), tr(&x.2).to_lowercase()) }).unwrap_or_default() }
/// A PNG, for the panel.
pub fn texture(ctx: &egui::Context, d: &[u8]) -> Option<egui::TextureHandle> {
    let i = Image::from_buffer(d, bevy::image::ImageType::Extension("png"), bevy::image::CompressedImageFormats::NONE, true, default(), bevy::asset::RenderAssetUsages::default()).ok()?.convert(bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb)?;
    let t = i.size(); Some(ctx.load_texture("frand_photo", egui::ColorImage::from_rgba_unmultiplied([t.x as usize, t.y as usize], i.data.as_ref()?), default()))
}
pub fn tab(ui: &mut egui::Ui, im: &mut Importer, est: &State, med: &Measures) {
    let gray = egui::Color32::from_gray(160); let title = |ui: &mut egui::Ui, t: &str| { ui.add_space(10.0); ui.label(RichText::new(tr(t)).strong().size(15.0)); ui.add_space(2.0); };
    crate::panel::card(ui, |ui| ui.add_enabled_ui(!im.busy(), |ui| {
        crate::panel::title(ui, "File");
        ui.horizontal(|ui| { if ui.add_sized([130.0, 28.0], egui::Button::new(tr("Choose file"))).clicked() { im.choose = true } ui.label(RichText::new(tr("or drag it to the window")).color(gray)); });
        if !im.file.is_empty() { let n = Path::new(&im.file).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(); ui.label(n).on_hover_text(&im.file); }
        // .frand: everything is already filled in
        let ready = if let Some(p) = &im.package { Some((&p.photo, p.name.clone(), med.cat.part(&p.slot).map(|x| tr(&x.name)).unwrap_or_default(), p.fields.join(", "), "Import")) }
            else if let Some(d) = im.drawing.as_ref().filter(|_| !im.is_image()) { if im.photo.is_none() { im.photo = texture(ui.ctx(), &d.png) } Some((&None, d.name.clone(), place_name(&med.cat, &d.folder), d.credit.clone(), "Import")) }
            else { im.character.as_ref().map(|c| (&c.photo, c.name.clone(), tr("Character"), if c.new.is_empty() { tr("no new pieces") } else { tr(format!("new pieces: {}", c.new.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", "))) }, "Open character")) };
        if let Some((data, name, what, more, button)) = ready {
            let photo = &mut im.photo; if photo.is_none() && let Some(d) = data { *photo = texture(ui.ctx(), d) }
            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| { ui.horizontal(|ui| {
                if let Some(t) = photo { ui.add(egui::Image::new(&*t).fit_to_exact_size(egui::vec2(96.0, 96.0))); }
                ui.vertical(|ui| { ui.label(RichText::new(name).strong().size(16.0)); ui.label(what); ui.label(RichText::new(more).color(gray)); });
            }); });
            ui.add_space(12.0);
            if ui.add_sized([ui.available_width(), 32.0], egui::Button::new(RichText::new(tr(button)).strong())).clicked() { im.open_up = true }
            return
        }
        ui.label(RichText::new(tr("A .frand or an image comes ready. The other formats need Blender installed.")).color(gray));
        if im.is_image() && im.photo.is_none() && let Ok(d) = std::fs::read(im.file.trim()) && package::photo_ok(&d) { im.photo = texture(ui.ctx(), &d) }
        if im.is_image() && let Some(t) = &im.photo { ui.add(egui::Image::new(t).fit_to_exact_size(egui::vec2(96.0, 96.0))); }
        title(ui, "Name");
        ui.add(egui::TextEdit::singleline(&mut im.title).desired_width(f32::INFINITY).char_limit(30).hint_text(tr("Party hat")));
        title(ui, "Where it goes");
        let name = |b: &str| med.cat.part(b).map(|p| if p.tab == "Hair" { tr(format!("Hair: {}", p.name.to_lowercase())) } else { tr(&p.name) }).unwrap_or_default();
        egui::ComboBox::from_id_salt("importer_part").width(ui.available_width()).selected_text(im.place.as_ref().map_or_else(|| name(&im.part), |f| place_name(&med.cat, f))).show_ui(ui, |ui| {
            if !im.is_image() { for p in &med.cat.parts { if ui.selectable_label(im.place.is_none() && im.part == p.base, name(&p.base)).clicked() { im.part = p.base.clone(); im.place = None } } }
            for (f, ..) in drawing::places(&med.cat) { if ui.selectable_label(im.place.as_ref() == Some(&f), place_name(&med.cat, &f)).clicked() { im.place = Some(f) } }
        });
        if im.place.is_some() {
            ui.label(RichText::new(tr("A white drawing takes the color you choose. A colored one keeps its colors when that color is white.")).color(gray));
            if !im.is_image() {
                ui.label(RichText::new(tr("The model is photographed from the front and becomes an image.")).color(gray)); title(ui, "Materials to leave out");
                ui.add(egui::TextEdit::singleline(&mut im.without).desired_width(f32::INFINITY).char_limit(200).hint_text("Material.002, Material.003"));
                ui.horizontal(|ui| { ui.label(tr("Rotate by")); for (x, n) in im.spin.iter_mut().zip(["x ", "y ", "z "]) { ui.add(egui::DragValue::new(x).speed(1.0).prefix(n).suffix("°")); } });
            }
            ui.add_space(12.0); if ui.add_sized([ui.available_width(), 32.0], egui::Button::new(RichText::new(tr("Import")).strong())).clicked() { im.start(&est.body, &med.cat) }
            return
        }
        if !["eye", "mouth"].contains(&im.part.as_str()) { ui.label(RichText::new(tr(if im.only_this { format!("The model must be in the right place on the {} body.", est.body) } else { format!("The model must be in the right place on the {} body. On the other body it fits itself.", est.body) })).color(gray)); }
        ui.checkbox(&mut im.only_this, tr("Only on this body"));
        if med.cat.part(&im.part).is_some_and(|p| p.tab == CLOTHES) { ui.checkbox(&mut im.no_arms, tr("Sleeveless")).on_hover_text(tr("The arm does not count when the piece is fitted.")); }
        if SEWN.contains(&im.part.as_str()) { ui.label(RichText::new(tr(if im.part == "nose" { "The mesh needs a hole facing the body." } else { "The mesh needs a hole facing the body. Make only its left side." })).color(gray)); ui.checkbox(&mut im.settle, tr("Settle the border on the skin")); ui.label(RichText::new(tr("Turn on if the model's border was made for another face or body.")).color(gray)); }
        if let Some(t) = match im.part.as_str() { "eye" => Some("Make only its left side. Name the materials: white, iris and pupil. The rest is eyelash. If it is out of place, it is put in place by itself."), "mouth" => Some("Name the material of the opening inside. The rest is lip. If it is out of place, it is put in place by itself."), _ => None } { ui.label(RichText::new(tr(t)).color(gray)); }
        else if im.part == "eyebrow" { ui.label(RichText::new(tr("Make only its left side, touching the forehead. Expressions missing from the model are made automatically.")).color(gray)); } else {
        title(ui, "Sway");
        let ways = [Sway::Alone, Sway::Not, Sway::Bottom]; if let Some(i) = crate::panel::segments(ui, ways.iter().position(|x| *x == im.sway).unwrap_or(0), &["Automatic", "No sway", "Lower part"]) { im.sway = ways[i] }
        ui.label(RichText::new(tr(match im.sway { Sway::Alone => "Hanging hair and skirts sway. The rest stays stiff.", Sway::Not => "The piece stays stiff.", Sway::Bottom => "Good for capes: the lower part hangs loose." })).color(gray));
        if im.sway == Sway::Bottom { ui.add(egui::Slider::new(&mut im.bottom, 0.05..=1.0).text(tr("how much of the height"))); }
        }
        ui.add_space(8.0);
        egui::CollapsingHeader::new(tr("Fix size and place")).show(ui, |ui| {
            ui.horizontal(|ui| { ui.label(tr("Size")); ui.add(egui::DragValue::new(&mut im.size).speed(0.01).range(0.0001..=1000.0)); });
            let line = |ui: &mut egui::Ui, t: &str, v: &mut [f32; 3], s: f32, f: &str| { ui.horizontal(|ui| { ui.label(tr(t)); for (x, n) in v.iter_mut().zip(["x ", "y ", "z "]) { ui.add(egui::DragValue::new(x).speed(s).prefix(n).suffix(f)); } }); };
            line(ui, "Rotate by", &mut im.spin, 1.0, "°"); line(ui, "Move by", &mut im.move_, 0.005, "");
            ui.label(RichText::new(tr("Blender axes: x = side, y = depth, z = height. The puppet is 1 tall.")).color(gray));
            if ui.button(tr("Back to normal")).clicked() { im.size = 1.0; im.spin = [0.0; 3]; im.move_ = [0.0; 3] }
        });
        ui.add_space(12.0);
        if ui.add_sized([ui.available_width(), 32.0], egui::Button::new(RichText::new(tr("Import")).strong())).clicked() { im.start(&est.body, &med.cat) }
    }));
    ui.add_space(6.0);
    if let Some(o) = &im.job { ui.horizontal(|ui| { ui.spinner(); ui.label(tr(format!("{}...", tr(&o.step)))); }); ui.ctx().request_repaint(); }
    if !im.message.is_empty() { ui.label(RichText::new(tr(&im.message)).color(if im.failed { egui::Color32::from_rgb(255, 130, 120) } else { egui::Color32::from_rgb(130, 220, 140) })); }
    for n in &im.notes { ui.label(RichText::new(tr(format!("Warning: {n}"))).color(egui::Color32::from_rgb(235, 200, 110))); }
}

/// PHOTO_IMPORT="folder|file|part|name[|how much sways]": does a real import through the window, takes a photo and closes. Only for checking.
pub fn rehearsal(mut n: Local<usize>, mut end: Local<usize>, mut im: ResMut<Importer>, mut screen: ResMut<crate::panel::Screen>, est: Res<State>, (med, loose_res): (Res<Measures>, Res<Standalones>), mut c: Commands, mut sair: MessageWriter<AppExit>) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let Ok(t) = std::env::var("PHOTO_IMPORT") else { return }; let t: Vec<&str> = t.split('|').collect(); *n += 1;
    let mut photo = |x: &str| { c.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{}/{x}.png", t[0]))); };
    if *n == 60 { screen.tab = "Import".into(); im.receive(PathBuf::from(t[1]), &med, &loose_res); if drawing::places(&med.cat).iter().any(|x| x.0 == t[2]) { im.place = Some(t[2].into()) } else { im.part = t[2].into(); im.place = None } if im.package.is_none() && im.character.is_none() { im.title = t[3].into() } if let Ok(x) = std::env::var("PHOTO_OPTIONS") { im.only_this = x.contains("only"); im.no_arms = x.contains("arms") } if im.package.is_none() && im.character.is_none() && im.drawing.is_none() && let Some(x) = t.get(4).and_then(|x| x.parse().ok()) { im.sway = Sway::Bottom; im.bottom = x } }
    if *n == 100 { photo("1_filled") }
    if *n == 130 { im.start(&est.body, &med.cat) }
    if *n == 200 { photo("2_importing") }
    if *n > 131 && im.job.is_none() && !im.open_up { *end += 1 }
    if *end == 90 { println!("IMPORT {} error={} notes={:?}", im.message, im.failed, im.notes); photo("3_ready") }
    if *end == 120 { screen.tab = med.cat.part(t[2]).map(|p| p.tab.clone()).unwrap_or_default() }
    if *end == 160 { photo("4_tab") }
    if *end == 200 { sair.write(AppExit::Success); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn name_becomes_code() { for (a, b) in [("Party Hat!", "party_hat"), ("../../x", "x"), ("  ", ""), ("Áction 2", "action_2"), ("__a__", "a")] { assert_eq!(code(a), b) } assert!(code(&"a b".repeat(40)).len() <= 30); }
    #[test] fn script_lines() { assert_eq!(read_line("STEP 2 fitting to both bodies"), Some(Warning::Step("fitting to both bodies".into()))); assert_eq!(read_line("ERROR a: b"), Some(Warning::Error("a: b".into()))); assert_eq!(read_line("WARNING x"), Some(Warning::Note("x".into()))); assert_eq!(read_line("DONE hat/x"), Some(Warning::Ready)); assert_eq!(read_line("Blender 5"), None); }
    #[test] fn check_first() {
        let cat = Measures::load(&crate::BODIES).cat; let mut i = Importer::default(); let f = |i: &Importer| i.missing(&cat).unwrap_or_default();
        assert_eq!(f(&i), "Choose a file"); i.file = "/x/a.txt".into(); assert!(f(&i).starts_with("Use")); i.file = "/x/a.glb".into(); assert!(f(&i).contains("does not exist"));
        i.file = concat!(env!("CARGO_MANIFEST_DIR"), "/../blender/pieces/hat/straw.blend").into(); assert!(f(&i).contains("name")); i.title = "Straw".into(); assert!(f(&i).contains("There is already")); i.title = "New".into(); assert_eq!(f(&i), "");
        assert_eq!(i.options(&cat), ["--title", "New"]); i.size = 0.5; i.move_ = [0.0, -0.1, 0.0]; i.sway = Sway::Not; i.no_arms = true; assert!(!i.options(&cat).contains(&"--no-arms".to_string()), "a hat has no sleeves");
        i.part = "shirt".into(); i.only_this = true; assert_eq!(i.options(&cat)[2..4], ["--scale", "0.5000"]); assert!(["--only-this-body", "--no-arms"].iter().all(|x| i.options(&cat).contains(&x.to_string()))); i.part = "hat".into(); i.only_this = false;
        i.place = Some("iris_ready".into()); i.title = "Anime blue".into(); assert!(f(&i).contains("drawing")); i.title = "Other".into(); assert_eq!(f(&i), ""); i.without = "A, B ,".into(); i.spin = [0.0, 0.0, 90.0]; assert_eq!(i.photo_options(), ["--without", "A,B", "--spin", "0.0000", "0.0000", "90.0000"]); i.spin = [0.0; 3]; i.place = None;
        assert_eq!(i.options(&cat), ["--title", "Other", "--scale", "0.5000", "--move", "0.0000", "-0.1000", "0.0000", "--sways", "no"]);
    }
}
