//! Windowless check: takes photos of every body of every base and exits.
//!  cargo run --offline -- --test /tmp/photos        (ONLY=face takes only the ones starting with "face")
//! Names: <view>_<base>_<body>[_<what>].png
use crate::{base::Bases, camera::{CamView, Gaze}, Puppet, State};
use bevy::{app::AppExit, camera::RenderTarget, core_pipeline::tonemapping::Tonemapping, prelude::*,
    render::{render_resource::{TextureFormat, TextureUsages}, view::screenshot::{save_to_disk, Screenshot}}};
use std::path::PathBuf;

struct Photo { name: String, base: usize, body: String, cam: CamView, regions: bool, cel: bool, animation: Option<(String, f32)>, hidden: Vec<String> }
#[derive(Resource)]
pub struct Script { dir: PathBuf, photos: Vec<Photo>, i: usize, wait: u32, requested: bool, target: Option<Handle<Image>> }
impl Script {
    pub fn new(dir: PathBuf, bases: &Bases) -> Self {
        std::fs::create_dir_all(&dir).unwrap();
        let mut f = vec![];
        let cam = |yaw: f32, zoom: f32, h: f32| CamView { yaw, zoom, target: Vec3::new(0.0, h, 0.0), ..default() };
        for (bi, b) in bases.0.iter().enumerate() { for body in &b.bodies {
            let mut add = |name: &str, cam: CamView, regions: bool, cel: bool, animation: Option<(String, f32)>, hidden: Vec<String>| f.push(Photo { name: format!("{name}_{}_{}", b.id, body.id), base: bi, body: body.id.clone(), cam, regions, cel, animation, hidden });
            for (n, yaw) in [("front", 0.0f32), ("back", std::f32::consts::PI), ("side", 1.571), ("three_quarter", 0.7)] { add(&format!("regions_{n}"), cam(yaw, 1.75, 0.5), true, true, None, vec![]) }
            add("face_regions", cam(0.3, 0.45, 0.87), true, true, None, vec![]);
            add("face_skin", cam(0.3, 0.45, 0.87), false, true, None, vec![]);
            add("hand_regions", CamView { yaw: 0.9, zoom: 0.35, target: Vec3::new(0.25, 0.53, 0.0), ..default() }, true, true, None, vec![]);
            add("skin_front", cam(0.35, 1.75, 0.5), false, true, None, vec![]);
            add("skin_flat", cam(0.35, 1.75, 0.5), false, false, None, vec![]);
            add("hidden", cam(0.35, 1.75, 0.5), true, true, None, ["chest", "belly", "upper_arm_L", "eye_L", "eye_R"].map(String::from).into());
            for a in &body.animations { add(&format!("anim_{a}"), cam(0.35, 1.75, 0.5), true, true, Some((a.clone(), 1.5)), vec![]) }
        } }
        if let Ok(p) = std::env::var("ONLY") { f.retain(|x| x.name.starts_with(&p)); }
        Self { dir, photos: f, i: 0, wait: 0, requested: false, target: None }
    }
}
pub fn opens(mut c: Commands, mut imgs: ResMut<Assets<Image>>, mut r: ResMut<Script>) {
    let mut im = Image::new_target_texture(700, 700, TextureFormat::Rgba8UnormSrgb, None);
    im.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let h = imgs.add(im); r.target = Some(h.clone());
    c.spawn((Camera3d::default(), RenderTarget::Image(h.into()), Tonemapping::None, Gaze, Transform::default()));
}
pub fn runs(mut c: Commands, mut r: ResMut<Script>, mut est: ResMut<State>, bases: Res<Bases>, puppets: Query<&Puppet>, shots: Query<&Screenshot>, mut out: MessageWriter<AppExit>, mut clock: Local<u32>) {
    *clock += 1;
    if *clock > 60000 { println!("TEST RAN OUT OF TIME at photo {}", r.i); out.write(AppExit::error()); return }
    if r.i >= r.photos.len() { if shots.iter().count() == 0 { println!("TEST END {} photos", r.photos.len()); out.write(AppExit::Success); } return }
    let (i, file) = (r.i, r.dir.join(format!("{}.png", r.photos[r.i].name)));
    let f = &r.photos[i];
    est.base = f.base; est.body = f.body.clone(); est.view = f.cam; est.regions = f.regions; est.cel.on = f.cel;
    est.animation = f.animation.as_ref().map(|a| a.0.clone()); est.fixed_time = f.animation.as_ref().map(|a| a.1);
    let hidden: std::collections::BTreeSet<String> = f.hidden.iter().flat_map(|h| { let b = &bases.0[f.base]; if b.regions.contains_key(h) { vec![h.clone()] } else { vec![] } }).collect();
    if est.hidden != hidden { est.hidden = hidden }
    // only the asked body, loaded and alone on the stage
    let base = &bases.0[f.base].id;
    if !(puppets.iter().count() == 1 && puppets.iter().all(|p| p.ready && &p.base == base && p.body == f.body)) { r.wait = 0; return }
    r.wait += 1;
    let min = if i == 0 { 90 } else { 10 };
    if !r.requested && r.wait > min { c.spawn(Screenshot::image(r.target.clone().unwrap())).observe(save_to_disk(file)); r.requested = true; }
    else if r.requested && shots.iter().count() == 0 { r.i += 1; r.wait = 0; r.requested = false; }
}
