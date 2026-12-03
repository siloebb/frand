//! Esconde a pele que fica sob a roupa. O mapa "cobre" (segunda UV do corpo, feito no Blender) diz, em cada face, quais roupas a tampam.
//! A malha original nunca muda: cada combinacao de roupas vira uma copia sem essas faces, usada por todos os bonecos iguais.
use bevy::{mesh::{Indices, VertexAttributeValues}, platform::collections::HashMap, prelude::*};
use crate::{medidas::Medidas, Estado};

/// Pedaco de pele do corpo (ou o contorno dele).
#[derive(Component)] pub struct Parte { pub nome: String, original: Handle<Mesh>, bits: u32, pub vazio: bool }
impl Parte { pub fn nova(nome: &str, m: &Handle<Mesh>) -> Self { Self { nome: nome.into(), original: m.clone(), bits: 0, vazio: false } } }
/// Copias prontas. `None` = a roupa tampa o pedaco inteiro.
#[derive(Resource, Default)] pub struct Copias(HashMap<(AssetId<Mesh>, u32), Option<Handle<Mesh>>>);

/// Indices que sobram, ou `None` se nada muda.
fn sobra(m: &Mesh, bits: u32) -> Option<Vec<u32>> {
    let Some(VertexAttributeValues::Float32x2(cobre)) = m.attribute(Mesh::ATTRIBUTE_UV_1) else { return None };
    let todos: Vec<u32> = m.indices()?.iter().map(|x| x as u32).collect();
    let fica: Vec<u32> = todos.chunks_exact(3).filter(|t| cobre[t[0] as usize][0].round() as u32 & bits == 0).flatten().copied().collect();
    (fica.len() < todos.len()).then_some(fica)
}
pub fn recorta(est: Res<Estado>, med: Res<Medidas>, mut copias: ResMut<Copias>, mut malhas: ResMut<Assets<Mesh>>, mut q: Query<(&mut Parte, &mut Mesh3d)>) {
    let bits = if est.corta { med.bits(&est.partes) } else { 0 };
    for (mut p, mut m) in &mut q {
        if p.bits == bits { continue }
        let Some(base) = malhas.get(&p.original) else { continue };
        let k = (p.original.id(), bits);
        if !copias.0.contains_key(&k) {
            let nova = match sobra(base, bits) {
                None => Some(p.original.clone()),
                Some(v) if v.is_empty() => None,
                Some(v) => { let mut c = base.clone(); c.insert_indices(Indices::U32(v)); Some(malhas.add(c)) }
            };
            copias.0.insert(k, nova);
        }
        p.bits = bits; p.vazio = copias.0[&k].is_none();
        if let Some(h) = &copias.0[&k] { m.0 = h.clone() }
    }
}
/// Corpo descarregado: joga fora as copias dele.
pub fn limpa(copias: &mut Copias) { copias.0.clear() }

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology};
    #[test] fn tira_so_o_tampado() {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        m.insert_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.0f32, 0.0], [0.0, 0.0], [0.0, 0.0], [5.0, 0.0], [5.0, 0.0], [5.0, 0.0]]);
        m.insert_indices(Indices::U16(vec![0, 1, 2, 3, 4, 5]));
        assert_eq!(sobra(&m, 0), None); assert_eq!(sobra(&m, 2), None); // 5 = roupas 1 e 3; a 2 nao tampa
        assert_eq!(sobra(&m, 1), Some(vec![0, 1, 2])); assert_eq!(sobra(&m, 6), Some(vec![0, 1, 2]));
    }
}
