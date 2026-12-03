//! Hides the skin under the clothes. The "covers" map (the body's second UV, made in Blender) tells, for each face, which clothes cover it.
//! The original mesh never changes: each clothes combination becomes a copy without those faces, shared by all equal puppets.
use std::sync::Arc;
use bevy::{mesh::{Indices, VertexAttributeValues}, platform::collections::HashMap, prelude::*};
use crate::{standalone::{Standalone, Standalones, Skin}, measures::Measures, State};

/// What hides the skin: the clothes in the body's .glb (one bit each) and the standalone ones (by name).
#[derive(Clone, PartialEq, Eq, Hash, Default)] struct Hide { bits: u32, pieces: Vec<String> }
/// A chunk of the body's skin (or its outline).
#[derive(Component)] pub struct Part { pub name: String, owner: Entity, original: Handle<Mesh>, some: Hide, pub empty: bool }
impl Part { pub fn new_item(name: &str, owner: Entity, m: &Handle<Mesh>) -> Self { Self { name: name.into(), owner, original: m.clone(), some: Hide::default(), empty: false } } }
/// Finished copies. `None` = the clothes cover the whole chunk.
#[derive(Resource, Default)] pub struct Dups(HashMap<(AssetId<Mesh>, Hide), Option<Handle<Mesh>>>);

/// Indices that remain, or `None` if nothing changes.
fn leftover(m: &Mesh, bits: u32, skins: &[Arc<Skin>]) -> Option<Vec<u32>> {
    let Some(VertexAttributeValues::Float32x2(covers)) = m.attribute(Mesh::ATTRIBUTE_UV_1) else { return None };
    let all_items: Vec<u32> = m.indices()?.iter().map(|x| x as u32).collect();
    let stays: Vec<u32> = all_items.as_chunks::<3>().0.iter().filter(|t| covers[t[0] as usize][0].round() as u32 & bits == 0 && !skins.iter().any(|p| p.hide(t.map(|i| (1.0 - covers[i as usize][1]).round() as u32)))).flatten().copied().collect();
    (stays.len() < all_items.len()).then_some(stays)
}
pub fn apply_trim(est: Res<State>, med: Res<Measures>, loose_res: Res<Standalones>, loose_set: Query<(&Standalone, &Visibility)>, mut dups: ResMut<Dups>, mut mesh_list: ResMut<Assets<Mesh>>, mut q: Query<(&mut Part, &mut Mesh3d)>) {
    if loose_res.wait { return }
    let bits = if est.cut_away { med.bits(&est.parts, |b, v| !loose_res.has(b, v)) } else { 0 };
    let mut worn: HashMap<Entity, Vec<(&str, &Arc<Skin>)>> = default();
    if est.cut_away { for (a, v) in &loose_set { if let Some(p) = a.skin.as_ref().filter(|_| *v != Visibility::Hidden) { worn.entry(a.owner).or_default().push((&a.name, p)) } } }
    for v in worn.values_mut() { v.sort_by_key(|x| x.0) }
    for (mut p, mut m) in &mut q {
        let his = worn.get(&p.owner).map_or(&[][..], |v| v);
        if p.some.bits == bits && p.some.pieces.iter().map(String::as_str).eq(his.iter().map(|x| x.0)) { continue }
        let some = Hide { bits, pieces: his.iter().map(|x| x.0.to_string()).collect() };
        let Some(base) = mesh_list.get(&p.original) else { continue };
        let k = (p.original.id(), some.clone());
        if !dups.0.contains_key(&k) {
            let new_item = match leftover(base, bits, &his.iter().map(|x| x.1.clone()).collect::<Vec<_>>()) {
                None => Some(p.original.clone()),
                Some(v) if v.is_empty() => None,
                Some(v) => { let mut c = base.clone(); c.insert_indices(Indices::U32(v)); Some(mesh_list.add(c)) }
            };
            dups.0.insert(k.clone(), new_item);
        }
        p.some = some; p.empty = dups.0[&k].is_none();
        if let Some(h) = &dups.0[&k] { m.0 = h.clone() }
    }
}
/// Body unloaded: throws its copies away.
pub fn clean(dups: &mut Dups) { dups.0.clear() }

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology};
    #[test] fn removes_only_what_is_covered() {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        m.insert_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.0f32, 0.0], [0.0, 0.0], [0.0, 0.0], [5.0, 0.0], [5.0, 0.0], [5.0, 0.0]]);
        m.insert_indices(Indices::U16(vec![0, 1, 2, 3, 4, 5]));
        assert_eq!(leftover(&m, 0, &[]), None); assert_eq!(leftover(&m, 2, &[]), None); // 5 = clothes 1 and 3; 2 does not cover
        assert_eq!(leftover(&m, 1, &[]), Some(vec![0, 1, 2])); assert_eq!(leftover(&m, 6, &[]), Some(vec![0, 1, 2]));
        // standalone piece: by points (in the file, the number comes as 1 - point)
        m.insert_attribute(Mesh::ATTRIBUTE_UV_1, (1..=6).map(|p| [0.0, 1.0 - p as f32]).collect::<Vec<[f32; 2]>>());
        let p = Arc::new(Skin::load(&serde_json::json!({"points": [[1, 5]], "less": []})).unwrap()); assert_eq!(leftover(&m, 0, &[p]), Some(vec![3, 4, 5]));
    }
}
