//! frand2 modular character test in Bevy. The body and the pieces come from .frand files (frand.rs).
//!  cargo run --offline                  window with panel
//!  cargo run --offline -- --piece X     opens showing a single piece (hand/default, hat/straw, body...). With |female at the end, on that body
//!  cargo run --offline -- --test DIR    no window: takes the check photos into DIR and exits
mod standalone; mod camera;
mod cel; mod body; mod character;
mod drawing; mod ruler; mod stats; mod expression; mod frand; mod glb; mod vrm;
mod sheet; mod backdrop; mod importer;
mod lang; mod package; mod visual;
mod measures; mod spring; mod panel; mod parts; mod trim; mod piece_view;
use bevy::{
    app::{AppExit, ScheduleRunnerPlugin}, camera::{visibility::NoFrustumCulling, RenderTarget}, core_pipeline::tonemapping::Tonemapping,
    gltf::GltfMaterialName, mesh::{morph::MeshMorphWeights, skinning::SkinnedMesh}, prelude::*,
    render::{render_resource::{TextureFormat, TextureUsages}, view::screenshot::{save_to_disk, Screenshot}},
    window::ExitCondition, winit::WinitPlugin, world_serialization::WorldInstanceReady,
};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use camera::{Gaze, CamView};
use cel::{Outline, Toon};
use measures::Measures;
use parts::{Paint, FieldValue};
use trim::Part;
use standalone::{Standalone, Standalones, Full, Bones};
use std::{collections::BTreeMap, path::PathBuf, sync::LazyLock, time::Duration};

/// Bodies that exist, read once from the .frand files: name and character.json (with what it inherits).
static BODIES: LazyLock<Vec<(&'static str, &'static str)>> = LazyLock::new(|| {
    let s = Standalones::load(); let keep = |t: String| -> &'static str { t.leak() };
    let r: Vec<_> = s.names().into_iter().map(|(n, _)| { let c = frand::character(&s.body(&n).unwrap().chain); (keep(n), keep(c.to_string())) }).collect();
    if r.is_empty() { eprintln!("no body in {}: run blender/update.sh", frand::folder().display()); std::process::exit(1) } r
});
const SKIN: [f32; 3] = [0.90, 0.50, 0.32];

#[derive(Clone, PartialEq)]
struct Cel { on: bool, outline: f32, cut: f32, softness: f32, three: bool, border: f32, own: bool, strength: f32, shadow: [f32; 3], own_line: bool, line_light: f32, line: [f32; 3] } // own: the shadow comes from each piece's color; shadow: the single color, when it does not
impl Default for Cel { fn default() -> Self { Self { on: true, outline: 2.5, cut: 0.52, softness: 0.01, three: false, border: 0.35, own: true, strength: 1.0, shadow: [0.72, 0.42, 0.45], own_line: true, line_light: 0.22, line: [0.020, 0.006, 0.008] } } }

#[derive(Resource)]
struct State {
    parts: parts::Uses, // what each slot uses: piece, colors and numbers
    walk: bool, blink: bool, talk: bool, by_part: bool,
    body: String, // which body is showing
    skin: [f32; 3],
    cel: Cel, backdrop: backdrop::Backdrop,
    face: expression::Look, // what the person chose; blinking and talking go on top (expression.rs)
    view: CamView,
    name: String, message: String, // character sheet
    author: String, // goes in the .vrm; kept with the Visual options
    fixed_time: Option<f32>, // test only: frozen moment of the animation
    step: Option<f32>, // test only: sways the clothes, one fixed step per frame
    cut_away: bool, // hides the skin under the clothes; only the test turns it off, to compare
    stats: bool, ruler: bool, // numbers and the ruler on the screen; kept with the Visual options
    spring: bool, spin: bool, // clothes sway; the puppet turns from side to side
}
impl Default for State {
    fn default() -> Self {
        Self {
            parts: default(),
            walk: false, blink: true, talk: false, by_part: false, body: BODIES[0].0.into(), skin: SKIN, cel: Cel::default(), backdrop: default(),
            face: default(),
            view: CamView::default(), name: String::new(), message: String::new(), author: String::new(), fixed_time: None, step: None, cut_away: true, stats: false, ruler: false, spring: true, spin: false,
        }
    }
}
#[derive(Component)] struct Puppet(&'static str);
/// A chunk that only shows when it has a color (a nail, for example).
#[derive(Component)] struct Optional(String);
#[derive(Component)] struct PostIdle(Transform);
#[derive(Component)] struct Play(AnimationNodeIndex);
#[derive(Resource, Default)] struct Colors(BTreeMap<String, Inks>, u32); // the number goes up with every loaded file
/// What paints a material of the file: normal, cel, outline, original color and own texture.
struct Inks { normal: Handle<StandardMaterial>, cel: Handle<Toon>, line: Handle<Outline>, color: Color, texture: Option<Handle<Image>> }
/// The two ways to paint the same chunk.
#[derive(Component)] struct Both(Handle<StandardMaterial>, Handle<Toon>);
#[derive(Component)] struct Line;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let teste = args.iter().position(|a| a == "--test").map(|i| PathBuf::from(args.get(i + 1).unwrap_or_else(|| { eprintln!("usage: --test <folder>"); std::process::exit(1) })));
    let mut app = App::new(); app.register_asset_source(frand::SOURCE, frand::source());
    let assets = AssetPlugin { file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(), ..default() };
    let swap = args.iter().any(|a| a == "--swaps");
    let gauge = args.iter().position(|a| a == "--bench").map(|i| args.get(i + 1).and_then(|x| x.parse().ok()).unwrap_or(40usize));
    if let Some(n) = gauge {
        app.add_plugins(DefaultPlugins.set(assets).set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() }).disable::<WinitPlugin>())
            .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
            .insert_resource(Gauge { n, frames: 0, times: vec![], before: std::time::Instant::now() })
            .add_systems(Startup, open_bench).add_systems(Update, run_bench);
        if swap { panic!("use --bench or --swaps") }
    } else if swap {
        app.add_plugins(DefaultPlugins.set(assets).set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() }).disable::<WinitPlugin>())
            .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_millis(4)))
            .add_systems(Startup, open_headless).add_systems(Update, run_swaps);
    } else if let Some(dir) = teste {
        app.add_plugins(DefaultPlugins.set(assets).set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() }).disable::<WinitPlugin>())
            .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_millis(8)))
            .insert_resource(Script::new_one(dir))
            .add_systems(Startup, open_test).add_systems(Update, run_test.before(apply_pieces).before(show_body).before(animate_body).before(turn_puppet));
    } else {
        app.add_plugins(DefaultPlugins.set(assets).set(WindowPlugin { primary_window: Some(Window { title: "frand2: Bevy test".into(), resolution: (1280, 800).into(), ..default() }), ..default() }))
            .add_plugins(EguiPlugin::default()).init_resource::<panel::Screen>().init_resource::<importer::Importer>().init_resource::<character::Saver>().init_resource::<piece_view::PieceView>().init_resource::<stats::Stats>().init_gizmo_group::<piece_view::Threads>().init_gizmo_group::<piece_view::Marks>()
            .add_systems(Startup, (open_window, panel::opens, visual::opens, piece_view::prepare)).add_systems(Last, visual::store).add_systems(EguiPrimaryContextPass, panel::panel).add_systems(Update, (camera::moves.before(camera), panel::take_photos, importer::follow, importer::pick, importer::rehearsal, (character::ask, character::shoot, character::rehearsal), piece_view::rehearsal.before(piece_view::mode), piece_view::mode.before(standalone::wear).before(camera::moves), piece_view::separate.after(standalone::wear).after(trim::apply_trim), stats::count))
            .add_systems(PostUpdate, piece_view::draw.after(TransformSystems::Propagate));
    }
    app.add_plugins((MaterialPlugin::<Toon>::default(), MaterialPlugin::<Outline>::default(), MaterialPlugin::<backdrop::Painting>::default()));
    let (loose_res, med) = (Standalones::load(), Measures::load(&BODIES));
    if let Some(i) = args.iter().position(|a| a == "--piece") {
        let leaves = |e: String| -> ! { eprintln!("--piece: {e}"); std::process::exit(1) }; let who = args.get(i + 1).map_or("", |x| x); let (who, asked) = who.split_once('|').map_or((who, None), |(a, b)| (a, Some(b)));
        let mut v = piece_view::PieceView::default(); if let Err(e) = v.opens(&med.cat, who) { leaves(e) }
        // body not given: the first one it fits
        let fits = |c: &str| v.part == piece_view::BODY || loose_res.fits(c, &v.part, &v.piece); let names: Vec<&str> = BODIES.iter().map(|c| c.0).filter(|c| fits(c)).collect();
        let Some(body) = (match asked { Some(p) => names.iter().find(|c| **c == p), None => names.first() }) else { leaves(format!("'{who}' does not fit the '{}' body. It fits: {}", asked.unwrap_or(""), names.join(", "))) };
        app.insert_resource(State { body: body.to_string(), ..default() });
        let mut t = panel::Screen::default(); t.tab = piece_view::TAB.into(); app.insert_resource(v).insert_resource(t);
    }
    app.insert_resource(loose_res).insert_resource(med);
    app.insert_resource(ClearColor(Color::srgb(0.82, 0.84, 0.88)))
        .insert_resource(GlobalAmbientLight { brightness: 180.0, ..default() })
        .init_resource::<State>().init_resource::<Colors>().init_resource::<trim::Dups>()
        .add_systems(Startup, (light, wear_default, backdrop::opens))
        .add_systems(Update, (standalone::wear, trim::apply_trim.after(standalone::wear).before(apply_pieces).before(enable_cel), apply_pieces.after(standalone::wear), swap_body, show_body.after(swap_body), (animate_body, measures::apply).chain(), expression::face, colors, enable_cel, wake_keys, camera, turn_puppet, parts::halo, backdrop::paint))
        .init_resource::<ruler::Size>().init_gizmo_group::<ruler::Rule>().add_systems(Startup, ruler::prepare)
        .add_systems(PostUpdate, (spring::sways.after(TransformSystems::Propagate), (ruler::measure, ruler::draw).chain().after(spring::sways)))
        .run();
}

fn light(mut c: Commands) {
    // key, fill and back light: no side looks flat
    for (lux, from) in [(3800.0, Vec3::new(-1.5, 2.5, 3.0)), (1300.0, Vec3::new(3.0, 1.0, 1.5)), (2200.0, Vec3::new(0.8, 2.0, -3.0))] {
        c.spawn((DirectionalLight { illuminance: lux, shadow_maps_enabled: false, ..default() }, Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y)));
    }
}
fn wear_default(mut est: ResMut<State>, med: Res<Measures>) { est.parts = med.cat.factory() }
fn per_puppet(c: &mut Commands, srv: &AssetServer, graphs: &mut Assets<AnimationGraph>, loose_res: &Standalones, name: &'static str) {
    let Some(file) = loose_res.id(name).map(frand::body_model) else { return };
    let (g, i) = AnimationGraph::from_clip(srv.load(GltfAssetLabel::Animation(0).from_asset(file.clone())));
    let g = graphs.add(g);
    c.spawn((Puppet(name), WorldAssetRoot(srv.load(GltfAssetLabel::Scene(0).from_asset(file))), AnimationGraphHandle(g), Play(i))).observe(ready);
}
fn open_window(mut c: Commands) {
    c.spawn((Camera3d::default(), Projection::Perspective(PerspectiveProjection { near: 0.02, ..default() }), Tonemapping::None, Gaze, Transform::default())); // close up: to see small pieces
}

/// The file loaded: notes pieces, rest position of the bones and materials.
fn ready(
    ev: On<WorldInstanceReady>, mut c: Commands, children: Query<&Children>, names: Query<&Name>, tr: Query<&Transform>,
    root: Query<(&AnimationGraphHandle, &Play, &Puppet)>, players: Query<Entity, With<AnimationPlayer>>,
    mats: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>, mut std: ResMut<Assets<StandardMaterial>>, mut imgs: ResMut<Assets<Image>>,
    mesh_list: Query<(&Mesh3d, &ChildOf, Option<&SkinnedMesh>, Option<&MeshMorphWeights>)>, mut toons: ResMut<Assets<Toon>>, mut lines: ResMut<Assets<Outline>>,
    mut colors: ResMut<Colors>, med: Res<Measures>, parents: Query<&ChildOf>, (mut loose_set, bones, mut cloths): (Query<&mut Standalone>, Query<&Bones>, Query<&mut spring::Cloths>),
) {
    // a standalone piece starts using the body's bones; the ones it came with leave at the end
    let mut loose_one = loose_set.get_mut(ev.entity).ok(); let mut leftover = vec![];
    let Ok((g, t, b)) = root.get(loose_one.as_ref().map_or(ev.entity, |a| a.owner)) else { return };
    let swap = |x: &SkinnedMesh| -> SkinnedMesh {
        let Some(o) = loose_one.as_ref().and_then(|a| bones.get(a.owner).ok()) else { return x.clone() };
        SkinnedMesh { joints: x.joints.iter().map(|j| { let n = names.get(*j).map(|n| n.as_str()).unwrap_or(""); if n.starts_with("spring_") { return *j } o.name.get(n).copied().unwrap_or_else(|| { eprintln!("PIECE asks for bone '{n}', which the body does not have"); *j }) }).collect(), ..x.clone() }
    };
    let (mut no, mut nm) = (0, 0);
    for e in children.iter_descendants(ev.entity) {
        if players.contains(e) { c.entity(e).insert((AnimationGraphHandle(g.0.clone()), Play(t.0))); }
        if loose_one.is_some() && let Ok((_, _, Some(x), _)) = mesh_list.get(e) { c.entity(e).insert(swap(x)); }
        if let Ok((n, m)) = mats.get(e) {
            nm += 1;
            let color = std.get(&m.0).map(|x| x.base_color).unwrap_or(Color::WHITE);
            let part = n.0.starts_with("part_") || n.0.starts_with("fabric_");
            let of_body = mesh_list.get(e).ok().and_then(|x| names.get(x.1.0).ok()).is_some_and(|x| x.as_str() == "Body");
            let chunk = n.0.strip_prefix("part_").filter(|_| of_body).map(str::to_string);
            if let Some(p) = &chunk && let Ok(x) = mesh_list.get(e) { c.entity(e).insert(Part::new_item(p, ev.entity, &x.0.0)); }
            let key = format!("{}|{}", b.0, n.0);
            // texture the piece brought: gets smaller versions, so it does not flicker from afar
            if part && !colors.0.contains_key(&key) && let Some(x) = std.get(&m.0).and_then(|s| s.base_color_texture.clone()).and_then(|t| imgs.get(&t).and_then(parts::with_mips)) && let Some(mut s) = std.get_mut(&m.0) { s.base_color_texture = Some(imgs.add(x)) }
            // piece loaded again: uses the texture that is already done
            if let Some(x) = colors.0.get(&key).filter(|x| x.normal != m.0).and_then(|x| x.texture.clone()) && let Some(mut s) = std.get_mut(&m.0) { s.base_color_texture = Some(x) }
            let texture = std.get(&m.0).and_then(|s| s.base_color_texture.clone()).filter(|_| part);
            let toon = colors.0.entry(key).or_insert_with(|| {
                let t = Toon { color: color.into(), shadow: color.into(), light: if part { Vec4::new(-1.5, 2.5, 3.0, 0.0) } else { Vec4::W }, tweak: Vec4::ZERO, glow: Vec4::new(texture.is_some() as u8 as f32, 0.0, 0.0, 0.0), palette: texture.clone(), shadows: None };
                let l = Outline { color: LinearRgba::BLACK, measure: Vec4::new(2.5, 0.006, texture.is_some() as u8 as f32, 0.0), texture: texture.clone() };
                Inks { normal: m.0.clone(), cel: toons.add(t), line: lines.add(l), color, texture: texture.clone() }
            });
            // the same paint in several files (each side of a pair may come from a different one): everyone uses the first
            let (normal, toon, line) = (toon.normal.clone(), toon.cel.clone(), toon.line.clone());
            if normal != m.0 { c.entity(e).insert(MeshMaterial3d(normal.clone())); }
            c.entity(e).insert(Both(normal, toon));
            let loose = n.0.contains('+').then(|| n.0.clone());
            if let Some(x) = &loose { c.entity(e).insert(Optional(x.clone())); }
            // outline: twin of the skin, on the same node, with the same bones and shape keys
            if part && let Ok((mesh, parent, skin, keys)) = mesh_list.get(e) {
                let mut g = c.spawn((Line, mesh.clone(), MeshMaterial3d(line.clone()), NoFrustumCulling, ChildOf(parent.0), Visibility::Hidden));
                if let Some(p) = &chunk { g.insert(Part::new_item(p, ev.entity, &mesh.0)); }
                if let Some(x) = loose { g.insert(Optional(x)); }
                if let Some(x) = skin { g.insert(swap(x)); }
                if let Some(x) = keys { g.insert(x.clone()); }
            }
        }
        let Ok(n) = names.get(e) else { continue };
        if loose_one.is_some() { if n.as_str() == "root" || n.split_once("__").is_some_and(|x| loose_one.as_ref().is_some_and(|a| a.slot != x.0)) { leftover.push(e) } continue }
        if let Some(o) = tr.get(e).ok().and_then(|t| med.bone(b.0, n, t)) { c.entity(e).insert(o); }
        if n.starts_with("mixamorig") { no += 1; if let Ok(x) = tr.get(e) { c.entity(e).insert(PostIdle(*x)); } }
    }
    for e in leftover { c.entity(e).try_despawn(); } // the primitives already come out together with the mesh
    colors.1 += 1;
    let idle = |e: Entity, until: Entity| std::iter::once(e).chain(parents.iter_ancestors(e).take_while(|a| *a != until)).filter_map(|x| tr.get(x).ok()).fold(Mat4::IDENTITY, |m, t| t.to_matrix() * m);
    if let Some(a) = &mut loose_one {
        if let (Ok(o), Ok(mut p)) = (bones.get(a.owner), cloths.get_mut(a.owner)) {
            let mut by_name = o.name.clone(); by_name.extend(children.iter_descendants(ev.entity).filter_map(|e| Some((names.get(e).ok()?.to_string(), e))).filter(|x| x.0.starts_with("spring_")));
            p.put(ev.entity, &a.slot, &a.piece, &a.springs, &by_name, |e| o.idle.get(&e).copied().unwrap_or_else(|| idle(e, ev.entity)));
        }
        a.step = 1; println!("PIECE {} {}/{} chunks={nm}", b.0, a.slot, a.piece); return
    }
    // clothes that sway
    if let Some((_, txt)) = BODIES.iter().find(|x| x.0 == b.0) {
        let by_name: bevy::platform::collections::HashMap<String, Entity> = children.iter_descendants(ev.entity).filter_map(|e| Some((names.get(e).ok()?.to_string(), e))).collect();
        let stored = by_name.values().map(|e| (*e, idle(*e, ev.entity))).collect();
        c.entity(ev.entity).insert((spring::on(txt, &by_name, |e| idle(e, ev.entity)), Bones { name: by_name, idle: stored }));
    }
    println!("READY {} bones={no} chunks={nm}", b.0);
}
/// Keeps only the chosen body loaded. The old one leaves when the new one is ready, so the screen does not flicker.
fn swap_body(mut c: Commands, est: Res<State>, srv: Res<AssetServer>, mut graphs: ResMut<Assets<AnimationGraph>>, loose_res: Res<Standalones>, teste: Option<Res<Script>>, q: Query<(Entity, &Puppet, Has<Full>)>, mut colors: ResMut<Colors>, mut dups: ResMut<trim::Dups>) {
    if teste.is_some() { return } // the photo test uses them all at the same time
    let Some((name, _)) = BODIES.iter().find(|x| x.0 == est.body) else { return };
    if !q.iter().any(|x| x.1.0 == *name) { per_puppet(&mut c, &srv, &mut graphs, &loose_res, name); return }
    if q.iter().any(|x| x.1.0 == *name && !x.2) { return }
    for (e, b, _) in &q { if b.0 != *name {
        c.entity(e).despawn(); trim::clean(&mut dups); let old = format!("{}|", b.0); colors.0.retain(|k, _| !k.starts_with(&old));
    } }
}
fn show_body(est: Res<State>, mut q: Query<(&Puppet, &mut Visibility, Has<Full>)>) {
    let arrived = q.iter().any(|x| x.0.0 == est.body && x.2);
    for (b, mut v, _) in &mut q {
        let new_one = if b.0 == est.body || !arrived { Visibility::Inherited } else { Visibility::Hidden };
        if *v != new_one { *v = new_one }
    }
}
fn apply_pieces(est: Res<State>, med: Res<Measures>, loose_res: Res<Standalones>, mut skin: Query<(&Part, &mut Visibility), Without<Line>>, mut loose_list: Query<(&Optional, &mut Visibility), (Without<Part>, Without<Line>)>) {
    if loose_res.wait { return }
    let (some, outside) = (med.cat.covered(&est.parts), med.cat.off(&est.parts));
    for (o, mut v) in &mut loose_list {
        let new_one = if outside.contains(&o.0) { Visibility::Hidden } else { Visibility::Inherited };
        if *v != new_one { *v = new_one }
    }
    for (p, mut v) in &mut skin {
        let new_one = if p.empty || some.contains(&p.name) { Visibility::Hidden } else { Visibility::Inherited };
        if *v != new_one { *v = new_one }
    }
}
fn turn_puppet(time: Res<Time>, est: Res<State>, mut q: Query<&mut Transform, With<Puppet>>) {
    let a = if est.spin { (est.fixed_time.unwrap_or(time.elapsed_secs()) * 3.0).sin() * 1.3 } else { 0.0 };
    for mut t in &mut q { let r = Quat::from_rotation_y(a); if t.rotation != r { t.rotation = r } }
}
fn animate_body(est: Res<State>, mut q: Query<(&mut AnimationPlayer, &Play)>, mut bones: Query<(&PostIdle, &mut Transform)>) {
    for (mut p, t) in &mut q {
        if let Some(s) = est.fixed_time {
            let a = p.play(t.0); a.seek_to(s); a.pause();
        } else if est.walk {
            if !p.is_playing_animation(t.0) { p.play(t.0).repeat(); }
        } else if p.is_playing_animation(t.0) {
            p.stop_all();
            for (r, mut x) in &mut bones { *x = r.0 }
        }
    }
}
type Painted = (bool, [f32; 3], usize, Cel, parts::Uses);
/// Images of each palette (color and glow) and what is painted on them.
type Palettes = BTreeMap<String, (Handle<Image>, Handle<Image>, Paint)>;
fn colors(est: Res<State>, cs: Res<Colors>, mut mats: ResMut<Assets<StandardMaterial>>, mut toons: ResMut<Assets<Toon>>, mut lines: ResMut<Assets<Outline>>, med: Res<Measures>, mut imgs: ResMut<Assets<Image>>, mut pals: Local<Palettes>, mut tab: Local<Option<(Cel, Handle<Image>)>>, mut before: Local<Option<Painted>>) {
    let now = (est.by_part, est.skin, cs.1 as usize, est.cel.clone(), est.parts.clone());
    if before.as_ref() == Some(&now) { return }
    *before = Some(now);
    let k = &est.cel;
    // the shadow table is only rebuilt when the shadow rule changes, and only if there is a textured piece
    let paints = med.cat.paints(&est.parts, est.skin); let cloth = paints.values().any(|p| matches!(p, Paint::Fabric(_)));
    if (cloth || cs.0.values().any(|x| x.texture.is_some())) && !tab.as_ref().is_some_and(|x| (x.0.own, x.0.strength, x.0.shadow) == (k.own, k.strength, k.shadow)) { *tab = Some((k.clone(), imgs.add(cel::table(k)))) }
    for (m, p) in &paints { if !matches!(p, Paint::Color(_)) {
        if pals.get(m).is_some_and(|x| x.2 == *p) { continue }
        let (a, b) = match p { Paint::Palette(side, c) => parts::palette(*side, c), Paint::Fabric(l) => (parts::fabric(l), Image::default()), Paint::Color(_) => continue };
        pals.insert(m.clone(), (imgs.add(a), imgs.add(b), p.clone())); // new image: swapping the pixels of an existing one only updates the largest size, and from afar the old color stays
    } }
    for (n, Inks { normal: h, cel: t, line, color: orig, texture }) in &cs.0 {
        let (body, n) = n.split_once('|').unwrap();
        if let Some((a, b, c)) = pals.get(n).filter(|_| matches!(paints.get(n), Some(Paint::Palette(..)))) {
            let glows = c.glows();
            if let Some(mut m) = mats.get_mut(h) { m.base_color = Color::WHITE; m.base_color_texture = Some(a.clone()); m.emissive_texture = Some(b.clone()); m.emissive = if glows { LinearRgba::WHITE * 4.0 } else { LinearRgba::BLACK }; m.alpha_mode = AlphaMode::Opaque; }
            if let Some(mut m) = toons.get_mut(t) { m.color = LinearRgba::WHITE; m.glow = Vec4::new(0.0, 1.0, 0.0, 0.0); m.palette = Some(a.clone()); }
            continue;
        }
        let color = if let Some(x) = n.split_once('+').filter(|_| est.by_part && paints.get(n) == Some(&Paint::Color(est.skin))).and_then(|x| cs.0.get(&format!("{body}|part_{}", parts::base(x.0.trim_start_matches("fabric_"))))) { x.color } // follows the skin
            else if let Some(Paint::Color(c)) = paints.get(n) { Color::linear_rgb(c[0], c[1], c[2]) }
            else if let Some(Paint::Fabric(_)) = paints.get(n) { Color::WHITE }
            else if !n.starts_with("part_") { continue }
            else if est.by_part { *orig } else { Color::linear_rgb(est.skin[0], est.skin[1], est.skin[2]) };
        // the image of a patterned cloth comes and goes; the one the piece brought stays
        let texture = &pals.get(n).filter(|_| matches!(paints.get(n), Some(Paint::Fabric(_)))).map(|x| x.0.clone()).or(texture.clone());
        if let Some(mut m) = mats.get_mut(h) { m.base_color = color; m.base_color_texture = texture.clone(); }
        if let Some(mut m) = toons.get_mut(t) {
            m.palette = texture.clone(); m.glow.x = texture.is_some() as u8 as f32;
            m.color = color.into(); m.shadow = cel::shadow(m.color, k); m.shadows = tab.as_ref().filter(|_| texture.is_some()).map(|x| x.1.clone());
            m.tweak = Vec4::new(k.cut, k.softness, if k.three { 3.0 } else { 2.0 }, k.border);
        }
        if let Some(mut m) = lines.get_mut(line) { m.texture = texture.clone(); m.measure.x = k.outline; let c = LinearRgba::from(color); m.color = if texture.is_some() && k.own_line { LinearRgba::rgb(c.red, c.green, c.blue) * (0.10 + k.line_light).powi(3) } else { cel::line(c, k) }; m.measure.z = (texture.is_some() && k.own_line) as u8 as f32; }
    }
}
/// Swaps each chunk's material and shows/hides the outline.
fn enable_cel(est: Res<State>, mut c: Commands, q: Query<(Entity, &Both, Has<MeshMaterial3d<Toon>>)>, mut lines: Query<(&mut Visibility, Option<&Part>, Option<&Optional>), With<Line>>, med: Res<Measures>) {
    for (e, d, already) in &q {
        if est.cel.on && !already { c.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(d.1.clone())); }
        if !est.cel.on && already { c.entity(e).remove::<MeshMaterial3d<Toon>>().insert(MeshMaterial3d(d.0.clone())); }
    }
    let (some, outside, on) = (med.cat.covered(&est.parts), med.cat.off(&est.parts), est.cel.on && est.cel.outline > 0.05);
    for (mut v, p, o) in &mut lines {
        let new_one = if on && !p.is_some_and(|p| p.empty || some.contains(&p.name)) && !o.is_some_and(|o| outside.contains(&o.0)) { Visibility::Inherited } else { Visibility::Hidden };
        if *v != new_one { *v = new_one }
    }
}
/// A mesh with shape keys created by code (the outline) freezes in Bevy 0.20 if nothing in it changes after the
/// first visible frame. The touch fixes it. The pieces from the file do not need it (measured), but they are few.
fn wake_keys(mut q: Query<(&mut Mesh3d, &ViewVisibility), With<MeshMorphWeights>>) {
    for (mut m, v) in &mut q { if v.get() { m.set_changed(); } }
}
fn camera(est: Res<State>, mut q: Query<&mut Transform, With<Gaze>>) { for mut t in &mut q { *t = est.view.place() } }

// ---------------------------------------------------------------- windowless test
struct Photo { name: String, src_file: &'static str, choice: Vec<(&'static str, &'static str)>, clock: f32, face: Vec<(&'static str, f32)>, cam: (f32, f32, f32), by_part: bool, cel: u8, body: &'static [(&'static str, f32)] } // cel: 0 normal, 1 cel, 2 cel without outline, 3 cel 3 tones
const KINDS: [(&str, &[(&str, f32)]); 6] = [("normal", &[]), ("child", &[("height", 0.75), ("head", 1.3), ("leg_length", 0.8), ("arm_length", 0.85)]),
    ("high", &[("height", 1.1), ("head", 0.8), ("leg_length", 1.4), ("arm_length", 1.25), ("torso", 1.15)]),
    ("strong", &[("shoulder", 1.3), ("arm_thick", 1.4), ("leg_thick", 1.3), ("belly", 1.15), ("hand", 1.3), ("foot", 1.2)]),
    ("fat", &[("belly", 1.4), ("hips", 1.25), ("leg_thick", 1.3), ("arm_thick", 1.25), ("leg_length", 0.85)]),
    ("thin", &[("belly", 0.75), ("hips", 0.85), ("leg_thick", 0.75), ("arm_thick", 0.7), ("shoulder", 0.85)])];
const BLENDS: [(&str, [&str; 4]); 4] = [("mistA", ["normal", "straight", "thin", "ponytail"]), ("mistB", ["choppy", "choppy", "long", "long"]), ("mistC", ["close_cut", "none", "none", "none"]), ("mistD", ["normal", "side", "bob", "ponytail"])];
const LOOKS: [&[&str]; 4] = [&["shirt/tshirt", "pants/pants", "footwear/shoe"], &["shirt/long_sleeve", "pants/skirt", "footwear/boot"], &["shirt/tank_top", "pants/shorts", "footwear/boot", "glove/glove"], &["shirt/long_sleeve", "pants/pants", "footwear/boot", "glove/glove"]];
const IRIS: [(&str, &str); 8] = [("ready", r##"{"eye": {"piece": "anime", "iris": {"image": "anime_blue"}}}"##), ("ready_pink", r##"{"eye": {"piece": "almond", "iris": {"image": "anime_blue", "ink": "#FF9AD0"}}}"##),
    ("rays", r##"{"eye": {"piece": "anime", "iris": {"drawing": "rays", "drawing_color": "#BFFFE8"}}}"##),
    ("cat", r##"{"eye": {"piece": "angry", "iris": {"drawing": "rays", "drawing_color": "#7A3A00", "top": "#B06A10", "bottom": "#FFD040", "light": "#FFF0A0", "rim": "#4A2000"}, "pupil": {"shape": "cat", "size": 1.6}}}"##),
    ("heart", r##"{"eye": {"piece": "round", "iris": {"top": "#7A1050", "bottom": "#FF70B0", "light": "#FFD0E8", "drawing": "sparkles"}, "pupil": {"shape": "heart", "color": "#D01050", "size": 1.3}}}"##),
    ("star", r##"{"eye": {"piece": "almond", "iris": {"top": "#102070", "bottom": "#4090FF", "light": "#C0E0FF", "drawing": "rings"}, "pupil": {"shape": "star", "color": "#FFE040", "size": 1.3}}}"##),
    ("spiral", r##"{"eye_L": {"piece": "anime", "iris": {"drawing": "spiral", "incandescence": 0.5}, "pupil": {"shape": "none"}}, "eye_R": {"piece": "anime", "iris": {"drawing": "petals", "drawing_color": "#FFB0E0"}, "pupil": {"shape": "diamond"}}}"##),
    ("cross", r##"{"eye_L": {"piece": "anime", "iris": {"drawing": "heart", "drawing_color": "#FF5080"}, "pupil": {"size": 0.5}}, "eye_R": {"piece": "anime", "iris": {"drawing": "star", "drawing_color": "#FFF0A0"}, "pupil": {"shape": "slit"}}}"##)];
const PAIRS: [(&str, &str); 4] = [("eyes", r##"{"eye_L": {"piece": "angry", "iris": {"top": "#7A0A05", "bottom": "#FF5A10", "incandescence": 1}}, "eye_R": {"piece": "round", "iris": {"top": "#0B2E7A", "bottom": "#40C8FF"}}, "eyebrow_L": {"piece": "thick", "color": "#E03020"}, "eyebrow_R": {"piece": "thin", "color": null}, "ear_L": {"piece": "elf"}, "ear_R": {"piece": "robot", "paint": "#9AA3AD"}}"##),
    ("hands", r##"{"hand_L": {"piece": "hook", "paint": "#9AA3AD"}, "hand_R": {"piece": "default", "nail": "#D8405F"}, "foot_L": {"piece": "hoof", "paint": "#3A2A20"}, "foot_R": {"piece": "block", "paint": "#4060C0"}, "nose": {"piece": "ball", "paint": "#D83A2E"}, "footwear": {"piece": "none"}}"##),
    ("nails", r##"{"hand_L": {"piece": "default", "nail": "#2050D0"}, "hand_R": {"piece": "big", "nail": "#D8405F"}}"##),
    ("hairs", r##"{"hair-base": {"color": "#202028"}, "hair-front": {"piece": "straight", "color": "#E03060"}, "hair-sides": {"piece": "long", "color": "#40A0E0", "motion": 0.5}, "hair-back": {"piece": "twintails", "motion": 2, "elastic": {"color": "#FFE040"}}, "pants": {"piece": "skirt", "motion": 1.5}}"##)];
const PATTERNS: [(&str, &str); 6] = [("stripes", r##"{"shirt": {"piece": "long_sleeve", "color": "#FFFFFF", "pattern": {"drawing": "stripes", "color": "#D03030"}}, "pants": {"piece": "pants", "color": "#2E4A80", "pattern": {"drawing": "denim"}}, "footwear": {"piece": "shoe", "pattern": {"drawing": "checks", "repeat": 4}}}"##),
    ("plaid", r##"{"shirt": {"piece": "tshirt", "color": "#B02A2A", "pattern": {"drawing": "plaid", "color": "#101020"}}, "pants": {"piece": "skirt", "color": "#E8D8B0", "pattern": {"drawing": "gingham", "color": "#805020", "repeat": 3}}, "footwear": {"piece": "boot", "pattern": {"drawing": "zigzag", "color": "#E0B060"}}}"##),
    ("dots", r##"{"shirt": {"piece": "tank_top", "color": "#F28AB0", "pattern": {"drawing": "hearts"}}, "pants": {"piece": "shorts", "color": "#3A3F55", "pattern": {"drawing": "dots", "color": "#FFD040", "repeat": 3}}, "glove": {"piece": "glove", "pattern": {"drawing": "stars", "color": "#FFE080"}}}"##),
    ("camo", r##"{"shirt": {"piece": "long_sleeve", "color": "#7A8A4A", "pattern": {"drawing": "knit", "color": "#E0E8C0"}}, "pants": {"piece": "pants", "color": "#7A8A4A", "pattern": {"drawing": "camouflage", "color": "#2A3A20", "repeat": 1}}}"##),
    ("vertical", r##"{"shirt": {"piece": "tshirt", "color": "#204080", "pattern": {"drawing": "vertical_stripes", "color": "#F0F0F0"}}, "pants": {"piece": "skirt", "color": "#603080", "pattern": {"drawing": "flowers", "color": "#FFC0E0"}}, "footwear": {"piece": "boot", "pattern": {"drawing": "diagonal"}}}"##),
    ("plain", r##"{"shirt": {"pattern": {"color": "#FF0000"}}}"##)];
const SHADOWS: [(&str, &str, &str); 6] = [("brown", "#F3BC97", r##"{}"##),
    ("blond", "#FFE0C8", r##"{"hair-base": {"color": "#F2D06B"}, "hair-front": {"color": "#F2D06B"}, "hair-sides": {"color": "#F2D06B"}, "hair-back": {"color": "#F2D06B"}, "shirt": {"color": "#FFFFFF"}, "pants": {"color": "#3A4A7A"}}"##),
    ("black", "#8A5A3C", r##"{"hair-base": {"color": "#202028"}, "hair-front": {"color": "#202028"}, "hair-sides": {"color": "#202028"}, "hair-back": {"color": "#202028"}, "shirt": {"color": "#FFD83A"}, "pants": {"color": "#202020"}}"##),
    ("green", "#7CB85A", r##"{"hair-base": {"color": "#E7508F"}, "hair-front": {"color": "#E7508F"}, "hair-sides": {"color": "#E7508F"}, "hair-back": {"color": "#E7508F"}, "shirt": {"color": "#8E5BD0"}, "pants": {"color": "#C9CDD2"}}"##),
    ("blue", "#8FB8F0", r##"{"hair-base": {"color": "#FFFFFF"}, "hair-front": {"color": "#FFFFFF"}, "hair-sides": {"color": "#FFFFFF"}, "hair-back": {"color": "#FFFFFF"}, "shirt": {"color": "#FF0000"}, "pants": {"color": "#FFFF00"}}"##),
    ("dark", "#4A2A1C", r##"{"hair-base": {"color": "#7A2A18"}, "hair-front": {"color": "#7A2A18"}, "hair-sides": {"color": "#7A2A18"}, "hair-back": {"color": "#7A2A18"}, "shirt": {"color": "#2FA86A"}, "pants": {"color": "#805030"}}"##)];
#[derive(Resource)]
struct Script { dir: PathBuf, photos: Vec<Photo>, i: usize, wait: u32, requested: bool, target: Option<Handle<Image>> }
impl Script {
    fn new_one(dir: PathBuf) -> Self {
        std::fs::create_dir_all(&dir).unwrap();
        let mut f = vec![];
        // 1. seam between the pieces, in several poses
        for (ti, t) in [0.0f32, 0.3, 0.625, 1.3, 1.875].into_iter().enumerate() {
            for (ci, cam) in [(0.35, 1.25, 0.5), (1.9, 1.25, 0.5), (std::f32::consts::PI, 1.25, 0.5), (0.2, 0.55, 0.8)].into_iter().enumerate() {
                {
                    f.push(Photo { name: format!("seam_{ti}_{ci}_pieces"), src_file: "male", choice: vec![], clock: t, face: vec![], cam, by_part: false, cel: 0, body: &[] });
                }
            }
        }
        // 2. face
        for (n, r) in [("idle", vec![]), ("middle", vec![("blink_L", 0.6), ("blink_R", 0.6)]), ("closed", vec![("blink_L", 1.0), ("blink_R", 1.0)]), ("wink", vec![("blink_L", 1.0)]),
            ("A", vec![("mouth_A", 1.0)]), ("E", vec![("mouth_E", 1.0)]), ("I", vec![("mouth_I", 1.0)]), ("O", vec![("mouth_O", 1.0)]), ("U", vec![("mouth_U", 1.0)]), ("mouth_closed", vec![("mouth_closed", 1.0)])] {
            {
                f.push(Photo { name: format!("face_{n}_pieces"), src_file: "male", choice: vec![], clock: 0.0, face: r.clone(), cam: (0.2, 0.55, 0.78), by_part: false, cel: 0, body: &[] });
            }
        }
        // close up: closed eye and open mouth, to see the light on the shape keys
        for (n, r, cam) in [("eye", vec![], (0.5, 0.30, 0.81)), ("eye_closed", vec![("blink_L", 1.0), ("blink_R", 1.0)], (0.5, 0.30, 0.81)), ("mouth_A", vec![("mouth_A", 1.0)], (0.2, 0.30, 0.70))] {
            f.push(Photo { name: format!("near_{n}"), src_file: "male", choice: vec![], clock: 0.0, face: r, cam, by_part: false, cel: 0, body: &[] });
        }
        // 3. swaps
        for (n, e) in [("A", vec![("eye", "round"), ("mouth", "smile")]), ("B", vec![("nose", "ball"), ("eye", "angry"), ("hand", "hook"), ("foot", "hoof")]),
            ("C", vec![("nose", "long_rectangular"), ("eye", "almond"), ("mouth", "open_O"), ("ear", "robot"), ("hand", "ball"), ("foot", "block")]),
            ("D", vec![("eye", "almond"), ("mouth", "smile"), ("ear", "elf"), ("hand", "big"), ("foot", "big")])] {
            for pp in [false, true] { f.push(Photo { name: format!("swap_{n}_{}", if pp { "color" } else { "skin" }), src_file: "male", choice: e.clone(), clock: 0.625, face: vec![], cam: (0.35, 1.3, 0.5), by_part: pp, cel: 0, body: &[] }); }
        }
        // 4. cel shading
        let eu = "male";
        for (n, cam) in [("front", (0.2, 1.25, 0.5)), ("side", (1.57, 1.25, 0.5)), ("back", (std::f32::consts::PI, 1.25, 0.5)), ("face", (0.25, 0.55, 0.78)), ("hand", (0.5, 0.4, 0.4)), ("far", (0.3, 2.5, 0.5))] {
            for k in 0..4u8 { f.push(Photo { name: format!("cel_{n}_{k}"), src_file: eu, choice: vec![], clock: 0.0, face: vec![], cam, by_part: false, cel: k, body: &[] }); }
        }
        for (ti, t) in [0.3f32, 0.625, 1.3].into_iter().enumerate() { {
            f.push(Photo { name: format!("celpose_{ti}_pieces"), src_file: eu, choice: vec![], clock: t, face: vec![], cam: (0.35, 1.25, 0.5), by_part: false, cel: 1, body: &[] });
        } }
        for (n, r) in [("middle", vec![("blink_L", 0.6), ("blink_R", 0.6)]), ("closed", vec![("blink_L", 1.0), ("blink_R", 1.0)]), ("A", vec![("mouth_A", 1.0)]), ("O", vec![("mouth_O", 1.0)])] {
            f.push(Photo { name: format!("celface_{n}"), src_file: eu, choice: vec![], clock: 0.0, face: r, cam: (0.25, 0.55, 0.78), by_part: false, cel: 1, body: &[] });
        }
        for (n, e) in [("A", vec![("eye", "round"), ("mouth", "smile")]), ("B", vec![("nose", "ball"), ("eye", "angry"), ("hand", "hook"), ("foot", "hoof")]),
            ("C", vec![("nose", "long_rectangular"), ("eye", "almond"), ("mouth", "open_O"), ("ear", "robot"), ("hand", "ball"), ("foot", "block")]),
            ("D", vec![("eye", "almond"), ("mouth", "smile"), ("ear", "elf"), ("hand", "big"), ("foot", "big")])] {
            for pp in [false, true] { f.push(Photo { name: format!("celswap_{n}_{}", if pp { "color" } else { "skin" }), src_file: eu, choice: e.clone(), clock: 0.625, face: vec![], cam: (0.35, 1.3, 0.5), by_part: pp, cel: 1, body: &[] }); }
        }
        // 6. body controls (the same types as in photos.py)
        for (n, v) in KINDS { for (t, cam) in [(0.0f32, (0.35, 1.75, 0.55)), (0.625, (0.35, 1.75, 0.55)), (1.875, (1.3, 1.75, 0.55))] { {
            f.push(Photo { name: format!("body_{n}_{}_pieces", (t * 1000.0) as u32), src_file: eu, choice: vec![], clock: t, face: vec![], cam, by_part: false, cel: 1, body: v });
        } } }
        // 9. clothes
        for (b, src_file) in [("m", "male"), ("f", "female")] { for l in 0..LOOKS.len() {
            for (n, t, cam, v) in [("front", 0.0f32, (0.35, 1.5, 0.48), &[][..]), ("back", 0.0, (2.8, 1.5, 0.48), &[]), ("walk1", 0.625, (0.35, 1.5, 0.48), &[]), ("walk2", 1.875, (1.0, 1.5, 0.48), &[]), ("strong", 0.625, (0.35, 1.6, 0.5), KINDS[3].1), ("fat", 1.875, (0.35, 1.6, 0.5), KINDS[4].1)] {
                f.push(Photo { name: format!("clothing_{l}_{b}_{n}"), src_file, choice: vec![], clock: t, face: vec![], cam, by_part: false, cel: 1, body: v });
            }
        } }
        // 11. holes in the cut skin: from above and from below
        for (b, src_file) in [("m", "male"), ("f", "female")] { for l in 0..LOOKS.len() { for (tp, v) in [("normal", &[][..]), ("fat", KINDS[4].1), ("thin", KINDS[5].1)] {
            for (n, t, cam) in [("top", 0.625f32, (0.35f32, 1.2f32, 0.5f32)), ("bottom", 1.875, (0.35, 1.3, 0.4)), ("topc", 1.875, (2.8, 1.2, 0.5)), ("bottomc", 0.625, (2.8, 1.3, 0.4))] {
                f.push(Photo { name: format!("opening_{l}_{b}_{tp}_{n}"), src_file, choice: vec![], clock: t, face: vec![], cam, by_part: false, cel: 1, body: v });
            }
        } } }
        // 12. hair, still and swaying
        for (b, src_file) in [("m", "male"), ("f", "female")] { for v in ["short", "choppy", "bob", "long", "ponytail", "mistA", "mistB", "mistC", "mistD"] {
            for (n, t, cam) in [("front", 0.0f32, (0.35f32, 1.5f32, 0.55f32)), ("back", 0.0, (2.8, 1.5, 0.55)), ("spring_walk", 0.8, (2.4, 1.5, 0.55)), ("spring_spin_1", 1.2, (2.2, 1.5, 0.55)), ("spring_spin_2", 1.7, (2.2, 1.5, 0.55))] {
                f.push(Photo { name: format!("hair_{v}_{b}_{n}"), src_file, choice: vec![], clock: t, face: vec![], cam, by_part: false, cel: 1, body: &[] });
            }
            f.push(Photo { name: format!("hair_{v}_{b}_elf"), src_file, choice: vec![("ear", "elf"), ("eye", "angry")], clock: 0.0, face: vec![], cam: (0.7, 0.75, 0.82), by_part: false, cel: 1, body: &[] });
            f.push(Photo { name: format!("hair_{v}_{b}_bighead"), src_file, choice: vec![], clock: 0.625, face: vec![], cam: (2.5, 1.5, 0.55), by_part: false, cel: 1, body: KINDS[4].1 });
        } }
        // 15. twintails and movement strength: hair_twintails_<body>_spring_<what>_<strength>
        for (b, src_file) in [("m", "male"), ("f", "female")] {
            for (n, t, cam, v) in [("front", 0.0f32, (0.35f32, 1.7f32, 0.5f32), &[][..]), ("side", 0.0, (1.57, 1.7, 0.5), &[]), ("back", 0.0, (2.8, 1.7, 0.5), &[]), ("fat", 0.625, (2.5, 1.8, 0.5), KINDS[4].1), ("high", 0.625, (0.35, 2.0, 0.6), KINDS[2].1), ("near", 0.0, (2.2, 0.8, 0.75), &[]), ("near2", 0.0, (0.7, 0.8, 0.8), &[]), ("strong", 1.875, (0.6, 1.8, 0.5), KINDS[3].1)] {
                f.push(Photo { name: format!("hair_twintails_{b}_{n}"), src_file, choice: vec![], clock: t, face: vec![], cam, by_part: false, cel: 1, body: v });
            }
            for strength in [0, 50, 100, 200, 250] { for (n, t) in [("walk", 0.8f32), ("walk", 1.9), ("spin", 1.2), ("spin", 1.7)] {
                f.push(Photo { name: format!("hair_twintails_{b}_spring_{n}_{}_f{strength}", (t * 1000.0) as u32), src_file, choice: vec![], clock: t, face: vec![], cam: (0.5, 1.8, 0.5), by_part: false, cel: 1, body: &[] });
            } }
        }
        // 17. arms pushing the hair: the moments when it went through the most
        for (b, src_file) in [("m", "male"), ("f", "female")] { for (v, n, t) in [("twintails", "walk", 0.65f32), ("twintails", "spin", 0.78), ("twintails", "spin", 0.9), ("long", "walk", 0.68), ("long", "spin", 0.68), ("long", "spin", 0.75)] {
            for (k, yaw) in [0.4f32, 1.6, 3.1, 4.7].into_iter().enumerate() {
                f.push(Photo { name: format!("hair_{v}_{b}_arm{k}_spring_{n}_{}", (t * 1000.0) as u32), src_file, choice: vec![], clock: t, face: vec![], cam: (yaw, 1.2, 0.45), by_part: false, cel: 1, body: &[] });
            }
        } }
        // 10. swaying skirt
        for (b, src_file) in [("m", "male"), ("f", "female")] { for (tp, v) in [("normal", &[][..]), ("strong", KINDS[3].1), ("fat", KINDS[4].1)] {
            for (n, t) in [("walk", 0.4f32), ("walk", 0.8), ("walk", 1.1), ("walk", 1.5), ("walk", 1.9), ("walk", 2.3), ("spin", 1.2), ("spin", 1.7), ("spin", 2.2)] {
                f.push(Photo { name: format!("spring_1_{b}_{tp}_{n}_{}", (t * 1000.0) as u32), src_file, choice: vec![], clock: t, face: vec![], cam: (0.5, 1.4, 0.45), by_part: false, cel: 1, body: v });
            }
        } }
        // 8. female body
        for (n, v) in KINDS { if n == "child" { continue } for (t, cam) in [(0.0f32, (0.35, 1.75, 0.55)), (0.625, (0.35, 1.75, 0.55)), (1.875, (1.3, 1.75, 0.55))] {
            f.push(Photo { name: format!("fem_body_{n}_{}", (t * 1000.0) as u32), src_file: "female", choice: vec![], clock: t, face: vec![], cam, by_part: false, cel: 1, body: v });
        } }
        for (n, r) in [("idle", vec![]), ("closed", vec![("blink_L", 1.0), ("blink_R", 1.0)]), ("A", vec![("mouth_A", 1.0)]), ("O", vec![("mouth_O", 1.0)])] { for k in [0u8, 1] {
            f.push(Photo { name: format!("fem_face_{n}_{k}"), src_file: "female", choice: vec![], clock: 0.0, face: r.clone(), cam: (0.25, 0.55, 0.8), by_part: false, cel: k, body: &[] });
        } }
        for (n, e) in [("B", vec![("nose", "ball"), ("eye", "angry"), ("hand", "hook"), ("foot", "hoof")]), ("C", vec![("nose", "long_rectangular"), ("eye", "almond"), ("mouth", "open_O"), ("ear", "robot"), ("hand", "ball"), ("foot", "block")]), ("D", vec![("eye", "almond"), ("mouth", "smile"), ("ear", "elf"), ("hand", "big"), ("foot", "big")])] {
            for pp in [false, true] { f.push(Photo { name: format!("fem_swap_{n}_{}", pp as u8), src_file: "female", choice: e.clone(), clock: 0.625, face: vec![], cam: (0.35, 1.3, 0.5), by_part: pp, cel: 1, body: &[] }); }
        }
        // 7. character sheets
        for n in sheet::listing() { f.push(Photo { name: format!("sheet_{n}"), src_file: eu, choice: vec![], clock: 0.0, face: vec![], cam: (0.35, 1.75, 0.55), by_part: false, cel: 1, body: &[] }); }
        // 13. expressions and eyebrows: expr_<expression>-<eyebrow>-<body>-<eye>
        for (b, src_file, z) in [("m", "male", 0.79f32), ("f", "female", 0.805)] {
            let mut strip = |name: String, yaw: f32, zoom: f32, o: &'static str, bo: &'static str, cel: u8| f.push(Photo { name, src_file, choice: vec![("eye", o), ("mouth", bo)], clock: 0.0, face: vec![], cam: (yaw, zoom, z), by_part: false, cel, body: &[] });
            for n in ["neutral", "happy", "laughing", "sad", "angry", "furious", "scared", "sleepy", "wink", "doubt"] {
                for (o, bo) in [("anime", "neutral"), ("round", "smile"), ("almond", "open_O"), ("angry", "neutral")] { strip(format!("expr_{n}-normal-{b}-{o}"), 0.2, 0.55, o, bo, 1) }
                strip(format!("expr_{n}-normal-{b}-side"), 1.0, 0.5, "anime", "neutral", 1); strip(format!("expr_{n}-thick-{b}-no_cel"), 0.2, 0.55, "anime", "neutral", 0);
                for x in ["speech", "blinks"] { strip(format!("expr_{n}-normal-{b}-{x}"), 0.2, 0.55, "anime", "neutral", 1) }
            }
            for s in std::env::var("BROW_PHOTO").unwrap_or("normal,thin,thick,straight,arched,short_crop".into()).split(',') { for n in ["neutral", "angry", "sad", "scared"] { strip(format!("expr_{n}-{s}-{b}-brow"), 0.2, 0.55, "anime", "neutral", 1) } }
        }
        // 14. eyes: colors, incandescence, gaze
        for (b, src_file, z) in [("m", "male", 0.80f32), ("f", "female", 0.815)] { for r in ["normal", "amber", "fire", "ice", "pink", "demon"] {
            for (n, yaw, zoom, o, cel) in [("anime", 0.2f32, 0.42f32, "anime", 1u8), ("round", 0.2, 0.42, "round", 1), ("almond", 0.2, 0.42, "almond", 1), ("angry", 0.2, 0.42, "angry", 1), ("side", 1.0, 0.42, "anime", 1), ("no_cel", 0.2, 0.42, "anime", 0), ("far", 0.35, 1.5, "anime", 1), ("left", 0.0, 0.42, "anime", 1), ("right", 0.0, 0.42, "angry", 1), ("up", 0.0, 0.42, "round", 1), ("down", 0.0, 0.42, "almond", 1)] {
                f.push(Photo { name: format!("eye_{r}-{b}-{n}"), src_file, choice: vec![("eye", o)], clock: 0.0, face: vec![], cam: (yaw, zoom, if n == "far" { 0.5 } else { z }), by_part: false, cel, body: &[] });
            }
        } }
        // 16. different sides and colors of each piece: pair_<recipe>-<body>-<camera>
        for (b, src_file, z) in [("m", "male", 0.80f32), ("f", "female", 0.815)] { for r in PAIRS.map(|x| x.0) { for (n, yaw, zoom, alt, t, cel) in [("face", 0.15f32, 0.5f32, z, 0.0f32, 1u8), ("body", 0.35, 1.6, 0.5, 0.0, 1), ("side", 1.3, 1.6, 0.5, 0.0, 1), ("walk", 0.35, 1.6, 0.5, 0.625, 1), ("handL", 1.0, 0.45, 0.34, 0.0, 1), ("handR", -1.0, 0.45, 0.34, 0.0, 1), ("no_cel", 0.35, 1.6, 0.5, 0.0, 0)] {
            f.push(Photo { name: format!("pair_{r}-{b}-{n}"), src_file, choice: vec![], clock: t, face: vec![], cam: (yaw, zoom, alt), by_part: false, cel, body: &[] });
        } } }
        // 17. iris drawing and pupil shape: iris_<recipe>-<body>-<camera>
        for (b, src_file, z) in [("m", "male", 0.80f32), ("f", "female", 0.815)] { for r in IRIS.map(|x| x.0) { for (n, yaw, zoom, cel) in [("near", 0.05f32, 0.40f32, 1u8), ("side", 0.9, 0.35, 1), ("far", 0.35, 1.6, 1), ("no_cel", 0.05, 0.40, 0)] {
            f.push(Photo { name: format!("iris_{r}-{b}-{n}"), src_file, choice: vec![], clock: 0.0, face: vec![], cam: (yaw, zoom, if n == "far" { 0.5 } else { z }), by_part: false, cel, body: &[] });
        } } }
        // 18. shadow in the piece's color and backdrops
        // soft parts: size, clothes on top, and the sway (spring: the animation really runs)
        for (shirt, l) in [("none", "bare"), ("tshirt", "tshirt"), ("tank_top", "tank"), ("long_sleeve", "long"), ("striped", "striped"), ("corset", "corset")] { for (z, v) in [("small", &[("breast", 0.75f32)][..]), ("normal", &[]), ("big", &[("breast", 1.4)])] { for (n, yaw) in [("front", 0.5f32), ("side", 1.4)] {
            f.push(Photo { name: format!("soft_{l}_{z}_{n}"), src_file: "female", choice: vec![("shirt", shirt), ("pants", "pants")], clock: 0.0, face: vec![], cam: (yaw, 0.75, 0.56), by_part: false, cel: 1, body: v }); } } }
        for (z, v) in [("off", &[("breast_motion", 0.0f32)][..]), ("normal", &[]), ("double", &[("breast_motion", 2.0)]), ("bigdouble", &[("breast", 1.4), ("breast_motion", 2.0)])] { for (n, what, t) in [("walk", "", 0.8f32), ("walk2", "", 1.05), ("turn", "_spin", 1.2), ("turn2", "_spin", 1.6)] {
            f.push(Photo { name: format!("softmove_{z}_{n}_spring{what}"), src_file: "female", choice: vec![("shirt", "tshirt"), ("pants", "pants")], clock: t, face: vec![], cam: (0.9, 0.75, 0.56), by_part: false, cel: 1, body: v }); } }
        for s in ["tank_top", "long_sleeve", "striped", "corset"] { for t in [0.9f32, 1.1, 1.2, 1.6] {
            f.push(Photo { name: format!("softmove_worst_{s}_{}_spring_spin", (t * 100.0) as u32), src_file: "female", choice: vec![("shirt", s), ("pants", "pants")], clock: t, face: vec![], cam: (0.5, 0.75, 0.56), by_part: false, cel: 1, body: &[("breast", 1.4), ("breast_motion", 2.0)] }); } }
        for (b, src_file) in [("m", "male"), ("f", "female")] { for p in PATTERNS { for (n, yaw, cel) in [("front", 0.3f32, 1u8), ("back", 2.8, 1), ("side", 1.57, 1), ("no_cel", 0.3, 0)] { f.push(Photo { name: format!("pattern_{}-{b}_{n}", p.0), src_file, choice: vec![], clock: 0.0, face: vec![], cam: (yaw, 1.25, 0.45), by_part: false, cel, body: &[] }); } } }
        for (b, src_file) in [("m", "male"), ("f", "female")] { for (n, yaw, zoom, alt, body) in [("front", 0.0f32, 1.8f32, 0.5f32, &[][..]), ("side", 1.3, 1.8, 0.5, &[]), ("high", 0.35, 2.4, 0.6, KINDS[2].1), ("child", 0.35, 1.8, 0.45, KINDS[1].1), ("dark", 0.35, 1.8, 0.5, &[]), ("near", 0.35, 0.7, 0.85, &[])] {
            f.push(Photo { name: format!("ruler_{n}_{b}"), src_file, choice: vec![("shirt", "tshirt"), ("pants", "pants"), ("footwear", "shoe"), ("hair-base", "normal"), ("hair-front", "normal")], clock: 0.0, face: vec![], cam: (yaw, zoom, alt), by_part: false, cel: 1, body }); } }
        for n in SHADOWS { for k in [1u8, 3] { f.push(Photo { name: format!("shadow_{}_{k}", n.0), src_file: eu, choice: vec![], clock: 0.0, face: vec![], cam: (0.6, 1.25, 0.5), by_part: false, cel: k, body: &[] }); } }
        for i in 0..backdrop::preset_list().len() + backdrop::images().len() { f.push(Photo { name: format!("backdrop_{i}"), src_file: eu, choice: vec![], clock: 0.0, face: vec![], cam: (0.35, 1.25, 0.5), by_part: false, cel: 1, body: &[] }); }
        // 19. imported pieces (the examples): on both bodies, idle, walking and with other measures
        for (src_file, b) in [(eu, "m"), ("female", "f")] {
            for (n, cam) in [("front", (0.35, 1.45, 0.52)), ("side", (1.5, 1.45, 0.52)), ("back", (2.7, 1.45, 0.52)), ("face", (0.45, 0.6, 0.85))] { for k in [0u8, 1] { f.push(Photo { name: format!("import_{b}_{n}_{k}"), src_file, choice: vec![], clock: 0.0, face: vec![], cam, by_part: false, cel: k, body: &[] }); } }
            for (n, cam) in [("front", (0.35, 1.45, 0.52)), ("back", (2.7, 1.45, 0.52))] { f.push(Photo { name: format!("import_{b}_walk_{n}"), src_file, choice: vec![], clock: 0.625, face: vec![], cam, by_part: false, cel: 1, body: &[] }); }
            for (n, t) in [("walk", 0.8f32), ("spin_1", 1.2), ("spin_2", 1.5)] { for (l, cam) in [("front", (0.35f32, 1.45f32, 0.52f32)), ("back", (2.6, 1.45, 0.52))] { f.push(Photo { name: format!("import_{b}_spring_{n}_{l}"), src_file, choice: vec![], clock: t, face: vec![], cam, by_part: false, cel: 1, body: &[] }); } }
            for (n, c) in KINDS { if src_file == eu || n != "child" { f.push(Photo { name: format!("import_{b}_kind_{n}"), src_file, choice: vec![], clock: 0.0, face: vec![], cam: (0.6, 1.7, 0.52), by_part: false, cel: 1, body: c }); } }
        }
        // 5. shape key after swapping the piece
        for k in [0u8, 1] { for (o, b) in [("angry", "smile"), ("round", "open_O"), ("anime", "neutral")] { for v in [0.0f32, 1.0] {
            f.push(Photo { name: format!("swap_face_{k}_{o}_{}", v as u8), src_file: eu, choice: vec![("eye", o), ("mouth", b)], clock: 0.0, face: vec![("blink_L", v), ("blink_R", v), ("mouth_I", v)], cam: (0.25, 0.55, 0.78), by_part: false, cel: k, body: &[] });
        } } }
        if let Ok(p) = std::env::var("ONLY") { f.retain(|x| x.name.starts_with(&p)); } // ONLY=cel: just one group of photos
        Self { dir, photos: f, i: 0, wait: 0, requested: false, target: None }
    }
}
fn open_test(mut c: Commands, srv: Res<AssetServer>, mut graphs: ResMut<Assets<AnimationGraph>>, mut imgs: ResMut<Assets<Image>>, loose_res: Res<Standalones>, mut r: ResMut<Script>) {
    for (a, _) in BODIES.iter() { per_puppet(&mut c, &srv, &mut graphs, &loose_res, a); }
    let mut im = Image::new_target_texture(700, 700, TextureFormat::Rgba8UnormSrgb, None);
    im.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let h = imgs.add(im); r.target = Some(h.clone());
    c.spawn((Camera3d::default(), RenderTarget::Image(h.into()), Tonemapping::None, Gaze, Transform::default()));
}
fn run_test(mut c: Commands, mut r: ResMut<Script>, mut est: ResMut<State>, mut med: ResMut<Measures>, bones: Query<(Entity, &Name, &GlobalTransform)>, parents: Query<&ChildOf>, puppets: Query<&Puppet>, ready: Query<&Bones>, shots: Query<&Screenshot>, mut sair: MessageWriter<AppExit>, mut t0: Local<u32>, (loose_res, loose_set): (Res<Standalones>, Query<&Standalone>)) {
    *t0 += 1;
    if *t0 > 60000 { println!("TEST RAN OUT OF TIME at photo {}", r.i); sair.write(AppExit::error()); return }
    if ready.iter().count() < BODIES.len() { return }
    if r.i >= r.photos.len() {
        if shots.iter().count() == 0 { println!("TEST END {} photos", r.photos.len()); sair.write(AppExit::Success); }
        return;
    }
    let (i, name) = (r.i, r.dir.join(format!("{}.png", r.photos[r.i].name)));
    let f = &r.photos[i];
    est.fixed_time = Some(f.clock); est.by_part = f.by_part; est.cel = Cel { on: f.cel > 0, outline: if f.cel == 2 { 0.0 } else { 2.5 }, three: f.cel == 3, ..default() }; let (yaw, zoom, height) = f.cam; est.view = CamView { yaw, zoom: zoom * 1.0064f32.sqrt(), target: Vec3::new(0.0, height, 0.0), ..default() };
    if f.name.starts_with("opening_") { est.view.tilt = if f.name.contains("_top") { 1.0 } else { -0.9 } }
    est.cut_away = std::env::var("WITHOUT_CUT").is_err();
    // spring_ photos: the animation really runs until the requested moment
    let spring = f.name.starts_with("spring_") || f.name.contains("_spring"); est.step = spring.then_some(1.0 / 60.0); est.spin = f.name.contains("_spin");
    if spring { est.fixed_time = Some((f.clock - (70.0 - r.wait as f32).max(0.0) / 60.0).max(0.0)) }
    med.set_measures(f.body); est.skin = SKIN; let cat = med.cat.clone(); est.parts = cat.factory(); let est = &mut *est;
    est.ruler = f.name.starts_with("ruler_");
    for p in &cat.parts { if p.clothing { cat.wear(&mut est.parts, &p.base, "none") } }
    for (b, v) in &f.choice { cat.wear(&mut est.parts, b, v) }
    let look: &[&str] = f.name.strip_prefix("clothing_").or(f.name.strip_prefix("spring_")).or(f.name.strip_prefix("opening_")).map(|x| LOOKS[x[..1].parse::<usize>().unwrap()]).unwrap_or(&[]);
    for y in look { let (b, v) = y.split_once('/').unwrap(); cat.wear(&mut est.parts, b, v) }
    if let Some(x) = f.name.strip_prefix("hair_") {
        for y in LOOKS[0] { let (b, v) = y.split_once('/').unwrap(); cat.wear(&mut est.parts, b, v) }
        let n = x.split('_').next().unwrap();
        let blend = BLENDS.iter().find(|m| m.0 == n).map(|m| ["base", "front", "sides", "back"].iter().zip(m.1).map(|(p, v)| (format!("hair-{p}"), v.to_string())).collect());
        for (b, v) in blend.unwrap_or_else(|| med.hairstyles[n].clone()) { cat.wear(&mut est.parts, &b, &v) }
    }
    let from_sheet = f.name.strip_prefix("sheet_").map(str::to_string);
    est.face = f.face.iter().map(|x| (x.0.to_string(), x.1)).collect();
    if let Some(x) = f.name.strip_prefix("expr_") { let p: Vec<&str> = x.split('-').collect(); est.face = med.expressions.presets[p[0]].clone(); cat.wear(&mut est.parts, "eyebrow", p[1]); if let Ok(i) = std::env::var("FACE_PHOTO") && let Some((o, m)) = i.split_once(',') { cat.wear(&mut est.parts, "eye", o); cat.wear(&mut est.parts, "mouth", m) } if let Ok(i) = std::env::var("IRIS_PHOTO") { for s in ["eye_L", "eye_R"] { let d = cat.fields(&est.parts, s).into_iter().find(|d| d.id == "iris.image").cloned().unwrap(); let v = FieldValue::Choice(d.options.iter().position(|o| *o == i).unwrap()); est.parts.get_mut(s).unwrap().by(&d, v) } } if x.ends_with("speech") { est.face.insert("mouth_A".into(), 1.0); } if x.ends_with("blinks") { for k in ["blink_L", "blink_R"] { est.face.insert(k.into(), 0.6); } } }
    if let Some((_, x)) = f.name.rsplit_once("_f") && let Ok(n) = x.parse::<f32>() { for (s, u) in est.parts.iter_mut() { if s.starts_with("hair-") { u.values.insert("motion".into(), FieldValue::Number(n / 100.0)); } } }
    if let Some(x) = f.name.strip_prefix("eye_") { // eye_<recipe>-...: properties and gaze
        let j: serde_json::Value = match x.split('-').next().unwrap() {
            "amber" => serde_json::json!({"eye": {"iris": {"top": "#5A2106", "bottom": "#FFB020", "light": "#FFF0A0", "rim": "#2A0E04"}, "pupil": {"color": "#200A04"}}}),
            "fire" => serde_json::json!({"eye": {"iris": {"top": "#7A0A05", "bottom": "#FF5A10", "light": "#FFC850", "incandescence": 1.0}}}),
            "ice" => serde_json::json!({"eye": {"iris": {"top": "#0B2E7A", "bottom": "#40C8FF", "light": "#C8F6FF", "incandescence": 0.5}}}),
            "pink" => serde_json::json!({"eye": {"iris": {"top": "#5A1A7A", "bottom": "#E77BEF", "light": "#FFD0FF"}}, "eyebrow": {"border": "#000000"}}),
            "demon" => serde_json::json!({"eye": {"iris": {"top": "#8A0000", "bottom": "#FF2020", "light": "#FF9060", "incandescence": 0.8}, "white": {"color": "#181018", "shadow": "#0A060A"}}}), _ => serde_json::json!({}) };
        let mut j = j; if !j["eye"].is_object() { j["eye"] = serde_json::json!({}) } j["eye"]["piece"] = f.choice[0].1.into();
        if j["eyebrow"].is_object() { j["eyebrow"]["piece"] = "thick".into(); j["eyebrow"]["color"] = "#E77BEF".into() } else { j["eyebrow"] = serde_json::json!({"piece": "normal"}) }
        for p in &cat.parts { if p.clothing && p.base != "eyebrow" { j[&p.base] = serde_json::json!({"piece": "none"}) } }
        let mut a = vec![]; est.parts = parts::read_in(&cat, Some(&j), &mut a); assert!(a.is_empty(), "{a:?}");
        if x.starts_with("pink") { for s in ["eyebrow_L", "eyebrow_R"] { est.parts.get_mut(s).unwrap().values.insert("color".into(), FieldValue::Color([0.80, 0.20, 0.86])); } }
        for k in ["left", "right", "up", "down"] { if x.ends_with(k) { est.face.insert(format!("gaze_{k}"), 1.0); } }
    }
    if let Some(x) = f.name.strip_prefix("pair_").or(f.name.strip_prefix("iris_")).or(f.name.strip_prefix("pattern_")) { let r = x.split('-').next().unwrap(); let mut a = vec![]; est.parts = parts::read_in(&cat, Some(&serde_json::from_str(PAIRS.iter().chain(&IRIS).chain(&PATTERNS).find(|p| p.0 == r).unwrap().1).unwrap()), &mut a); assert!(a.is_empty(), "{a:?}") }
    est.cel.own = std::env::var("SHADOW_SINGLE").is_err(); est.cel.own_line = std::env::var("LINE_SINGLE").is_err(); est.backdrop = if f.name.starts_with("ruler_dark") { backdrop::Backdrop { top: [0.02; 3], bottom: [0.01; 3], picture: None } } else { default() };
    if f.name.starts_with("import_") { est.parts = cat.factory(); let l = std::env::var("PIECES_PHOTO").unwrap_or("hat/straw,glasses/round,back/backpack,shirt/striped,nose/pig,ear/cat".into()); for (b, v) in l.split(',').filter_map(|x| x.split_once('/')) { assert!(cat.part(b).is_some_and(|p| p.has(v)), "{b}/{v}"); cat.wear(&mut est.parts, b, v) } }
    if let Some(x) = f.name.strip_prefix("shadow_") { let s = SHADOWS.iter().find(|s| x.starts_with(s.0)).unwrap(); let c = LinearRgba::from(Srgba::hex(s.1).unwrap()); est.skin = [c.red, c.green, c.blue]; let mut a = vec![]; est.parts = parts::read_in(&cat, Some(&serde_json::from_str(s.2).unwrap()), &mut a); assert!(a.is_empty(), "{a:?}") }
    if let Some(i) = f.name.strip_prefix("backdrop_").and_then(|x| x.parse::<usize>().ok()) { let p = backdrop::preset_list(); est.parts = cat.factory(); est.backdrop = if i < p.len() { p[i].1.clone() } else { backdrop::Backdrop { picture: Some(backdrop::images()[i - p.len()].clone()), ..default() } } }
    est.body = f.src_file.into();
    if let Some(n) = from_sheet {
        let txt = frand::read(&sheet::file(&n), character::SHEET).and_then(|d| String::from_utf8(d).ok()).unwrap_or_default(); let message = sheet::read_in(&txt, est, &mut med);
        let equal = sheet::write_out(est, &med) == txt;
        if r.wait == 0 { println!("SHEET {n} {message:?} bevy writes the same as the file: {equal}"); }
    }
    if loose_res.missing(&est.parts, &loose_set) { r.wait = 0; return }
    r.wait += 1;
    let min = if i == 0 { 150 } else if est.step.is_some() { 72 } else { 8 };
    if !r.requested && r.wait > min && (r.photos[i].name.starts_with("body_") && r.photos[i].src_file == "male" || ["fem_body_", "spring_", "clothing_1", "hair_"].iter().any(|x| r.photos[i].name.starts_with(x))) {
        // matrix of each bone, to compare with Blender
        for (e, n, g) in &bones {
            if !(n.starts_with("mixamorig") || n.starts_with("spring_")) || !parents.iter_ancestors(e).any(|a| puppets.get(a).is_ok_and(|b| b.0 == r.photos[i].src_file)) { continue }
            let m: Vec<String> = g.to_matrix().to_cols_array().iter().map(|x| format!("{x:.6}")).collect();
            println!("BONE {} {n} {}", r.photos[i].name, m.join(" "));
        }
    }
    if !r.requested && r.wait > min {
        c.spawn(Screenshot::image(r.target.clone().unwrap())).observe(save_to_disk(name)); r.requested = true;
    } else if r.requested && shots.iter().count() == 0 { r.i += 1; r.wait = 0; r.requested = false; }
}

// ---------- measure performance: --bench [how many puppets] ----------
#[derive(Resource)] struct Gauge { n: usize, frames: usize, times: Vec<f32>, before: std::time::Instant }
fn open_bench(mut c: Commands, srv: Res<AssetServer>, mut graphs: ResMut<Assets<AnimationGraph>>, mut imgs: ResMut<Assets<Image>>, m: Res<Gauge>, loose_res: Res<Standalones>, mut est: ResMut<State>) {
    for _ in 0..m.n { per_puppet(&mut c, &srv, &mut graphs, &loose_res, BODIES[0].0); }
    est.walk = true; est.view.zoom = 3.0;
    let mut im = Image::new_target_texture(1280, 720, TextureFormat::Rgba8UnormSrgb, None); im.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    c.spawn((Camera3d::default(), RenderTarget::Image(imgs.add(im).into()), Tonemapping::None, Gaze, Transform::default()));
}
fn run_bench(mut m: ResMut<Gauge>, mut est: ResMut<State>, mut q: Query<(&Puppet, &mut Transform)>, preset_list: Query<(), With<spring::Cloths>>, meshes: Res<Assets<Mesh>>, ent: Query<Entity>, vis: Query<(&Mesh3d, &ViewVisibility)>, mut sair: MessageWriter<AppExit>) {
    if preset_list.iter().count() < q.iter().count() || q.is_empty() { m.before = std::time::Instant::now(); return }
    let n = m.n; let mut i = 0;
    for (b, mut t) in &mut q { if b.0 == est.body { t.translation = Vec3::new((i % 10) as f32 * 0.5 - 2.25, 0.0, -((i / 10) as f32) * 0.6); i += 1 } }
    let look = std::env::var("CLOTHING").unwrap_or_default();
    for (b, x) in est.parts.iter_mut() { if let Some(v) = look.split(',').find_map(|y| y.split_once('/').filter(|z| z.0 == b)) { x.piece = v.1.into() } }
    let dt = m.before.elapsed().as_secs_f32() * 1000.0; m.before = std::time::Instant::now(); m.frames += 1;
    if m.frames > 200 { m.times.push(dt) }
    if m.times.len() >= 600 {
        let mut t = m.times.clone(); t.sort_by(f32::total_cmp);
        let (mut tri, mut des) = (0usize, 0usize);
        for (h, v) in &vis { if v.get() { des += 1; tri += meshes.get(&h.0).and_then(|x| x.indices()).map_or(0, |x| x.len() / 3) } }
        println!("BENCH puppets={n} frame_ms median={:.2} p95={:.2} | draws={des} triangles={tri} entities={} meshes={}", t[t.len() / 2], t[t.len() * 95 / 100], ent.iter().count(), meshes.len());
        sair.write(AppExit::Success);
    }
}

// ---------- --swaps: changes body several times and checks that nothing is left behind ----------
fn open_headless(mut c: Commands, mut imgs: ResMut<Assets<Image>>, mut est: ResMut<State>) {
    let im = Image::new_target_texture(400, 400, TextureFormat::Rgba8UnormSrgb, None); est.walk = true;
    c.spawn((Camera3d::default(), RenderTarget::Image(imgs.add(im).into()), Tonemapping::None, Gaze, Transform::default()));
}
fn run_swaps(mut n: Local<(usize, usize)>, mut est: ResMut<State>, med: Res<Measures>, q: Query<(&Puppet, Has<Full>)>, ent: Query<Entity>, meshes: Res<Assets<Mesh>>, mats: Res<Assets<StandardMaterial>>, toons: Res<Assets<Toon>>, cs: Res<Colors>, vis: Query<&ViewVisibility, With<Mesh3d>>, mut sair: MessageWriter<AppExit>) {
    let ok = q.iter().count() == 1 && q.iter().all(|x| x.1 && x.0.0 == est.body);
    if !ok { n.1 = 0; return }
    n.1 += 1; if n.1 < 60 { return }
    n.1 = 0;
    let color = cs.0.iter().filter(|(k, _)| k.ends_with("|part_torso")).filter_map(|(_, x)| mats.get(&x.normal)).map(|m| m.base_color.to_linear().red).collect::<Vec<_>>();
    println!("SWAP {} {} entities={} meshes={} materials={} toons={} visible={} color={color:?}", n.0, est.body, ent.iter().count(), meshes.len(), mats.len(), toons.len(), vis.iter().filter(|v| v.get()).count());
    n.0 += 1; if n.0 == 12 { sair.write(AppExit::Success); return }
    est.parts = med.cat.factory(); if n.0 % 3 == 1 { est.parts.get_mut("pants").unwrap().piece = "skirt".into() } if n.0 % 4 > 1 { for (b, v) in [("hat", "straw"), ("back", "cape"), ("shirt", "tshirt")] { est.parts.get_mut(b).unwrap().piece = v.into() } } else if n.0 % 2 == 1 { est.parts.get_mut("shirt").unwrap().piece = "tank_top".into() }
    est.skin = [0.1 + 0.05 * n.0 as f32, 0.4, 0.3]; est.body = if est.body == "male" { "female".into() } else { "male".into() };
}
