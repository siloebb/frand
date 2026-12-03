//! A ruler in centimeters beside the puppet. It measures what is on the screen, as it is right now: pose, measures, hair and hat. In the Piece tab, just the piece.
use crate::{lang::tr, trim::Part, Both, Gaze, Line, State};
use bevy::{camera::visibility::RenderLayers, mesh::{skinning::{SkinnedMesh, SkinnedMeshInverseBindposes}, VertexAttributeValues}, prelude::*};

/// The puppet is about 1 tall: 1 is 1 meter.
pub const CM: f32 = 100.0;
#[derive(Default, Reflect, GizmoConfigGroup)] pub struct Rule;
/// The box around what shows, and the top of the skin alone (no hair, no hat).
#[derive(Resource, Default, Clone, Copy, PartialEq, Debug)] pub struct Size { pub lo: Vec3, pub hi: Vec3, pub body: f32, pub known: bool }
impl Size {
    /// Height, width and depth, in centimeters.
    pub fn cm(&self) -> [f32; 3] { let d = (self.hi - self.lo) * CM; [d.y, d.x, d.z] }
}
pub fn prepare(mut g: ResMut<GizmoConfigStore>) { let (r, _) = g.config_mut::<Rule>(); r.line.width = 1.5; r.depth_bias = -1.0; }
/// Where each point of a mesh is, with the bones as they are.
fn points<'a>(m: &'a Mesh, joints: Option<&'a [Mat4]>, own: Mat4) -> Option<impl Iterator<Item = Vec3> + 'a> {
    let Some(VertexAttributeValues::Float32x3(ps)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { return None };
    let held = match (m.attribute(Mesh::ATTRIBUTE_JOINT_INDEX), m.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)) { (Some(VertexAttributeValues::Uint16x4(j)), Some(VertexAttributeValues::Float32x4(w))) => joints.map(|x| (x, j, w)), _ => None };
    Some(ps.iter().enumerate().map(move |(i, p)| { let p = Vec3::from(*p); match held { None => own.transform_point3(p), Some((x, j, w)) => {
        let (mut s, mut t) = (Vec3::ZERO, 0.0); for k in 0..4 { if w[i][k] > 0.0 && let Some(m) = x.get(j[i][k] as usize) { s += m.transform_point3(p) * w[i][k]; t += w[i][k] } } if t > 0.0 { s / t } else { own.transform_point3(p) }
    } } }))
}
type Shown<'a> = (&'a Mesh3d, Option<&'a SkinnedMesh>, &'a GlobalTransform, Has<Part>, &'a InheritedVisibility, Option<&'a RenderLayers>);
/// Four times a second is enough to read, and costs little.
pub fn measure(est: Res<State>, time: Res<Time>, mut wait: Local<f32>, mut size: ResMut<Size>, q: Query<Shown, (With<Both>, Without<Line>)>, meshes: Res<Assets<Mesh>>, poses: Res<Assets<SkinnedMeshInverseBindposes>>, place: Query<&GlobalTransform>) {
    if !(est.ruler || est.stats) { size.known = false; *wait = 0.0; return } *wait -= time.delta_secs(); if *wait > 0.0 && size.known && est.fixed_time.is_none() { return } *wait = 0.25;
    let (mut lo, mut hi, mut body) = (Vec3::MAX, Vec3::MIN, f32::MIN);
    for (m, skin, g, is_body, seen, layer) in &q {
        // skin under the clothes is hidden, but it is still the body
        if (!seen.get() && !is_body) || layer.is_some_and(|l| !l.intersects(&RenderLayers::default())) { continue } let Some(mesh) = meshes.get(&m.0) else { continue };
        let joints = skin.and_then(|s| poses.get(&s.inverse_bindposes).map(|b| s.joints.iter().zip(b.iter()).map(|(e, b)| place.get(*e).map_or(Mat4::IDENTITY, |x| x.to_matrix()) * *b).collect::<Vec<_>>()));
        let Some(ps) = points(mesh, joints.as_deref(), g.to_matrix()) else { continue };
        if is_body && !seen.get() { continue } for p in ps { lo = lo.min(p); hi = hi.max(p); if is_body { body = body.max(p.y) } }
    }
    let now = if hi.x > lo.x { Size { lo, hi, body: if body > f32::MIN { body } else { 0.0 }, known: true } } else { Size::default() }; if *size != now { *size = now }
}
/// A mark's length, and whether its number is written: each 10; from close, each 5 or 1.
fn mark(cm: i32, each: i32) -> (f32, bool) { (if cm % 10 == 0 { 0.030 } else if cm % 5 == 0 { 0.020 } else { 0.011 }, cm % each == 0) }
pub fn draw(est: Res<State>, size: Res<Size>, cams: Query<(&GlobalTransform, &Camera), With<Gaze>>, mut g: Gizmos<Rule>) {
    let Some((cam, lens)) = cams.iter().next().filter(|_| est.ruler && size.known) else { return };
    let s = *size; let (yaw, f) = (est.view.yaw, &est.backdrop); let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin()); let turn = cam.to_scale_rotation_translation().1;
    let light = f.top.iter().chain(&f.bottom).sum::<f32>() / 6.0 > 0.18; let (ink, strong) = if light { (Color::srgb(0.12, 0.13, 0.18), Color::srgb(0.75, 0.10, 0.15)) } else { (Color::srgb(0.92, 0.93, 0.96), Color::srgb(1.0, 0.65, 0.25)) };
    let mid = (s.lo + s.hi) / 2.0; let half = (s.hi - s.lo) / 2.0; let wide = right.x.abs() * half.x + right.z.abs() * half.z; let letters = 0.018 * (est.view.zoom / 1.6).clamp(0.25, 1.5);
    let each = if est.view.zoom < 0.35 { 1 } else if est.view.zoom < 1.0 { 5 } else { 10 }; let scale = (est.view.zoom / 1.6).clamp(0.15, 1.0);
    // from close, the ruler comes along to stay on the screen
    let side = est.view.zoom * (std::f32::consts::FRAC_PI_8).tan() * lens.logical_viewport_size().map_or(1.0, |v| v.x / v.y.max(1.0)); let eye = (est.view.target - Vec3::new(mid.x, 0.0, mid.z)).dot(right);
    let at = |u: f32, y: f32| Vec3::new(mid.x, 0.0, mid.z) + right * u + Vec3::Y * y; let text = |g: &mut Gizmos<Rule>, p: Vec3, t: &str, anchor: Vec2, c: Color| g.text(Isometry3d::new(p, turn), t, letters, anchor, c);
    // standing up: the height from the floor, from the bottom of what shows to 10 cm above it
    let x = (-(wide + 0.05)).max(eye - side * 0.84); let end = (wide + 0.04).min(eye + side * 0.55); let (a, z) = (((s.lo.y * 10.0 + 0.05).floor() as i32 * 10).max(0), (s.hi.y * 10.0 + 0.02).ceil() as i32 * 10); g.line(at(x, a as f32 / CM), at(x, z as f32 / CM), ink);
    for cm in a..=z { let (l, big) = mark(cm, each); let l = l * scale; let y = cm as f32 / CM; g.line(at(x, y), at(x - l, y), ink); if big { text(&mut g, at(x - l - 0.008 * scale, y), &cm.to_string(), Vec2::new(0.5, 0.0), ink) } }
    // lying on the floor: from side to side
    let low = a as f32 / CM - 0.03; let n = (wide * CM / 10.0).ceil() as i32 * 10; g.line(at(-n as f32 / CM, low), at(n as f32 / CM, low), ink);
    for cm in -n..=n { let (l, big) = mark(cm, each.max(5)); let u = cm as f32 / CM; g.line(at(u, low), at(u, low - l), ink); if big { text(&mut g, at(u, low - l - 0.006), &cm.abs().to_string(), Vec2::new(0.0, 0.5), ink) } }
    // the answer: how tall, and how tall without hair and hat
    let mut tops = vec![(s.hi.y, "total")]; if s.body > 0.0 { if s.hi.y - s.body > 0.005 { tops.push((s.body, "body")) } else { tops[0].1 = "body" } } else { tops[0].1 = "top"; tops.push((s.lo.y, "bottom")) }
    let close = tops.len() > 1 && tops[0].0 - tops[1].0 < letters * 1.8; // the two texts would overlap: one goes up, the other down
    for (k, (y, n)) in tops.into_iter().enumerate() { g.line(at(x, y), at(end, y), strong); let away = if close { letters * if k == 0 { 0.7 } else { -0.9 } } else { 0.0 }; text(&mut g, at(end + 0.01, y + away), &format!("{:.1} cm {}", y * CM, plain(&tr(n))), Vec2::new(-0.5, 0.0), strong) }
}
/// The scene's letters have no accents.
fn plain(t: &str) -> String { t.chars().map(|c| match c { 'á' | 'à' | 'â' | 'ã' => 'a', 'é' | 'ê' => 'e', 'í' => 'i', 'ó' | 'ô' | 'õ' => 'o', 'ú' => 'u', 'ç' => 'c', c => c }).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology};
    #[test] fn size_in_centimeters() { let s = Size { lo: Vec3::new(-0.2, 0.0, -0.1), hi: Vec3::new(0.3, 1.05, 0.1), body: 1.0, known: true }; for (a, b) in s.cm().iter().zip([105.0, 50.0, 20.0]) { assert!((a - b).abs() < 0.01, "{a} {b}") } }
    #[test] fn marks() { assert!(mark(0, 10).1 && mark(120, 10).1 && !mark(5, 10).1 && mark(5, 5).1 && mark(10, 10).0 > mark(5, 10).0 && mark(5, 10).0 > mark(1, 10).0); }
    #[test] fn points_follow_the_bones() {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()); m.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32, 1.0, 0.0], [0.0, 0.0, 0.0]]);
        let up = Mat4::from_translation(Vec3::Y); assert_eq!(points(&m, None, up).unwrap().collect::<Vec<_>>(), [Vec3::Y * 2.0, Vec3::Y]);
        m.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(vec![[0, 1, 0, 0], [1, 0, 0, 0]])); m.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[0.5f32, 0.5, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]]);
        assert_eq!(points(&m, Some(&[Mat4::IDENTITY, up]), Mat4::IDENTITY).unwrap().collect::<Vec<_>>(), [Vec3::Y * 1.5, Vec3::Y]);
    }
    #[test] fn letters_without_accents() { assert!(["total", "body", "top", "bottom"].iter().all(|t| plain(&tr(t)).is_ascii())); }
}
