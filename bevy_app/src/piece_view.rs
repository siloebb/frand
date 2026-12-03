//! Piece tab: shows one piece alone, with its information and its attachment points painted.
//!  cargo run --offline -- --piece hand/default     opens on it (or --piece body)
//! Nothing on the puppet changes: when you leave the tab it goes back to how it was.
use crate::lang::tr;
use crate::{standalone::{Standalone, Standalones}, camera::{Gaze, CamView}, measures::Measures, panel::{self, Screen, GRAY}, parts::{self, Field, Catalog, Part, Uses, FieldValue}, trim, Puppet, State, Line, Piece, BODIES};
use bevy::{camera::visibility::RenderLayers, gltf::GltfMaterialName, mesh::{skinning::{SkinnedMesh, SkinnedMeshInverseBindposes}, VertexAttributeValues}, prelude::*};
use bevy_egui::egui::{self, RichText};
use std::{collections::{BTreeMap, BTreeSet, HashMap}, fs};

pub const TAB: &str = "Piece";
pub const BODY: &str = "body";
const ENTERS: [u8; 3] = [60, 230, 90]; const LEAVES: [u8; 3] = [255, 150, 30]; const LOOSE: [u8; 3] = [70, 170, 255]; const OPENED: [u8; 3] = [255, 235, 60]; const MESH: [u8; 3] = [40, 40, 48];
fn color(c: [u8; 3]) -> Color { Color::srgb_u8(c[0], c[1], c[2]) }
fn ink(c: [u8; 3]) -> egui::Color32 { egui::Color32::from_rgb(c[0], c[1], c[2]) }
/// One color for each bone.
fn bone_color(i: usize) -> Color { Color::hsl((i as f32 * 137.5) % 360.0, 0.85, 0.55) }
/// The mesh lines: hidden behind the piece. The marks always show.
#[derive(Default, Reflect, GizmoConfigGroup)] pub struct Threads;
#[derive(Default, Reflect, GizmoConfigGroup)] pub struct Marks;
pub fn prepare(mut g: ResMut<GizmoConfigStore>) {
    let (f, _) = g.config_mut::<Threads>(); f.line.width = 1.2; f.depth_bias = -0.0008;
    let (m, _) = g.config_mut::<Marks>(); m.line.width = 3.0; m.depth_bias = -1.0;
}
/// How the puppet was before the tab opened.
struct Stored { parts: Uses, view: CamView, face: crate::expression::Look, blink: bool, talk: bool, spin: bool }
#[derive(Resource)]
pub struct PieceView { pub part: String, pub piece: String, side: usize, mesh: bool, socket: bool, bones: bool, together: bool, stored: Option<Stored>, show: Option<(String, String, usize)>, fit_view: bool, data: Option<Data>, labels: Vec<(Vec2, String, [u8; 3])>, color: Option<[f32; 3]>, sockets: BTreeMap<String, BTreeMap<String, Vec<Vec3>>> }
impl Default for PieceView {
    fn default() -> Self {
        let sockets = BODIES.iter().map(|(c, _)| (c.to_string(), read_sockets(c))).collect();
        Self { part: String::new(), piece: String::new(), side: 0, mesh: true, socket: true, bones: false, together: false, stored: None, show: None, fit_view: false, data: None, labels: vec![], color: None, sockets }
    }
}
fn read_sockets(body: &str) -> BTreeMap<String, Vec<Vec3>> {
    let Some(j) = fs::read_to_string(crate::standalone::assets().join(format!("sockets/{body}.json"))).ok().and_then(|t| serde_json::from_str::<BTreeMap<String, Vec<[f32; 3]>>>(&t).map_err(|e| eprintln!("SOCKETS {body}: {e}")).ok()) else { return default() };
    j.into_iter().map(|(k, v)| (k, v.into_iter().map(Vec3::from).collect())).collect()
}

/// The piece's mesh, with the file's repeated points merged.
#[derive(Default)]
struct Data { key: Vec<(Entity, AssetId<Mesh>)>, points: Vec<Point>, threads: Vec<[u32; 2]>, opened: Vec<[u32; 2]>, triangles: usize, in_file: usize, materials: BTreeSet<String>, shapes: BTreeSet<String>, bones: Vec<(String, Entity, f32)>, joints: Vec<(Entity, Mat4)>, rings: Vec<Ring> }
#[derive(Clone, Default)] struct Point { place: Vec3, weights: Vec<(usize, f32)>, bone: usize, loose: bool } // weights: number in `joint_list`
/// A socket: the piece's points that match the body's, and how many should match.
struct Ring { name: String, points: Vec<u32>, threads: Vec<[u32; 2]>, wanted: usize }
/// Points in the same place become one.
fn joint(p: Vec3) -> [i32; 3] { (p * 100_000.0).round().as_ivec3().to_array() }
/// Mesh edges; the open ones have only one triangle.
fn mesh_edges(tri: &[[u32; 3]]) -> (Vec<[u32; 2]>, Vec<[u32; 2]>) {
    let mut n: BTreeMap<[u32; 2], u32> = default();
    for t in tri { if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] { continue } for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] { *n.entry([a.min(b), a.max(b)]).or_default() += 1 } }
    (n.keys().copied().collect(), n.iter().filter(|x| *x.1 == 1).map(|x| *x.0).collect())
}
fn ring(name: &str, wanted: &[Vec3], points: &[Point], opened: &[[u32; 2]]) -> Ring {
    let ids: BTreeSet<u32> = wanted.iter().filter_map(|q| points.iter().enumerate().map(|(i, p)| (p.place.distance_squared(*q), i as u32)).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| x.0 < 2e-5f32.powi(2)).map(|x| x.1)).collect();
    Ring { name: name.into(), threads: opened.iter().filter(|a| a.iter().all(|x| ids.contains(x))).copied().collect(), points: ids.into_iter().collect(), wanted: wanted.len() }
}
/// mixamorig:LeftArm_shape -> LeftArm
fn bone(n: &str) -> String { n.rsplit(':').next().unwrap().trim_end_matches("_shape").to_string() }
fn of_part<'a>(cat: &'a Catalog, v: &PieceView) -> Option<&'a Part> { cat.part(&v.part) }
/// The slots that show: of one hand, hand_L, hand_R or both.
fn slots(cat: &Catalog, v: &PieceView) -> Vec<String> { let mut s = of_part(cat, v).map(Part::slots).unwrap_or_default(); if s.len() > 1 && v.side < 2 { s = vec![s.swap_remove(v.side)] } s }
/// Wears only the piece, with the colors it has on the puppet.
fn alone_only(cat: &Catalog, v: &PieceView, before: &Uses) -> Uses {
    let mut u = before.clone();
    for p in &cat.parts { if p.clothing { cat.wear(&mut u, &p.base, "none") } }
    cat.wear(&mut u, &v.part, &v.piece); u
}
impl PieceView {
    /// Comes from the eye beside a piece.
    pub fn look(&mut self, (part, piece, side): panel::Look) { (self.part, self.piece, self.side) = (part, piece, side) }
    pub fn opens(&mut self, cat: &Catalog, who: &str) -> Result<(), String> {
        if who == BODY { self.part = BODY.into(); self.piece.clear(); return Ok(()) }
        let (b, v) = who.split_once('/').ok_or("use part/piece, like hand/default, or body")?; let p = cat.part(b).ok_or(format!("part '{b}' does not exist. The ones that exist: body, {}", cat.parts.iter().map(|p| p.base.as_str()).collect::<Vec<_>>().join(", ")))?;
        if v == "none" || !p.has(v) { return Err(format!("'{b}' does not have the piece '{v}'. The ones it has: {}", p.variants.iter().map(|v| v.id.as_str()).collect::<Vec<_>>().join(", "))) }
        self.part = b.into(); self.piece = v.into(); Ok(())
    }
}
/// Enters and leaves the single-piece view.
pub fn mode(mut v: ResMut<PieceView>, screen: Res<Screen>, mut est: ResMut<State>, med: Res<Measures>) {
    let v = &mut *v;
    if screen.tab != TAB {
        if let Some(g) = v.stored.take() { (est.parts, est.view, est.face, est.blink, est.talk, est.spin) = (g.parts, g.view, g.face, g.blink, g.talk, g.spin); v.show = None; v.data = None; v.labels.clear() }
        return
    }
    if v.part.is_empty() && let Some(p) = med.cat.parts.iter().find(|p| !p.clothing) { (v.part, v.piece) = (p.base.clone(), p.default_val.clone()) }
    if v.stored.is_none() { v.stored = Some(Stored { parts: est.parts.clone(), view: est.view, face: std::mem::take(&mut est.face), blink: est.blink, talk: est.talk, spin: est.spin }); (est.blink, est.talk, est.spin) = (false, false, false) }
    let wanted = (v.part.clone(), v.piece.clone(), v.side);
    if v.show.as_ref().is_some_and(|m| (&m.0, &m.1) == (&wanted.0, &wanted.1) && m.2 != wanted.2) { v.show = Some(wanted); v.fit_view = true; v.data = None } // only the side changed: the colors stay
    else if v.show.as_ref() != Some(&wanted) { est.parts = alone_only(&med.cat, v, &v.stored.as_ref().unwrap().parts); v.show = Some(wanted); v.fit_view = true; v.data = None }
}
type Meshes<'w, 's> = Query<'w, 's, (Entity, &'static Mesh3d, Option<&'static SkinnedMesh>, Has<trim::Part>, Has<Line>, Option<&'static GltfMaterialName>, Option<&'static RenderLayers>, Option<&'static Visibility>)>;
/// Finds the piece's meshes, hides the rest and stores the mesh for drawing.
pub fn separate(mut c: Commands, mut v: ResMut<PieceView>, est: Res<State>, med: Res<Measures>, loose_res: Res<Standalones>, q: Meshes, parents: Query<&ChildOf>, (puppets, pieces, loose_set, names): (Query<&Puppet>, Query<&Piece>, Query<&Standalone>, Query<&Name>), mesh_list: Res<Assets<Mesh>>, poses: Res<Assets<SkinnedMeshInverseBindposes>>) {
    let linked = v.stored.is_some(); let ss = slots(&med.cat, &v); let mut mine = vec![];
    for (e, m, skin, of_body, line, mat, layer, vis) in &q {
        let top: Vec<Entity> = std::iter::once(e).chain(parents.iter_ancestors(e)).collect();
        let Some(b) = top.iter().find_map(|x| puppets.get(*x).ok()) else { continue };
        let hers = if v.part == BODY { of_body } else if let Some(a) = top.iter().find_map(|x| loose_set.get(*x).ok()) { ss.contains(&a.slot) && a.piece == v.piece && a.step >= 3 } else { top.iter().find_map(|x| pieces.get(*x).ok()).is_some_and(|p| ss.contains(&p.slot) && p.variant == v.piece) };
        let show = !linked || v.together || hers;
        if show && layer.is_some() { c.entity(e).remove::<RenderLayers>(); }
        if !show && layer.is_none() { c.entity(e).insert(RenderLayers::none()); }
        let off = v.part != BODY && vis == Some(&Visibility::Hidden); // an uncolored nail, for example
        if linked && hers && !line && !off && b.0 == est.body { mine.push((e, m, skin, mat)) }
    }
    if !linked || loose_res.wait { return }
    mine.sort_by_key(|x| x.0); let key: Vec<_> = mine.iter().map(|x| (x.0, x.1.0.id())).collect();
    if key.is_empty() { v.data = None; return }
    if v.data.as_ref().is_some_and(|d| d.key == key) { return }
    let mut d = Data { key, ..default() }; let mut from: HashMap<[i32; 3], u32> = default(); let mut tri = vec![]; let mut by_name: BTreeMap<String, usize> = default();
    for (_, m, skin, mat) in mine {
        let Some(m) = mesh_list.get(&m.0) else { v.data = None; return }; let Some(VertexAttributeValues::Float32x3(ps)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { continue };
        if let Some(n) = mat { d.materials.insert(n.0.clone()); }
        if let Some(n) = m.morph_target_names() { d.shapes.extend(n.iter().cloned()) }
        let base = d.joints.len(); let mut name_of = vec![];
        if let Some(s) = skin { let Some(ib) = poses.get(&s.inverse_bindposes) else { v.data = None; return };
            for (j, b) in s.joints.iter().zip(ib.iter()) { d.joints.push((*j, *b)); let n = names.get(*j).map(|n| n.as_str()).unwrap_or("?"); let n = if n.starts_with("spring_") { n.to_string() } else { bone(n) }; let k = *by_name.entry(n.clone()).or_insert_with(|| { d.bones.push((n, *j, 0.0)); d.bones.len() - 1 }); name_of.push(k); } }
        let (js, ws) = (m.attribute(Mesh::ATTRIBUTE_JOINT_INDEX), m.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)); let mut new_one = vec![];
        for (i, p) in ps.iter().enumerate() {
            let p = Vec3::from(*p); d.in_file += 1;
            new_one.push(*from.entry(joint(p)).or_insert_with(|| {
                let mut x = Point { place: p, ..default() };
                if let (Some(VertexAttributeValues::Uint16x4(j)), Some(VertexAttributeValues::Float32x4(w))) = (js, ws) {
                    let mut looseness = 0.0; let mut larger = 0.0;
                    for k in 0..4 { let (o, w) = (j[i][k] as usize, w[i][k]); if w <= 0.0 || o >= name_of.len() { continue } x.weights.push((base + o, w)); let y = &mut d.bones[name_of[o]]; y.2 += w; if y.0.starts_with("spring_") { looseness += w } if w > larger { larger = w; x.bone = name_of[o] } }
                    x.loose = looseness > 0.5;
                }
                d.points.push(x); d.points.len() as u32 - 1
            }));
        }
        let ix: Vec<u32> = m.indices().map(|x| x.iter().map(|i| new_one[i]).collect()).unwrap_or_else(|| new_one.clone());
        tri.extend(ix.as_chunks::<3>().0);
    }
    d.triangles = tri.len(); (d.threads, d.opened) = mesh_edges(&tri);
    for (n, wanted) in v.sockets.get(&est.body).into_iter().flatten() { if v.part == BODY || ss.contains(n) { d.rings.push(ring(n, wanted, &d.points, &d.opened)) } }
    v.data = Some(d);
}
/// Draws the lines and marks over the piece, where it is right now.
pub fn draw(mut v: ResMut<PieceView>, mut est: ResMut<State>, place: Query<&GlobalTransform>, cams: Query<(&Camera, &GlobalTransform), With<Gaze>>, mut threads: Gizmos<Threads>, mut marks: Gizmos<Marks>) {
    let v = &mut *v; v.labels.clear();
    let Some(d) = v.data.as_ref().filter(|_| v.stored.is_some()) else { return };
    let js: Vec<Mat4> = d.joints.iter().map(|(e, b)| place.get(*e).map(|g| g.to_matrix() * *b).unwrap_or(Mat4::IDENTITY)).collect();
    let ps: Vec<Vec3> = d.points.iter().map(|p| { if p.weights.is_empty() { return p.place } let t: f32 = p.weights.iter().map(|x| x.1).sum(); p.weights.iter().map(|(j, w)| js[*j].transform_point3(p.place) * *w).sum::<Vec3>() / t }).collect();
    let (a, z) = ps.iter().fold((Vec3::MAX, Vec3::MIN), |(a, z), p| (a.min(*p), z.max(*p))); let radius = ((z - a).length() / 2.0).max(0.01);
    if v.fit_view { v.fit_view = false; est.view.target = (a + z) / 2.0; est.view.zoom = (radius * 3.0).clamp(0.12, 6.0); }
    // dark piece: light lines
    let dark = v.color.is_some_and(|c| c.iter().sum::<f32>() < 0.25); let stroke = if dark { [150, 150, 165] } else { MESH };
    if v.mesh || v.bones { for [i, j] in &d.threads { let (i, j) = (*i as usize, *j as usize); let f = |k: usize| if v.bones { bone_color(d.points[k].bone) } else { color(stroke) }; threads.linestrip_gradient([(ps[i], f(i)), (ps[j], f(j))]); } }
    if !v.socket { return }
    let is_body = v.part == BODY; let ball = (est.view.zoom * 0.0026).max(0.0003); let mut said: Vec<(Vec3, String, [u8; 3])> = vec![];
    let of_rings: BTreeSet<[u32; 2]> = d.rings.iter().flat_map(|a| a.threads.iter().copied()).collect();
    for [i, j] in d.opened.iter().filter(|x| !of_rings.contains(*x)) { marks.line(ps[*i as usize], ps[*j as usize], color(OPENED)) }
    if !v.bones { for [i, j] in &d.threads { if d.points[*i as usize].loose && d.points[*j as usize].loose { threads.line(ps[*i as usize], ps[*j as usize], color(LOOSE)) } } }
    for x in &d.rings {
        let c = if is_body { LEAVES } else { ENTERS };
        for [i, j] in &x.threads { marks.line(ps[*i as usize], ps[*j as usize], color(c)) }
        for i in &x.points { marks.sphere(Isometry3d::from_translation(ps[*i as usize]), ball, color(c)).resolution(8); }
        if !x.points.is_empty() { said.push((x.points.iter().map(|i| ps[*i as usize]).sum::<Vec3>() / x.points.len() as f32, if is_body { x.name.clone() } else { tr(format!("attaches to {}", x.name)) }, c)) }
    }
    // a piece that is not sewn comes in through the bones: shows the strongest ones
    if d.rings.is_empty() { for (n, e, w) in strongest_pull(d).into_iter().take(6) { if let Ok(g) = place.get(e) {
        let p = g.translation(); marks.sphere(Isometry3d::from_translation(p), ball * 4.0, color(ENTERS)).resolution(12); said.push((p, tr(format!("bone {n} ({:.0}%)", w * 100.0)), ENTERS));
    } } }
    if let Ok((cam, g)) = cams.single() { for (p, t, c) in said { if let Ok(x) = cam.world_to_viewport(g, p) { v.labels.push((x, t, c)) } } }
}
/// Body bones holding the piece, from the strongest pull to the weakest (0 to 1).
fn strongest_pull(d: &Data) -> Vec<(String, Entity, f32)> {
    let mut l: Vec<_> = d.bones.iter().filter(|x| x.2 > 0.0 && !x.0.starts_with("spring_")).cloned().collect(); let t: f32 = l.iter().map(|x| x.2).sum::<f32>().max(1e-6);
    for x in &mut l { x.2 /= t } l.sort_by(|a, b| b.2.total_cmp(&a.2)); l
}
/// Socket names over the drawing.
pub fn write_out(ctx: &egui::Context, stage: egui::Rect, v: &PieceView) {
    let p = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(stage); let mut used: Vec<egui::Rect> = vec![];
    let mut l: Vec<_> = v.labels.iter().collect(); l.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
    let zoom = ctx.zoom_factor();
    for (x, t, c) in l {
        let x = *x / zoom;
        let outside = !stage.contains(egui::pos2(x.x, x.y)); let from = stage.shrink2(egui::vec2(8.0, 14.0)).clamp(egui::pos2(x.x, x.y)); let t = &if outside { tr(format!("{t}, off screen")) } else { t.clone() }; let g = p.layout_no_wrap(t.clone(), egui::FontId::proportional(13.0), ink(*c)); let mut r = egui::Rect::from_min_size(from + egui::vec2(14.0, -9.0), g.size()).expand2(egui::vec2(5.0, 2.0));
        r = r.translate(egui::vec2((stage.max.x - 4.0 - r.max.x).min(0.0), (stage.max.y - 4.0 - r.max.y).min(0.0)));
        while let Some(u) = used.iter().find(|u| u.intersects(r)) { r = r.translate(egui::vec2(0.0, u.max.y - r.min.y + 2.0)) }
        p.line_segment([from, r.left_center()], egui::Stroke::new(1.0, ink(*c))); p.rect_filled(r, 4.0, egui::Color32::from_black_alpha(235)); p.galley(r.min + egui::vec2(5.0, 2.0), g, ink(*c)); used.push(r);
    }
}
fn size(n: u64) -> String { if n < 1024 { format!("{n} bytes") } else if n < 1 << 20 { format!("{:.0} KB", n as f64 / 1024.0) } else { format!("{:.1} MB", n as f64 / (1 << 20) as f64) } }
fn text(v: FieldValue, d: &Field) -> String { match v { FieldValue::Color(c) => parts::hexa(c), FieldValue::Number(n) => format!("{n:.2}"), FieldValue::Nothing => "off".into(), FieldValue::Choice(i) => d.options.get(i).cloned().unwrap_or_default() } }
/// Where the piece comes from: (origin, files and sizes).
fn origin(loose_res: &Standalones, part: &str, piece: &str, body: &str) -> (&'static str, Vec<(String, u64)>) {
    let made = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../blender/pieces")).join(part).join(format!("{piece}.json")).exists(); let j = loose_res.sheet(part, piece);
    let o = if j.is_some_and(|j| j["origin"] == "frand") { ".frand file" } else if made { "imported model" } else { "made in the project" };
    let folder = crate::standalone::assets().join("pieces").join(part).join(piece);
    let mut l: Vec<(String, u64)> = if j.is_some() { fs::read_dir(&folder).into_iter().flatten().flatten().filter_map(|f| Some((f.file_name().to_string_lossy().to_string(), f.metadata().ok()?.len()))).filter(|x| !x.0.starts_with('.')).collect() } else { vec![(format!("inside {body}.glb"), 0)] };
    l.sort(); (o, l)
}
fn line(ui: &mut egui::Ui, a: &str, b: impl Into<String>) { ui.horizontal_top(|ui| { ui.spacing_mut().interact_size.y = 18.0; let (r, _) = ui.allocate_exact_size(egui::vec2(96.0, 18.0), egui::Sense::hover()); ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, tr(a), egui::FontId::proportional(13.0), GRAY); ui.vertical(|ui| ui.label(tr(b.into()))); }); }
/// Stays on top, even when the list scrolls: go back, or wear the piece. Returns the tab to go to.
pub fn header(ui: &mut egui::Ui, v: &mut PieceView, est: &State, med: &Measures, back: &str) -> Option<String> {
    let mut r = None; let p = med.cat.part(&v.part);
    ui.horizontal(|ui| {
        let n = p.is_some() as usize + !back.is_empty() as usize; let w = ((ui.available_width() - 6.0 * n.saturating_sub(1) as f32) / n.max(1) as f32).floor();
        if !back.is_empty() && ui.add_sized([w, 28.0], egui::Button::new(tr(format!("Back to: {back}"))).truncate()).clicked() { r = Some(back.to_string()) }
        if let Some(p) = p && ui.add_sized([w, 28.0], egui::Button::new(RichText::new(tr("Wear on the puppet")).strong()).fill(egui::Color32::from_rgb(40, 110, 66)).truncate()).clicked() {
            if let Some(g) = &mut v.stored { for s in p.slots() { let u = est.parts[&s].clone(); g.parts.insert(s, u); } }
            r = Some(p.tab.clone());
        }
    });
    r
}
pub fn tab(ui: &mut egui::Ui, v: &mut PieceView, est: &mut State, med: &Measures, loose_res: &Standalones) {
    let cat = &med.cat; let name_for = |b: &str| if b == BODY { tr("Body") } else { cat.part(b).map(|p| if p.tab == "Hair" { tr(format!("Hair: {}", p.name.to_lowercase())) } else { tr(&p.name) }).unwrap_or_default() };
    panel::card(ui, |ui| { panel::title(ui, "Which piece"); let before = v.part.clone();
    egui::ComboBox::from_id_salt("view_part").width(ui.available_width()).height(420.0).selected_text(name_for(&v.part)).show_ui(ui, |ui| { ui.selectable_value(&mut v.part, BODY.into(), tr("Body")); for p in &cat.parts { if !p.variants.is_empty() { ui.selectable_value(&mut v.part, p.base.clone(), name_for(&p.base)); } } });
    if v.part != before { v.piece = match cat.part(&v.part) { Some(p) => v.stored.as_ref().and_then(|g| g.parts.get(&p.slots()[0])).map(|u| u.piece.clone()).filter(|x| x != "none" && p.has(x)).unwrap_or_else(|| p.variants[0].id.clone()), None => String::new() } }
    let p = cat.part(&v.part);
    if let Some(p) = p && !loose_res.fits(&est.body, &p.base, &v.piece) && let Some(x) = p.variants.iter().find(|x| loose_res.fits(&est.body, &p.base, &x.id)) { v.piece = x.id.clone() }      // switched to a body it does not fit
    if let Some(p) = p { let l: Vec<_> = p.variants.iter().filter(|x| loose_res.fits(&est.body, &p.base, &x.id)).map(|x| (x.id.clone(), tr(if x.name.is_empty() { panel::name(&x.id) } else { x.name.clone() }))).collect(); if let Some(x) = panel::options(ui, Some(&v.piece), &l) { v.piece = x }
        if p.sides { ui.add_space(2.0); if let Some(i) = panel::segments(ui, v.side, &["Left", "Right", "Both"]) { v.side = i } } } });
    let p = cat.part(&v.part);
    panel::card(ui, |ui| { panel::title(ui, "Show");
    let box_ = |ui: &mut egui::Ui, c: &mut bool, t: &str| { ui.checkbox(c, tr(t)); };
    box_(ui, &mut v.socket, "Input and output"); box_(ui, &mut v.mesh, "Mesh lines"); box_(ui, &mut v.bones, "One color for each bone"); box_(ui, &mut v.together, "Show the body too");
    if ui.button(tr("Center on the piece")).clicked() { v.fit_view = true } });
    v.color = p.and_then(|p| { let s = &p.slots()[0]; let u = est.parts.get(s)?; p.fields(&u.piece).into_iter().find(|c| c.id == "color").and_then(|c| match u.value(c) { FieldValue::Color(x) => Some(x), _ => None }) });
    let Some(d) = &v.data else { ui.add_space(8.0); ui.label(RichText::new(tr("Loading...")).color(GRAY)); return };
    let is_body = p.is_none(); let sewn = !d.rings.is_empty() && !is_body; let match_: usize = d.rings.iter().map(|a| a.points.len()).sum(); let wanted: usize = d.rings.iter().map(|a| a.wanted).sum();
    let pull = strongest_pull(d); let loose_list = d.points.iter().filter(|p| p.loose).count(); let without = d.opened.iter().filter(|x| !d.rings.iter().any(|a| a.threads.contains(x))).count();
    panel::card(ui, |ui| { panel::title(ui, "Mark colors");
    let key = |ui: &mut egui::Ui, c: [u8; 3], t: String| { ui.horizontal_wrapped(|ui| { let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover()); ui.painter().rect_filled(r, 3.0, ink(c)); ui.label(tr(t)); }); };
    if is_body { key(ui, LEAVES, format!("Output: {} sewn sockets", d.rings.len())) }
    else if sewn { key(ui, ENTERS, format!("Input: {match_} of {wanted} points match the body")); if match_ < wanted { ui.label(RichText::new(tr("The missing ones will leave a gap at the seam.")).color(egui::Color32::from_rgb(255, 130, 120))); } }
    else { key(ui, ENTERS, "Input: the bones holding the piece".into()) }
    if loose_list > 0 { key(ui, LOOSE, "Loose part, which sways".into()) }
    if without > 0 { key(ui, OPENED, "Open border of the mesh".into()) }
    ui.add_space(4.0);
    if !is_body { ui.label(RichText::new(tr("Output: none. For now only the body receives pieces.")).color(GRAY)); }
    else if let Some(c) = loose_res.body(&est.body) {
        ui.label(RichText::new(tr("Attached to bones, not sewn:")).color(GRAY));
        let mut g: BTreeMap<String, Vec<String>> = default(); for (n, s) in &c.slots { if !d.rings.iter().any(|a| parts::base(&a.name) == n) { g.entry(s.path.join(" / ")).or_default().push(name_for(n)) } }
        for (k, l) in g { line(ui, &k, l.join(", ")) }
    } });
    panel::card(ui, |ui| if let Some(p) = p {
        let ss = p.slots(); let use_ = est.parts[&ss[0]].clone(); let cs: Vec<(Field, FieldValue)> = p.fields(&use_.piece).into_iter().map(|c| (c.clone(), use_.value(c))).collect(); let mut change = vec![];
        panel::title(ui, &format!("Fields ({})", cs.len()));
        if cs.is_empty() { ui.label(RichText::new(tr("This piece has no fields.")).color(GRAY)); }
        panel::groups(ui, "view", 0, &cs, &mut change);
        for (c, x) in change { for s in &ss { est.parts.get_mut(s).unwrap().by(&c, x) } }
        if !cs.is_empty() { egui::CollapsingHeader::new(tr("How each field works inside")).show(ui, |ui| for (c, _) in &cs {
            ui.label(RichText::new(&c.id).strong()); line(ui, "kind", &c.kind); line(ui, "factory", text(c.default_val, c)); if c.limits.0 < c.limits.1 { line(ui, "limits", format!("{:.2} to {:.2}", c.limits.0, c.limits.1)) }
            if !c.options.is_empty() { line(ui, "options", c.options.join(", ")) } if !c.follows.is_empty() { line(ui, "follows", &c.follows) } if !c.targets.is_empty() { line(ui, "paint", c.targets.join(", ")) } ui.add_space(4.0);
        }); }
        ui.label(RichText::new(tr("Changes made here only stay if you wear the piece.")).size(12.5).color(GRAY));
    } else { panel::title(ui, "Fields (1)"); let mut c = est.skin; ui.horizontal(|ui| { ui.label(tr("Skin")); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if ui.color_edit_button_rgb(&mut c).changed() { est.skin = c }); }); });
    panel::card(ui, |ui| { panel::title(ui, "Information");
    if let Some(p) = p {
        let var = p.variants.iter().find(|x| x.id == v.piece); line(ui, "code", format!("{}/{}", v.part, v.piece)); line(ui, "place", if p.sides { format!("{} (both sides)", p.name) } else { p.name.clone() });
        if let Some(c) = loose_res.body(&est.body).and_then(|c| c.slots.get(&p.base)) { line(ui, "inside", c.path.join(" / ")) }
        line(ui, "how it attaches", if sewn { "sewn to the skin".into() } else { match pull.first() { Some(x) if x.2 > 0.99 => format!("attached to bone {}", x.0), Some(_) => format!("bends with {} bones", pull.len()), None => "to nothing".into() } });
        if let Some(l) = loose_res.sheet(&v.part, &v.piece).and_then(|j| j["fits"].as_array()) { line(ui, "fits", l.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")) }
        if let Some(x) = var.filter(|x| !x.covers.is_empty()) { line(ui, "hide", x.covers.iter().map(|b| name_for(b)).collect::<Vec<_>>().join(", ")) }
        let (o, l) = origin(loose_res, &v.part, &v.piece, &est.body); line(ui, "origin", o); for (n, t) in l { line(ui, "file", if t > 0 { format!("{n} ({})", size(t)) } else { n }) }
    }
    line(ui, "points", if d.in_file == d.points.len() { d.points.len().to_string() } else { format!("{} ({} in the file)", d.points.len(), d.in_file) }); line(ui, "triangles", d.triangles.to_string()); line(ui, "open borders", format!("{} edges", d.opened.len()));
    if loose_list > 0 { line(ui, "sways", format!("{:.0}% of the points, {} own bones", loose_list as f32 * 100.0 / d.points.len() as f32, d.bones.iter().filter(|x| x.0.starts_with("spring_")).count())) }
    line(ui, "expressions", if d.shapes.is_empty() { "none".into() } else { d.shapes.len().to_string() });
    if !d.shapes.is_empty() { egui::CollapsingHeader::new(tr("List of expressions")).show(ui, |ui| { ui.label(d.shapes.iter().cloned().collect::<Vec<_>>().join(", ")); }); }
    egui::CollapsingHeader::new(tr(format!("Materials ({})", d.materials.len()))).show(ui, |ui| for m in &d.materials { ui.label(m); });
    egui::CollapsingHeader::new(tr(format!("Bones holding it ({})", pull.len()))).show(ui, |ui| for (n, e, w) in &pull { ui.horizontal(|ui| { let i = d.bones.iter().position(|x| x.1 == *e).unwrap_or(0); let c = bone_color(i).to_srgba(); let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover()); ui.painter().rect_filled(r, 3.0, ink([c.red, c.green, c.blue].map(|x| (x * 255.0) as u8))); ui.label(tr(format!("{n}  {:.1}%", w * 100.0))); }); }); });
}
/// PHOTO_PIECE="folder|hand/default,body,...[|puppet's body]": photographs the tab with each piece and closes. Only for checking.
pub fn rehearsal(mut n: Local<usize>, mut v: ResMut<PieceView>, mut screen: ResMut<Screen>, mut est: ResMut<State>, med: Res<Measures>, mut c: Commands, mut sair: MessageWriter<AppExit>, mut win: Query<&mut Window, With<bevy::window::PrimaryWindow>>) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let Ok(t) = std::env::var("PHOTO_PIECE") else { return }; let t: Vec<&str> = t.split('|').collect(); let l: Vec<&str> = t[1].split(',').collect(); *n += 1;
    if *n == 1 && let Ok(mut j) = win.single_mut() { j.resolution.set(1280.0, 1350.0) }
    if *n < 30 { if let Some(b) = t.get(2) { est.body = b.to_string() } return }
    let (i, q) = ((*n - 30) / 70, (*n - 30) % 70);
    if i >= l.len() { if q == 0 { screen.tab = "Body".into(); v.together = false } if q == 40 { c.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{}/end.png", t[0]))); } if q == 60 { sair.write(AppExit::Success); } return }
    if q == 0 { let (x, mode) = l[i].split_once('+').unwrap_or((l[i], "")); screen.tab = TAB.into(); v.opens(&med.cat, x).unwrap(); v.side = if mode.contains("both") { 2 } else { 0 }; v.bones = mode.contains("bones"); v.together = mode.contains("together") }
    if q == 60 { if let Some(d) = &v.data { println!("VIEW {} points={} triangles={} open={} rings={:?}", l[i], d.points.len(), d.triangles, d.opened.len(), d.rings.iter().map(|a| (a.name.as_str(), a.points.len(), a.wanted, a.threads.len())).collect::<Vec<_>>()) } else { println!("VIEW {} NO DATA", l[i]) } c.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{}/{i}_{}.png", t[0], l[i].replace('/', "_")))); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn open_edge_has_one_triangle() {
        let (all_items, opened) = mesh_edges(&[[0, 1, 2], [2, 1, 3], [3, 3, 1]]); assert_eq!(all_items.len(), 5); assert_eq!(opened, [[0, 1], [0, 2], [1, 3], [2, 3]]);
    }
    #[test] fn ring_only_with_matches() {
        let p = |x: f32| Point { place: Vec3::new(x, 0.0, 0.0), ..default() }; let ps = [p(0.0), p(1.0), p(2.0)];
        let a = ring("hand_L", &[Vec3::ZERO, Vec3::new(1.00001, 0.0, 0.0), Vec3::new(1.5, 0.0, 0.0)], &ps, &[[0, 1], [1, 2]]); assert_eq!((a.points, a.threads, a.wanted), (vec![0, 1], vec![[0, 1]], 3));
    }
    #[test] fn bone_name() { for (a, b) in [("mixamorig:LeftArm_shape", "LeftArm"), ("mixamorig:Head", "Head"), ("x", "x")] { assert_eq!(bone(a), b) } }
    #[test] fn opens_only_what_exists() {
        let cat = Measures::load(&BODIES).cat; let mut v = PieceView::default();
        assert!(v.opens(&cat, "hand/default").is_ok()); assert_eq!((v.part.as_str(), v.piece.as_str()), ("hand", "default")); for x in ["hand", "hand/xyz", "wing/x", "hat/none", ""] { assert!(v.opens(&cat, x).is_err(), "{x}") } assert_eq!(v.part, "hand"); assert!(v.opens(&cat, BODY).is_ok());
    }
    /// Every sewn slot has a socket on both bodies, and vice versa.
    #[test] fn sockets_match_the_parts() {
        let cat = Measures::load(&BODIES).cat; let wanted: BTreeSet<String> = cat.parts.iter().filter(|p| !p.clothing).flat_map(Part::slots).collect();
        for (c, e) in PieceView::default().sockets { assert_eq!(e.keys().cloned().collect::<BTreeSet<_>>(), wanted, "{c}: run export_sockets.py"); assert!(e.values().all(|v| v.len() > 8)) }
    }
    #[test] fn only_the_piece_stays_worn() {
        let cat = Measures::load(&BODIES).cat; let mut v = PieceView::default(); v.opens(&cat, "hat/straw").unwrap(); let u = alone_only(&cat, &v, &cat.factory());
        assert!(cat.parts.iter().filter(|p| p.clothing).all(|p| p.slots().iter().all(|s| (u[s].piece == "none") != (p.base == "hat")))); assert_eq!(u["hat"].piece, "straw");
    }
}
