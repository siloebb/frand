//! Numbers about what is on the screen: frames per second, triangles, materials, images, bones and size. Only counted while they show.
use crate::{lang::tr, ruler::Size, Both, Line, State};
use bevy::{camera::visibility::RenderLayers, mesh::skinning::SkinnedMesh, platform::collections::HashSet, prelude::*};
use bevy_egui::egui::{self, RichText};

/// The last frames, in seconds.
#[derive(Resource, Default)] pub struct Stats { frames: std::collections::VecDeque<f32>, wait: f32, pub rows: Vec<(&'static str, String)> }
impl Stats {
    /// Frames per second, average time and the worst one (milliseconds), over the last second.
    fn pace(&self) -> Option<(f32, f32, f32)> { let t: f32 = self.frames.iter().sum(); if self.frames.is_empty() || t <= 0.0 { return None } let n = self.frames.len() as f32; Some((n / t, t / n * 1000.0, self.frames.iter().fold(0.0, |a: f32, b| a.max(*b)) * 1000.0)) }
    fn frame(&mut self, dt: f32) { self.frames.push_back(dt); let mut t: f32 = self.frames.iter().sum(); while t > 1.0 && self.frames.len() > 1 { t -= self.frames.pop_front().unwrap_or(0.0) } }
}
/// 12345 -> "12 345"
fn big(n: usize) -> String { let t = n.to_string(); let mut r = String::new(); for (i, c) in t.chars().enumerate() { if i > 0 && (t.len() - i) % 3 == 0 { r.push(' ') } r.push(c) } r }
type Drawn<'a> = (&'a Mesh3d, Option<&'a SkinnedMesh>, &'a ViewVisibility, Has<Line>, Option<&'a Both>, Option<&'a RenderLayers>);
pub fn count(est: Res<State>, time: Res<Time<Real>>, mut s: ResMut<Stats>, size: Res<Size>, q: Query<Drawn, Or<(With<Both>, With<Line>)>>, meshes: Res<Assets<Mesh>>, mats: Res<Assets<StandardMaterial>>, imgs: Res<Assets<Image>>, names: Query<&Name>, all: Query<Entity>) {
    if !est.stats { if !s.frames.is_empty() { *s = default() } return }
    s.frame(time.delta_secs()); s.wait -= time.delta_secs(); if s.wait > 0.0 { return } s.wait = 0.5;
    let (mut tri, mut lines, mut points, mut chunks) = (0usize, 0usize, 0usize, 0usize); let (mut bones, mut springs, mut paints, mut pictures): (HashSet<Entity>, HashSet<Entity>, HashSet<AssetId<StandardMaterial>>, HashSet<AssetId<Image>>) = default();
    for (m, skin, seen, line, both, layer) in &q {
        if !seen.get() || layer.is_some_and(|l| !l.intersects(&RenderLayers::default())) { continue } let Some(x) = meshes.get(&m.0) else { continue };
        let n = x.indices().map_or(x.count_vertices(), |i| i.len()) / 3; if line { lines += n; continue } tri += n; points += x.count_vertices(); chunks += 1;
        for j in skin.into_iter().flat_map(|s| &s.joints) { if names.get(*j).is_ok_and(|n| n.as_str().starts_with("spring_")) { springs.insert(*j); } else { bones.insert(*j); } }
        if let Some(b) = both { paints.insert(b.0.id()); if let Some(t) = mats.get(&b.0).and_then(|m| m.base_color_texture.as_ref()) { pictures.insert(t.id()); } }
    }
    let weight: usize = pictures.iter().filter_map(|i| imgs.get(*i)).filter_map(|i| i.data.as_ref()).map(Vec::len).sum(); let pieces = est.parts.values().filter(|u| u.piece != "none").count();
    let mut r = vec![]; if let Some((fps, ms, worst)) = s.pace() { r.push(("Frames per second", format!("{fps:.0}"))); r.push(("Time per frame", format!("{ms:.1} ms"))); r.push(("Slowest frame", format!("{worst:.1} ms"))) }
    r.push(("Triangles", big(tri))); if lines > 0 { r.push(("Outline triangles", big(lines))) }
    r.extend([("Points", big(points)), ("Mesh chunks", big(chunks)), ("Materials", big(paints.len())), ("Images", format!("{} ({:.1} MB)", pictures.len(), weight as f32 / (1 << 20) as f32)), ("Bones", big(bones.len())), ("Bones that sway", big(springs.len())), ("Pieces worn", big(pieces)), ("Entities in the scene", big(all.iter().count()))]);
    if size.known { let [h, w, d] = size.cm(); if size.body > 0.0 { r.push(("Height without hair and hat", format!("{:.1} cm", size.body * crate::ruler::CM))) } r.extend([("Height", format!("{h:.1} cm")), ("Width", format!("{w:.1} cm")), ("Depth", format!("{d:.1} cm"))]) }
    if std::env::var("PHOTO_STATS").is_ok() { println!("STATS {}", r.iter().map(|x| format!("{}={}", x.0, x.1)).collect::<Vec<_>>().join(" | ")) } // only for checking
    s.rows = r;
}
/// In the corner of the stage.
pub fn show(ctx: &egui::Context, stage: egui::Rect, s: &Stats) {
    if s.rows.is_empty() { return }
    egui::Area::new("stats".into()).pivot(egui::Align2::RIGHT_TOP).fixed_pos(stage.right_top() + egui::vec2(-10.0, 10.0)).interactable(false).show(ctx, |ui| {
        egui::Frame::new().fill(egui::Color32::from_black_alpha(190)).corner_radius(6).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            egui::Grid::new("stats").num_columns(2).spacing([18.0, 2.0]).show(ui, |ui| for (n, v) in &s.rows { ui.label(RichText::new(tr(*n)).size(12.5).color(crate::panel::GRAY)); ui.label(RichText::new(v).size(12.5).monospace()); ui.end_row() });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn pace_of_the_last_second() { let mut s = Stats::default(); assert!(s.pace().is_none()); for _ in 0..300 { s.frame(0.01) } let (f, ms, worst) = s.pace().unwrap(); assert!((f - 100.0).abs() < 0.5 && (ms - 10.0).abs() < 0.1 && (worst - 10.0).abs() < 0.1); s.frame(0.2); assert!((s.pace().unwrap().2 - 200.0).abs() < 0.1); assert!(s.frames.len() <= 101); s.frame(5.0); assert_eq!(s.frames.len(), 1); }
    #[test] fn big_numbers() { for (n, t) in [(0, "0"), (999, "999"), (1000, "1 000"), (1234567, "1 234 567")] { assert_eq!(big(n), t) } }
}
