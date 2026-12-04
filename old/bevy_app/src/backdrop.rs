//! Scene backdrop: one color, a two-color gradient or an image from assets/backdrops. The ready-made options live in assets/backdrops.json.
use crate::State;
use bevy::{camera::visibility::NoFrustumCulling, prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};
use std::{fs, path::Path};

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Painting {
    #[uniform(0)] top: LinearRgba,
    #[uniform(0)] bottom: LinearRgba,
    #[uniform(0)] tweak: Vec4, // x = 1 if there is an image
    #[texture(1)] #[sampler(2)] picture: Option<Handle<Image>>,
}
impl Material for Painting {
    fn vertex_shader() -> ShaderRef { "shaders/backdrop.wesl".into() }
    fn fragment_shader() -> ShaderRef { "shaders/backdrop.wesl".into() }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }
}
#[derive(Clone, PartialEq, Debug)]
pub struct Backdrop { pub top: [f32; 3], pub bottom: [f32; 3], pub picture: Option<String> }
impl Default for Backdrop { fn default() -> Self { preset_list().remove(0).1 } }

fn color(v: &serde_json::Value) -> [f32; 3] { let c = LinearRgba::from(Srgba::hex(v.as_str().expect("backdrop color")).expect("backdrop color")); [c.red, c.green, c.blue] }
/// The factory backdrops. The first one is the default.
pub fn preset_list() -> Vec<(String, Backdrop)> {
    let j: Vec<serde_json::Value> = serde_json::from_str(include_str!("../assets/backdrops.json")).expect("backdrops.json");
    j.iter().map(|f| (f["name"].as_str().expect("backdrop name").to_string(), Backdrop { top: color(&f["top"]), bottom: color(&f["bottom"]), picture: None })).collect()
}
/// Images found in the folder, in order.
pub fn images() -> Vec<String> { listing(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/backdrops"))) }
fn listing(p: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(p).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.') && [".png", ".jpg", ".jpeg"].iter().any(|x| n.to_lowercase().ends_with(x))).collect();
    v.sort(); v
}
#[derive(Resource)] pub struct Screen(Handle<Painting>);
pub fn opens(mut c: Commands, mut mesh_list: ResMut<Assets<Mesh>>, mut ps: ResMut<Assets<Painting>>) {
    let h = ps.add(Painting { top: LinearRgba::WHITE, bottom: LinearRgba::WHITE, tweak: Vec4::ZERO, picture: None });
    c.spawn((Mesh3d(mesh_list.add(Rectangle::new(1.0, 1.0))), MeshMaterial3d(h.clone()), NoFrustumCulling, Transform::default()));
    c.insert_resource(Screen(h));
}
pub fn paint(est: Res<State>, screen: Res<Screen>, srv: Res<AssetServer>, mut ps: ResMut<Assets<Painting>>, mut clean: ResMut<ClearColor>, mut before: Local<Option<Backdrop>>) {
    if before.as_ref() == Some(&est.backdrop) { return }
    let f = est.backdrop.clone(); let l = |c: [f32; 3]| LinearRgba::rgb(c[0], c[1], c[2]);
    clean.0 = l(f.top).into(); // shows if the image does not open
    if let Some(mut p) = ps.get_mut(&screen.0) {
        p.top = l(f.top); p.bottom = l(f.bottom); p.tweak.x = f.picture.is_some() as u8 as f32;
        p.picture = f.picture.as_ref().map(|n| srv.load(format!("backdrops/{n}")));
    }
    *before = Some(f);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn factory_file_is_valid() { let p = preset_list(); assert!(p.len() > 3); assert_eq!(p[0].1, Backdrop::default()); let mut n: Vec<_> = p.iter().map(|x| &x.0).collect(); n.sort(); n.dedup(); assert_eq!(n.len(), p.len()); }
    #[test] fn only_images_and_empty_folder_does_not_break() { assert!(listing(Path::new("/not/exists")).is_empty()); assert!(images().iter().all(|n| n.contains('.') && !n.starts_with('.'))); }
}
