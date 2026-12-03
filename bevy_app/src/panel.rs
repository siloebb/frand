//! Window interface: tabbed panel on the left, motion bar at the bottom and the puppet in the remaining space.
use crate::lang::{self, tr};
use crate::{standalone::Standalones, camera::{self, Gaze, CamView}, sheet, backdrop, measures::Measures, parts::{Field, Catalog, Part, FieldValue}, State, BODIES};
use bevy::{camera::{CameraOutputMode, Viewport, visibility::RenderLayers}, core_pipeline::tonemapping::Tonemapping, prelude::*, render::render_resource::BlendState, window::PrimaryWindow};
use std::collections::BTreeMap;
use bevy_egui::{egui::{self, RichText}, EguiContexts, EguiGlobalSettings, PrimaryEguiContext};

#[derive(Clone, Copy, PartialEq, Default)] enum Side { #[default] Both, L, R }
#[derive(Resource, Default)]
pub struct Screen { pub tab: String, sides: bool, side: BTreeMap<String, Side>, pub livre: bool, pub height: f32, sheets: Vec<String>, backdrops: Vec<String>, ready: bool }
/// The fixed tabs and the ones the parts ask for.
pub fn tabs(cat: &Catalog) -> Vec<String> {
    let mut r: Vec<String> = ["Sheet", "Body", "Face"].map(String::from).into();
    for p in &cat.parts { if !r.contains(&p.tab) { r.push(p.tab.clone()) } }
    r.extend(["Visual", "Import", crate::piece_view::TAB].map(String::from)); r
}
pub const GRAY: egui::Color32 = egui::Color32::from_gray(160);
const GROUPS: [(&str, &[&str]); 4] = [("General", &["height", "head", "neck"]), ("Torso", &["shoulder", "torso", "belly", "hips"]), ("Arms", &["arm_length", "arm_thick", "hand"]), ("Legs", &["leg_length", "leg_thick", "foot"])];

/// Pretty name of a code. Codes just get a capital letter and spaces; the language file does the rest.
pub fn name(id: &str) -> String {
    let t = match id {
        "head" => "Head", "neck" => "Neck", "arm_length" | "leg_length" => "Length", "arm_thick" | "leg_thick" => "Thickness", "hand" => "Hand", "foot" => "Foot",
        "rings" => "Rings", "heart" => "Heart", "petals" => "Petals",
        "doubt" => "Doubt", "mouth_closed" => "Closed", "blink" => "Close", "eye_happy" => "Happy", "eye_angry" => "Angry", "eye_sad" => "Sad", "eye_sleepy" => "Sleepy", "eye_scared" => "Scared",
        "brow_raise" => "Raise", "brow_angry" => "Angry", "brow_sad" => "Sad", "mouth_smile" => "Smile", "mouth_laugh" => "Laugh", "mouth_sad" => "Sad", "mouth_angry" => "Angry", "mouth_scared" => "Scared", "mouth_straight" => "Straight", "gaze_left" => "Look left", "gaze_right" => "Look right", "gaze_up" => "Look up", "gaze_down" => "Look down",
        _ => { let mut c = id.replace('_', " ").chars().collect::<Vec<_>>(); if let Some(x) = c.first_mut() { *x = x.to_ascii_uppercase() } return c.into_iter().collect() }
    };
    t.into()
}
/// Interface-only camera, above the puppet's. That way the puppet's camera can use just the middle of the window.
pub fn opens(mut c: Commands, mut conf: ResMut<EguiGlobalSettings>) {
    conf.auto_create_primary_context = false;
    c.spawn((PrimaryEguiContext, Camera3d::default(), Tonemapping::None, Msaa::Off, RenderLayers::none(), Camera {
        order: 1, clear_color: ClearColorConfig::Custom(Color::NONE),
        output_mode: CameraOutputMode::Write { blend_state: Some(BlendState::ALPHA_BLENDING), clear_color: ClearColorConfig::None }, ..default()
    }));
}
pub fn title(ui: &mut egui::Ui, t: &str) { ui.add_space(10.0); ui.label(RichText::new(tr(t)).strong().size(15.0)); ui.add_space(2.0); }
fn title_color(ui: &mut egui::Ui, t: &str, color: &mut [f32; 3]) -> bool {
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr(t)).strong().size(15.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.color_edit_button_rgb(color).changed()).inner
    }).inner
}
/// Buttons of the same size, in 3 columns: (code, name). Returns the clicked one.
pub fn options(ui: &mut egui::Ui, current: Option<&str>, listing: &[(String, String)]) -> Option<String> {
    let (n, sp) = (3, ui.spacing().item_spacing.x); let w = ((ui.available_width() - sp * (n - 1) as f32) / n as f32).floor(); let mut r = None;
    for line in listing.chunks(n) {
        ui.horizontal(|ui| for (x, t) in line {
            if ui.add_sized([w, 28.0], egui::Button::new(t.as_str()).selected(current == Some(x.as_str())).truncate()).clicked() { r = Some(x.clone()) }
        });
    }
    r
}
fn with_name<'a>(l: impl IntoIterator<Item = &'a String>) -> Vec<(String, String)> { l.into_iter().map(|x| (x.clone(), tr(name(x)))).collect() }
/// "name | slider" rows, aligned.
fn sliders(ui: &mut egui::Ui, id: &str, lines: &mut [(String, f32, f32, f32, bool)]) -> Option<usize> {
    let mut changed = None; let width = ui.available_width();
    egui::Grid::new(id).num_columns(2).spacing([8.0, 6.0]).min_col_width(104.0).show(ui, |ui| {
        ui.spacing_mut().slider_width = (width - 104.0 - 8.0 - 62.0).max(60.0);
        for (i, (t, v, a, z, livre)) in lines.iter_mut().enumerate() {
            ui.label(tr(t.as_str()));
            if ui.add_enabled(*livre, egui::Slider::new(v, *a..=*z).fixed_decimals(2)).changed() { changed = Some(i) }
            ui.end_row();
        }
    });
    changed
}
fn tab_sheet(ui: &mut egui::Ui, est: &mut State, med: &mut Measures, sheets: &mut Vec<String>) {
    title(ui, "Save character");
    ui.horizontal(|ui| {
        let w = ui.available_width() - 120.0;
        ui.add_sized([w, 28.0], egui::TextEdit::singleline(&mut est.name).hint_text(tr("character name")).vertical_align(egui::Align::Center));
        let n = sheet::clean_name(&est.name); let already = sheets.contains(&n);
        if ui.add_enabled_ui(!n.is_empty(), |ui| ui.add_sized([112.0, 28.0], egui::Button::new(tr(if already { "Save over" } else { "Save" })))).inner.clicked() {
            est.message = match sheet::save(&n, est, med) { Ok(t) => t, Err(e) => format!("not saved: {e}") };
            *sheets = sheet::listing();
        }
    });
    if !est.message.is_empty() { ui.add_space(4.0); ui.label(RichText::new(tr(&est.message)).italics().color(GRAY)); }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Open")).strong().size(15.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if ui.small_button(tr("Refresh list")).clicked() { *sheets = sheet::listing() });
    });
    let current = est.name.clone();
    if let Some(n) = options(ui, Some(&current), &sheets.iter().map(|x| (x.clone(), x.clone())).collect::<Vec<_>>()) {
        est.message = match sheet::load(&n, est, med) { Ok(t) => t, Err(e) => format!("could not load {n}: {e}") };
        est.name = n;
    }
}
/// One field on one row. Returns the new value.
fn line(ui: &mut egui::Ui, id: &str, label: &str, d: &Field, v: FieldValue) -> Option<FieldValue> {
    if let FieldValue::Number(n) = v { let mut l = [(label.to_string(), n, d.limits.0, d.limits.1, true)]; return sliders(ui, id, &mut l).map(|_| FieldValue::Number(l[0].1)) }
    if let FieldValue::Choice(i) = v {
        ui.label(tr(label)); let l: Vec<(String, String)> = d.options.iter().map(|x| (x.clone(), tr(name(x)))).collect();
        return options(ui, Some(&d.options[i]), &l).and_then(|x| d.options.iter().position(|o| *o == x)).map(FieldValue::Choice)
    }
    ui.horizontal(|ui| {
        let mut on = v != FieldValue::Nothing; let mut c = if let FieldValue::Color(c) = v { c } else { d.on };
        let changed = if d.kind == "optional_color" { ui.checkbox(&mut on, tr(label)).changed() } else { ui.label(tr(label)); false };
        let picked = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| on && ui.color_edit_button_rgb(&mut c).changed()).inner;
        (changed || picked).then_some(if on { FieldValue::Color(c) } else { FieldValue::Nothing })
    }).inner
}
/// Fields in groups, one inside the other. A group with a single field becomes one row with the group's name.
pub fn groups(ui: &mut egui::Ui, id: &str, level: usize, ds: &[(Field, FieldValue)], change: &mut Vec<(Field, FieldValue)>) {
    let mut i = 0;
    while i < ds.len() {
        let Some(g) = ds[i].0.group.get(level).cloned() else { if let Some(v) = line(ui, &format!("{id}{}", ds[i].0.id), &ds[i].0.name, &ds[i].0, ds[i].1) { change.push((ds[i].0.clone(), v)) } i += 1; continue };
        let n = ds[i..].iter().take_while(|x| x.0.group.get(level) == Some(&g)).count(); let inside = &ds[i..i + n]; i += n;
        if n == 1 { if let Some(v) = line(ui, &format!("{id}{}", inside[0].0.id), &g, &inside[0].0, inside[0].1) { change.push((inside[0].0.clone(), v)) } }
        else { egui::CollapsingHeader::new(tr(g.as_str())).id_salt(format!("{id}{g}{level}")).default_open(true).show(ui, |ui| groups(ui, id, level + 1, inside, change)); }
    }
}
/// A whole part: name, side, pieces and the fields of the chosen piece. Knows no part by name.
fn part(ui: &mut egui::Ui, est: &mut State, loose_res: &Standalones, p: &Part, side: &mut BTreeMap<String, Side>) {
    let ss = p.slots(); let l = side.entry(p.base.clone()).or_default();
    let moves: Vec<&String> = match l { _ if !p.sides => ss.iter().collect(), Side::Both => ss.iter().collect(), Side::L => vec![&ss[0]], Side::R => vec![&ss[1]] };
    let use_ = est.parts[moves[0]].clone(); let fields: Vec<(Field, FieldValue)> = p.fields(&use_.piece).into_iter().map(|d| (d.clone(), use_.value(d))).collect(); let mut change = vec![];
    // the main color lives next to the name
    let principal = fields.iter().find(|(d, v)| d.id == "color" && d.name == "Color" && matches!(v, FieldValue::Color(_)));
    match principal { Some((d, FieldValue::Color(c))) => { let mut c = *c; if title_color(ui, &p.name, &mut c) { change.push((d.clone(), FieldValue::Color(c))) } } _ => title(ui, &p.name) }
    if p.sides {
        ui.horizontal(|ui| { let w = ((ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0).floor(); for (x, t) in [(Side::Both, "Both"), (Side::L, "Left"), (Side::R, "Right")] { if ui.add_sized([w, 24.0], egui::Button::new(RichText::new(tr(t)).size(13.0)).selected(*l == x)).clicked() { *l = x } } });
        if *l == Side::Both && est.parts[&ss[0]] != est.parts[&ss[1]] { ui.label(RichText::new(tr("The sides are different. Here, the change applies to both.")).size(12.5).color(GRAY)); }
        ui.add_space(2.0);
    }
    let mut listing: Vec<(String, String)> = if p.clothing { vec![("none".into(), tr("None"))] } else { vec![] };
    listing.extend(p.variants.iter().filter(|v| loose_res.fits(&est.body, &p.base, &v.id)).map(|v| (v.id.clone(), tr(if v.name.is_empty() { name(&v.id) } else { v.name.clone() }))));
    if let Some(v) = options(ui, Some(&use_.piece), &listing) { for s in &moves { est.parts.get_mut(*s).unwrap().piece = v.clone() } }
    if !loose_res.fits(&est.body, &p.base, &use_.piece) { ui.label(RichText::new(format!("The piece '{}' does not fit this body.", p.variants.iter().find(|v| v.id == use_.piece).map_or(use_.piece.as_str(), |v| &v.name))).size(12.5).color(GRAY)); return }
    let rest: Vec<(Field, FieldValue)> = fields.iter().filter(|x| principal.is_none_or(|y| y.0.id != x.0.id)).cloned().collect();
    if !rest.is_empty() && use_.piece != "none" {
        let mut back_to = false;
        let mut body = |ui: &mut egui::Ui| { groups(ui, &p.base, 0, &rest, &mut change); if fields.iter().any(|(d, v)| *v != d.default_val) { back_to = ui.button(tr("Back to normal")).clicked() } };
        if rest.len() > 3 { egui::CollapsingHeader::new(tr("Colors and details")).id_salt(format!("p_{}", p.base)).default_open(std::env::var("PHOTO_UI").is_ok()).show(ui, |ui| body(ui)); } else { body(ui) }
        if back_to { change = fields.iter().map(|(d, _)| (d.clone(), d.default_val)).collect() }
    }
    for (d, v) in change { for s in &moves { let u = est.parts.get_mut(*s).unwrap(); let mine = p.fields(&u.piece).into_iter().find(|x| x.id == d.id).cloned(); if let Some(x) = mine { u.by(&x, v) } } }
}
/// All the parts of a tab, in file order.
fn parts(ui: &mut egui::Ui, est: &mut State, loose_res: &Standalones, med: &Measures, tab: &str, side: &mut BTreeMap<String, Side>) {
    let ps: Vec<&Part> = med.cat.parts.iter().filter(|p| p.tab == tab).collect();
    if med.hairstyles.values().any(|x| x.keys().any(|b| ps.iter().any(|p| p.base == *b))) {
        title(ui, "Ready hairstyles");
        let at = med.hairstyles.iter().find(|(_, p)| p.iter().all(|(b, v)| est.parts.get(b).is_some_and(|x| &x.piece == v))).map(|x| x.0.clone());
        if let Some(n) = options(ui, at.as_deref(), &with_name(med.hairstyles.keys())) { for (b, v) in &med.hairstyles[&n] { med.cat.wear(&mut est.parts, b, v) } }
        ui.add_space(8.0); ui.separator();
    }
    for p in ps { part(ui, est, loose_res, p, side) }
}
fn tab_body(ui: &mut egui::Ui, est: &mut State, med: &mut Measures) {
    let mut p = est.skin; if title_color(ui, "Skin", &mut p) { est.skin = p }
    for (g, ks) in GROUPS {
        title(ui, g);
        let mut l: Vec<_> = ks.iter().filter_map(|k| med.limits.iter().find(|x| x.0 == *k)).map(|(k, a, z)| (name(k), med.value[k], *a, *z, true)).collect();
        if let Some(i) = sliders(ui, g, &mut l) { let k = ks[i].to_string(); med.value.insert(k, l[i].1); }
    }
    ui.add_space(8.0);
    if ui.add_sized([ui.available_width(), 28.0], egui::Button::new(tr("Reset measures"))).clicked() { med.set_measures(&[]) }
}
fn tab_face(ui: &mut egui::Ui, est: &mut State, med: &Measures, sides: &mut bool) {
    let ex = &med.expressions;
    title(ui, "Expression"); let now = ex.clean(&est.face);
    let at = ex.presets.iter().find(|x| *x.1 == now).map(|x| x.0.clone());
    if let Some(n) = options(ui, at.as_deref(), &with_name(ex.presets.keys())) { ex.express(&mut est.face, &ex.presets[&n]) }
    ui.add_space(6.0);
    egui::CollapsingHeader::new(tr("Fine tuning")).show(ui, |ui| {
        ui.checkbox(sides, tr("One side at a time"));
        for (g, p) in [("Gaze", "gaze_"), ("Eyebrows", "brow_"), ("Eyelids", "eye_"), ("Mouth", "mouth_"), ("Blink", "blink_")] {
            title(ui, g);
            // each row moves one control or, with both sides together, the pair
            let mut lines: Vec<(String, Vec<String>)> = vec![];
            for k in ex.controls.iter().filter(|k| k.starts_with(p) && !ex.speech.contains(k)) {
                let pair = k.strip_suffix("_L").or(k.strip_suffix("_R"));
                match pair {
                    Some(b) if !*sides => if k.ends_with("_L") { lines.push((name(b), vec![k.clone(), format!("{b}_R")])) },
                    Some(b) => lines.push((format!("{} {}", name(b), if k.ends_with("_L") { "esq." } else { "dir." }), vec![k.clone()])),
                    None => lines.push((name(k), vec![k.clone()])),
                }
            }
            let livre = p != "blink_" || !est.blink;
            let mut l: Vec<_> = lines.iter().map(|(t, ks)| (t.clone(), est.face.get(&ks[0]).copied().unwrap_or(0.0), 0.0, 1.0, livre)).collect();
            if let Some(i) = sliders(ui, p, &mut l) { for k in &lines[i].1 { est.face.insert(k.clone(), l[i].1); } }
            if !livre { ui.label(RichText::new(tr("To move these, turn off Blink (bottom bar).")).size(12.5).color(GRAY)); }
        }
    });
}
fn tab_backdrop(ui: &mut egui::Ui, est: &mut State, backdrops: &mut Vec<String>) {
    title(ui, "Backdrop");
    let mut f = est.backdrop.clone(); let preset_list = backdrop::preset_list();
    let at = preset_list.iter().find(|x| x.1 == f).map(|x| x.0.clone());
    if let Some(n) = options(ui, at.as_deref(), &preset_list.iter().map(|x| (x.0.clone(), tr(&x.0))).collect::<Vec<_>>()) { f = preset_list.into_iter().find(|x| x.0 == n).unwrap().1 }
    let mut two = f.top != f.bottom; let had = two;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let flip = ui.checkbox(&mut two, tr("Gradient")).changed();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // the picker rounds the color even when idle: it only counts when the person moves it
            let (mut a, mut b) = (f.top, f.bottom);
            if had { if ui.color_edit_button_rgb(&mut b).changed() { f.bottom = b } ui.label(tr("bottom")); }
            if ui.color_edit_button_rgb(&mut a).changed() { f.top = a; if !had { f.bottom = a } }
            ui.label(tr(if had { "top" } else { "Color" }));
        });
        if flip { f.bottom = if two { f.top.map(|x| if f.top.iter().sum::<f32>() > 0.6 { x * 0.45 } else { x * 0.5 + 0.15 }) } else { f.top } }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(tr("Image"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if ui.small_button(tr("Refresh list")).clicked() { *backdrops = backdrop::images() });
    });
    let mut l = vec![(String::new(), tr("None"))]; l.extend(backdrops.iter().map(|n| (n.clone(), name(n.rsplit_once('.').map_or(n.as_str(), |x| x.0)))));
    if let Some(n) = options(ui, Some(f.picture.as_deref().unwrap_or("")), &l) { f.picture = Some(n).filter(|n| !n.is_empty()) }
    ui.label(RichText::new(tr("Your images: bevy_app/assets/backdrops")).size(12.5).color(GRAY));
    if f != est.backdrop { est.backdrop = f }
}
fn tab_visual(ui: &mut egui::Ui, est: &mut State, backdrops: &mut Vec<String>) {
    title(ui, "Language");
    if let Some(l) = options(ui, Some(&lang::now()), &lang::all()) { lang::set(&l) }
    tab_backdrop(ui, est, backdrops);
    title(ui, "Drawing");
    let mut k = est.cel.clone();
    ui.checkbox(&mut k.on, tr("Cel shading (cartoon look)"));
    ui.add_enabled_ui(k.on, |ui| {
        ui.checkbox(&mut k.three, tr("3-tone shadow"));
        ui.add_space(4.0);
        let mut l = vec![("Outline".to_string(), k.outline, 0.0, 6.0, true), ("Shadow size".into(), k.cut, 0.2, 0.9, true), ("Shadow softness".into(), k.softness, 0.0, 0.25, true), ("Rim glow".into(), k.border, 0.0, 1.0, true)];
        for (n, v, z, livre) in [("Shadow strength", k.strength, 2.0, k.own), ("Light outline", k.line_light, 0.8, k.own_line)] { l.push((n.into(), v, 0.0, z, livre)) }
        sliders(ui, "cel", &mut l); (k.outline, k.cut, k.softness, k.border, k.strength, k.line_light) = (l[0].1, l[1].1, l[2].1, l[3].1, l[4].1, l[5].1);
        ui.add_space(4.0);
        ui.checkbox(&mut k.own, tr("Shadow in each piece's color"));
        ui.checkbox(&mut k.own_line, tr("Outline in each piece's color"));
        if !k.own_line { let mut c = k.line; if title_color(ui, "Outline color", &mut c) { k.line = c } }
        if !k.own { let mut c = k.shadow; if title_color(ui, "Shadow color", &mut c) { k.shadow = c } }
    });
    if k != est.cel { est.cel = k }
    title(ui, "Check");
    ui.checkbox(&mut est.by_part, tr("Paint each body part a color"));
    title(ui, "Moving the camera");
    for t in ["Rotate: two fingers, or drag", "Move: shift + two fingers", "Zoom: ctrl, cmd or pinch"] { ui.label(RichText::new(tr(t)).color(GRAY)); }
}

pub fn panel(mut ctx: EguiContexts, mut est: ResMut<State>, mut med: ResMut<Measures>, mut screen: ResMut<Screen>, (mut im, mut piece_view, loose_res): (ResMut<crate::importer::Importer>, ResMut<crate::piece_view::PieceView>, Res<crate::standalone::Standalones>), mut cams: Query<&mut Camera, With<Gaze>>, win: Query<&Window, With<PrimaryWindow>>) -> Result {
    let (ctx, est, med, screen) = (ctx.ctx_mut()?.clone(), &mut *est, &mut *med, &mut *screen);
    let tabs = tabs(&med.cat); if screen.tab.is_empty() { screen.tab = tabs[0].clone() }
    if !screen.ready {
        screen.ready = true; screen.sheets = sheet::listing(); screen.backdrops = backdrop::images(); if let Some(z) = std::env::var("PHOTO_ZOOM").ok().and_then(|z| z.parse().ok()) { ctx.set_zoom_factor(z) }
        ctx.all_styles_mut(|s| { s.spacing.item_spacing = egui::vec2(6.0, 6.0); s.spacing.button_padding = egui::vec2(8.0, 4.0); s.spacing.interact_size.y = 26.0; s.visuals.override_text_color = Some(egui::Color32::from_gray(222)); s.visuals.selection.bg_fill = egui::Color32::from_rgb(52, 108, 176); });
    }
    let mut root = egui::Ui::new(ctx.clone(), "window".into(), egui::UiBuilder::new().layer_id(egui::LayerId::background()).max_rect(ctx.viewport_rect()));
    egui::Panel::left("tabs").resizable(true).default_size(340.0).size_range(300.0..=460.0).show(&mut root, |ui| {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let w = (ui.available_width() - ui.spacing().item_spacing.x * (BODIES.len() - 1) as f32) / BODIES.len() as f32;
            for (n, _) in BODIES { if ui.add_sized([w.floor(), 30.0], egui::Button::new(tr(format!("{} body", name(n)))).selected(est.body == n)).clicked() { est.body = n.into() } }
        });
        ui.add_space(4.0); ui.separator();
        // up to 6 tabs fit on one line; beyond that, 4 or 3 per line
        let each = match tabs.len() { n @ 0..=6 => n, 7..=8 => 4, _ => 3 };
        for row in tabs.chunks(each) { ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0; ui.spacing_mut().button_padding.x = 2.0; let w = ((ui.available_width() - 3.0 * (each - 1) as f32) / each as f32).floor();
            for a in row { if ui.add_sized([w, 28.0], egui::Button::new(RichText::new(tr(a)).size(13.5)).selected(screen.tab == *a)).clicked() { screen.tab = a.clone() } }
        }); }
        ui.separator();
        egui::ScrollArea::vertical().id_salt(screen.tab.clone()).auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 2, right: 12, top: 0, bottom: 12 }).show(ui, |ui| {
                match screen.tab.as_str() { "Sheet" => tab_sheet(ui, est, med, &mut screen.sheets), "Body" => tab_body(ui, est, med), "Face" => tab_face(ui, est, med, &mut screen.sides), "Visual" => tab_visual(ui, est, &mut screen.backdrops), "Import" => crate::importer::tab(ui, &mut im, est, med), crate::piece_view::TAB => { let mut fits = None; crate::piece_view::tab(ui, &mut piece_view, est, med, &loose_res, &mut fits); if let Some(a) = fits { screen.tab = a } } _ => {} }
                parts(ui, est, &loose_res, med, &screen.tab, &mut screen.side);
            });
        });
    });
    egui::Panel::bottom("hem").resizable(false).show(&mut root, |ui| {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.set_row_height(26.0); ui.label(RichText::new(tr("Motion")).strong());
            for (v, t) in [(&mut est.walk, "Walk"), (&mut est.blink, "Blink"), (&mut est.talk, "Talk"), (&mut est.spin, "Turn"), (&mut est.spring, "Sway")] { if ui.add(egui::Button::new(tr(t)).selected(*v)).clicked() { *v = !*v } }
            ui.add_space(8.0); ui.separator(); ui.add_space(8.0);
            ui.label(RichText::new(tr("Camera")).strong());
            for (t, g, i) in [("Front", 0.0, 0.0), ("Side", 1.571, 0.0), ("Back", std::f32::consts::PI, 0.0), ("Top", 0.0, camera::BOUND)] { if ui.button(tr(t)).clicked() { est.view.yaw = g; est.view.tilt = i } }
            if ui.button(tr("Center")).clicked() { est.view = CamView::default() }
        });
        ui.add_space(4.0);
    });
    // the puppet takes what is left
    let stage = root.available_rect_before_wrap(); let Ok(j) = win.single() else { return Ok(()) };
    crate::piece_view::write_out(&ctx, stage, &piece_view);
    let mouse = ctx.input(|i| i.pointer.latest_pos());
    screen.livre = mouse.is_some_and(|p| stage.contains(p) && ctx.layer_id_at(p).is_none_or(|l| l.order == egui::Order::Background)) && !ctx.egui_is_using_pointer();
    screen.height = stage.height();
    let e = j.scale_factor(); let room = UVec2::new(j.physical_width(), j.physical_height());
    let pos = (Vec2::new(stage.min.x, stage.min.y) * e).as_uvec2().min(room.saturating_sub(UVec2::ONE)); let tam = (Vec2::new(stage.width(), stage.height()) * e).as_uvec2().min(room - pos.min(room)).max(UVec2::ONE);
    if room.x > 1 && room.y > 1 { for mut c in &mut cams { c.viewport = Some(Viewport { physical_position: pos, physical_size: tam, ..default() }) } }
    Ok(())
}

/// PHOTO_UI=folder: photographs the window itself on each tab and closes. Only to check the layout.
pub fn take_photos(mut n: Local<usize>, mut screen: ResMut<Screen>, mut c: Commands, mut sair: MessageWriter<AppExit>, med: Res<Measures>, mut est: ResMut<State>, mut win: Query<&mut Window, With<PrimaryWindow>>) {
    let Ok(dir) = std::env::var("PHOTO_UI") else { return };
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let (tab, q, tabs) = (*n / 60, *n % 60, tabs(&med.cat)); *n += 1;
    if *n == 1 && let Ok(l) = std::env::var("PHOTO_SIDES") { for b in l.split(',') { screen.side.insert(b.into(), Side::R); } }
    if *n == 1 && let Ok(l) = std::env::var("PHOTO_PIECES") { for (b, v) in l.split(',').filter_map(|x| x.split_once('/')) { med.cat.wear(&mut est.parts, b, v) } }
    if let Ok(p) = std::env::var("PHOTO_COMB") { for (b, v) in &med.hairstyles[&p] { med.cat.wear(&mut est.parts, b, v) } }
    if *n == 5 && let Ok(i) = std::env::var("PHOTO_BACKDROP") { est.backdrop = backdrop::preset_list().into_iter().find(|x| x.0 == i).map(|x| x.1).unwrap_or(backdrop::Backdrop { picture: Some(i), ..default() }) }
    if tab < tabs.len() {
        screen.tab = tabs[tab].clone();
        if q == 50 { c.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/tab_{tab}.png"))); }
    } else if tab == tabs.len() {      // small window and the other body
        if q == 0 && let Ok(mut j) = win.single_mut() { j.resolution.set(820.0, 560.0); est.body = "female".into() }
        if q == 50 { c.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/small.png"))); }
    } else if q == 40 { sair.write(AppExit::Success); }
}
#[cfg(test)]
mod tests {
    #[test] fn tabs_come_from_parts() { assert_eq!(super::tabs(&crate::Measures::load(&crate::BODIES).cat), ["Sheet", "Body", "Face", "Hair", "Clothes", "Accessories", "Visual", "Import", "Piece"]); }
    #[test] fn names() { assert_eq!(super::name("long_sleeve"), "Long sleeve"); assert_eq!(super::name("foot"), "Foot"); assert_eq!(super::name(""), ""); }
    #[test] fn every_measure_shows() { let m = crate::Measures::load(&crate::BODIES); for (k, _, _) in &m.limits { assert!(super::GROUPS.iter().any(|g| g.1.contains(&k.as_str())), "{k} has no place in the panel") } assert_eq!(super::GROUPS.iter().map(|g| g.1.len()).sum::<usize>(), m.limits.len()); }
}
