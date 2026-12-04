//! Character creator. Every base, body and (later) item comes from .frand files (frand.rs); the panel is built from each
//! base's base.json (base.rs), so a new body, region or slot shows up by itself.
//!  cargo run --offline                  window with the panel
//!  cargo run --offline -- --test DIR    no window: takes the check photos into DIR and exits (ONLY=prefix takes some)
mod base; mod camera; mod cel; mod frand; mod lang; mod panel; mod photos;
use bevy::{
    app::ScheduleRunnerPlugin, camera::visibility::NoFrustumCulling, core_pipeline::tonemapping::Tonemapping, gltf::{Gltf, GltfMaterialName},
    mesh::skinning::SkinnedMesh, prelude::*, window::ExitCondition, winit::WinitPlugin, world_serialization::WorldInstanceReady,
};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use base::Bases;
use camera::{CamView, Gaze};
use cel::{Outline, Toon};
use std::{collections::{BTreeMap, BTreeSet}, path::PathBuf, time::Duration};

pub fn assets() -> PathBuf { PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")) }

#[derive(Clone, PartialEq)]
pub struct Cel { pub on: bool, pub outline: f32, pub cut: f32, pub softness: f32, pub three: bool, pub border: f32, pub own: bool, pub strength: f32, pub shadow: [f32; 3], pub own_line: bool, pub line_light: f32, pub line: [f32; 3] } // own: the shadow comes from each region's color
impl Default for Cel { fn default() -> Self { Self { on: true, outline: 2.5, cut: 0.52, softness: 0.01, three: false, border: 0.35, own: true, strength: 1.0, shadow: [0.72, 0.42, 0.45], own_line: true, line_light: 0.22, line: [0.020, 0.006, 0.008] } } }

#[derive(Resource)]
pub struct State {
    pub base: usize, pub body: String,
    pub skin: [f32; 3],
    pub regions: bool,               // each region in its own color
    pub hover: Option<String>,       // region under the mouse in the panel: it lights up
    pub hidden: BTreeSet<String>,    // regions turned off in the panel
    pub cel: Cel, pub view: CamView,
    pub animation: Option<String>,
    pub fixed_time: Option<f32>,     // test only: frozen moment of the animation
}
impl State {
    pub fn new(bases: &Bases) -> Self {
        let b = &bases.0[0];
        Self { base: 0, body: b.bodies[0].id.clone(), skin: b.skin, regions: true, hover: None, hidden: default(), cel: default(), view: default(), animation: None, fixed_time: None }
    }
}

/// A body on the stage. `ready` when its file has loaded and its regions are known.
#[derive(Component)] pub struct Puppet { pub base: String, pub body: String, gltf: Handle<Gltf>, pub ready: bool }
/// Animation names of a puppet -> where they are in its graph.
#[derive(Component)] struct Clips(BTreeMap<String, AnimationNodeIndex>);
/// A chunk of skin that is one region; its normal and cel paint.
#[derive(Component)] struct Region { id: String, normal: Handle<StandardMaterial>, cel: Handle<Toon>, line: Handle<Outline> }
#[derive(Component)] struct Line(String);
#[derive(Component)] struct Rest(Transform);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let test = args.iter().position(|a| a == "--test").map(|i| PathBuf::from(args.get(i + 1).unwrap_or_else(|| { eprintln!("usage: --test <folder>"); std::process::exit(1) })));
    let bases = Bases::load();
    if bases.0.is_empty() { eprintln!("no base in {}: run blender/update.sh", frand::folder().display()); std::process::exit(1) }
    let mut app = App::new(); app.register_asset_source(frand::SOURCE, frand::source());
    let files = AssetPlugin { file_path: assets().to_string_lossy().into(), ..default() };
    if let Some(dir) = test {
        app.add_plugins(DefaultPlugins.set(files).set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() }).disable::<WinitPlugin>())
            .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_millis(8)))
            .insert_resource(photos::Script::new(dir, &bases))
            .add_systems(Startup, photos::opens).add_systems(Update, photos::runs.before(swap_body).before(animate));
    } else {
        app.add_plugins(DefaultPlugins.set(files).set(WindowPlugin { primary_window: Some(Window { title: "frand".into(), resolution: (1280, 800).into(), ..default() }), ..default() }))
            .add_plugins(EguiPlugin::default()).init_resource::<panel::Screen>()
            .add_systems(Startup, (open_window, panel::opens)).add_systems(EguiPrimaryContextPass, panel::panel)
            .add_systems(Update, camera::moves.before(place_camera));
    }
    app.add_plugins((MaterialPlugin::<Toon>::default(), MaterialPlugin::<Outline>::default()))
        .insert_resource(State::new(&bases)).insert_resource(bases)
        .insert_resource(ClearColor(Color::srgb(0.82, 0.84, 0.88)))
        .insert_resource(GlobalAmbientLight { brightness: 180.0, ..default() })
        .add_systems(Startup, light)
        .add_systems(Update, (swap_body, clips, animate, paint, place_camera))
        .run();
}

fn light(mut c: Commands) {
    // key, fill and back light: no side looks flat
    for (lux, from) in [(3800.0, Vec3::new(-1.5, 2.5, 3.0)), (1300.0, Vec3::new(3.0, 1.0, 1.5)), (2200.0, Vec3::new(0.8, 2.0, -3.0))] {
        c.spawn((DirectionalLight { illuminance: lux, shadow_maps_enabled: false, ..default() }, Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y)));
    }
}
fn open_window(mut c: Commands) {
    c.spawn((Camera3d::default(), Projection::Perspective(PerspectiveProjection { near: 0.02, ..default() }), Tonemapping::None, Gaze, Transform::default()));
}
fn place_camera(est: Res<State>, mut q: Query<&mut Transform, With<Gaze>>) { for mut t in &mut q { let p = est.view.place(); if *t != p { *t = p } } }

/// Keeps only the chosen body on the stage. The old one leaves when the new one is ready, so the screen does not flicker.
fn swap_body(mut c: Commands, est: Res<State>, bases: Res<Bases>, srv: Res<AssetServer>, mut q: Query<(Entity, &Puppet, &mut Visibility)>) {
    let Some(base) = bases.0.get(est.base) else { return }; let Some(body) = base.body(&est.body) else { return };
    let mine = |p: &Puppet| p.base == base.id && p.body == body.id;
    if !q.iter().any(|(_, p, _)| mine(p)) {
        let file = frand::body_model(&base.id, &body.id);
        c.spawn((Puppet { base: base.id.clone(), body: body.id.clone(), gltf: srv.load(file.clone()), ready: false }, WorldAssetRoot(srv.load(GltfAssetLabel::Scene(0).from_asset(file))), Visibility::Hidden)).observe(ready);
        return;
    }
    let arrived = q.iter().any(|(_, p, _)| mine(p) && p.ready);
    for (e, p, mut v) in &mut q {
        if mine(p) { let n = if p.ready { Visibility::Inherited } else { Visibility::Hidden }; if *v != n { *v = n } }
        else if arrived { c.entity(e).despawn() }
    }
}

/// The file loaded: each region gets its paints and an outline; the bones keep where they rest.
fn ready(
    ev: On<WorldInstanceReady>, mut c: Commands, mut puppets: Query<&mut Puppet>, children: Query<&Children>, names: Query<&Name>, tr: Query<&Transform>,
    mats: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>, &Mesh3d, &ChildOf, Option<&SkinnedMesh>)>,
    mut toons: ResMut<Assets<Toon>>, mut lines: ResMut<Assets<Outline>>,
) {
    let Ok(mut p) = puppets.get_mut(ev.entity) else { return };
    let (mut regions, mut bones) = (0, 0);
    for e in children.iter_descendants(ev.entity) {
        if let Ok((n, m, mesh, parent, skin)) = mats.get(e) && let Some(id) = n.0.strip_prefix("region_") {
            regions += 1;
            let cel = toons.add(Toon { color: LinearRgba::WHITE, shadow: LinearRgba::WHITE, light: Vec4::new(-1.5, 2.5, 3.0, 0.0), tweak: Vec4::ZERO, glow: Vec4::ZERO, palette: None, shadows: None });
            let line = lines.add(Outline { color: LinearRgba::BLACK, measure: Vec4::new(2.5, 0.006, 0.0, 0.0), texture: None });
            c.entity(e).insert(Region { id: id.to_string(), normal: m.0.clone(), cel: cel.clone(), line: line.clone() });
            let mut o = c.spawn((Line(id.to_string()), mesh.clone(), MeshMaterial3d(line), NoFrustumCulling, ChildOf(parent.0), Visibility::Hidden));
            if let Some(s) = skin { o.insert(s.clone()); }
        }
        if names.get(e).is_ok_and(|n| n.starts_with("mixamorig")) && let Ok(t) = tr.get(e) { bones += 1; c.entity(e).insert(Rest(*t)); }
    }
    p.ready = true;
    println!("READY {}/{} regions={regions} bones={bones}", p.base, p.body);
}

/// When the file's animations are known, the puppet gets a graph with all of them, by name.
fn clips(mut c: Commands, q: Query<(Entity, &Puppet), Without<Clips>>, gltfs: Res<Assets<Gltf>>, mut graphs: ResMut<Assets<AnimationGraph>>) {
    for (e, p) in &q {
        let Some(g) = gltfs.get(&p.gltf) else { continue };
        let mut named: Vec<(String, Handle<AnimationClip>)> = g.named_animations.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(); named.sort_by(|a, b| a.0.cmp(&b.0));
        let (graph, nodes) = AnimationGraph::from_clips(named.iter().map(|x| x.1.clone()));
        c.entity(e).insert((Clips(named.into_iter().map(|x| x.0).zip(nodes).collect()), AnimationGraphHandle(graphs.add(graph))));
    }
}
/// Plays the chosen animation; none = the body goes back to rest.
fn animate(
    mut c: Commands, est: Res<State>, puppets: Query<(Entity, &Clips, &AnimationGraphHandle, &Puppet)>, parents: Query<&ChildOf>,
    mut players: Query<(Entity, &mut AnimationPlayer, Option<&AnimationGraphHandle>)>, mut bones: Query<(&Rest, &mut Transform)>,
) {
    for (e, mut player, has) in &mut players {
        let Some((_, clips, graph, _)) = parents.iter_ancestors(e).find_map(|a| puppets.get(a).ok()) else { continue };
        if has.is_none() { c.entity(e).insert(graph.clone()); continue }
        match est.animation.as_ref().and_then(|a| clips.0.get(a)) {
            Some(&i) => {
                if let Some(t) = est.fixed_time { let a = player.play(i); a.seek_to(t); a.pause(); }
                else if !player.is_playing_animation(i) { player.stop_all(); player.play(i).repeat(); }
            }
            None => if player.playing_animations().next().is_some() { player.stop_all(); for (r, mut t) in &mut bones { *t = r.0 } },
        }
    }
}

/// Colors of each region: its own (to see what is what) or the skin; the one under the mouse lights up; hidden ones leave.
fn paint(
    mut c: Commands, est: Res<State>, bases: Res<Bases>, q: Query<(Entity, &Region, Has<MeshMaterial3d<Toon>>)>, mut lines_q: Query<(&Line, &mut Visibility)>,
    mut normals: ResMut<Assets<StandardMaterial>>, mut toons: ResMut<Assets<Toon>>, mut lines: ResMut<Assets<Outline>>, mut before: Local<Option<(bool, [f32; 3], Option<String>, BTreeSet<String>, bool, usize)>>,
    mut regions_vis: Query<&mut Visibility, (With<Region>, Without<Line>)>,
) {
    let Some(base) = bases.0.get(est.base) else { return };
    let now = (est.regions, est.skin, est.hover.clone(), est.hidden.clone(), est.cel.on, q.iter().count());
    // the cel switch swaps materials; that and the colors only run when something changed
    if before.as_ref() == Some(&now) { return } *before = Some(now);
    let k = &est.cel;
    for (e, r, cel_on) in &q {
        let own = base.regions.get(&r.id).map(|x| x.color).unwrap_or([1.0, 0.0, 1.0]);
        let mut col = if est.regions { own } else { est.skin };
        if est.hover.as_ref() == Some(&r.id) { col = if est.regions { col.map(|x| x * 0.35 + 0.65) } else { own } }
        let color = LinearRgba::rgb(col[0], col[1], col[2]);
        if let Some(mut m) = normals.get_mut(&r.normal) { m.base_color = color.into(); m.perceptual_roughness = 0.8; }
        if let Some(mut m) = toons.get_mut(&r.cel) { m.color = color; m.shadow = cel::shadow(color, k); m.tweak = Vec4::new(k.cut, k.softness, if k.three { 3.0 } else { 2.0 }, k.border); }
        if let Some(mut m) = lines.get_mut(&r.line) { m.color = cel::line(color, k); m.measure.x = k.outline; }
        if k.on && !cel_on { c.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(r.cel.clone())); }
        if !k.on && cel_on { c.entity(e).remove::<MeshMaterial3d<Toon>>().insert(MeshMaterial3d(r.normal.clone())); }
        if let Ok(mut v) = regions_vis.get_mut(e) { let n = if est.hidden.contains(&r.id) { Visibility::Hidden } else { Visibility::Inherited }; if *v != n { *v = n } }
    }
    for (l, mut v) in &mut lines_q { let n = if k.on && k.outline > 0.05 && !est.hidden.contains(&l.0) { Visibility::Inherited } else { Visibility::Hidden }; if *v != n { *v = n } }
}
