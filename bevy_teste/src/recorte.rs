//! Esconde a pele que fica sob a roupa. O mapa "cobre" (segunda UV do corpo, feito no Blender) diz, em cada face, quais roupas a tampam.
//! A malha original nunca muda: cada combinacao de roupas vira uma copia sem essas faces, usada por todos os bonecos iguais.
use std::sync::Arc;
use bevy::{mesh::{Indices, VertexAttributeValues}, platform::collections::HashMap, prelude::*};
use crate::{avulsas::{Avulsa, Avulsas, Pele}, medidas::Medidas, Estado};

/// O que esconde a pele: as roupas do .glb do corpo (um bit cada) e as de arquivo proprio (pelo nome).
#[derive(Clone, PartialEq, Eq, Hash, Default)] struct Esconde { bits: u32, pecas: Vec<String> }
/// Pedaco de pele do corpo (ou o contorno dele).
#[derive(Component)] pub struct Parte { pub nome: String, dono: Entity, original: Handle<Mesh>, some: Esconde, pub vazio: bool }
impl Parte { pub fn nova(nome: &str, dono: Entity, m: &Handle<Mesh>) -> Self { Self { nome: nome.into(), dono, original: m.clone(), some: Esconde::default(), vazio: false } } }
/// Copias prontas. `None` = a roupa tampa o pedaco inteiro.
#[derive(Resource, Default)] pub struct Copias(HashMap<(AssetId<Mesh>, Esconde), Option<Handle<Mesh>>>);

/// Indices que sobram, ou `None` se nada muda.
fn sobra(m: &Mesh, bits: u32, peles: &[Arc<Pele>]) -> Option<Vec<u32>> {
    let Some(VertexAttributeValues::Float32x2(cobre)) = m.attribute(Mesh::ATTRIBUTE_UV_1) else { return None };
    let todos: Vec<u32> = m.indices()?.iter().map(|x| x as u32).collect();
    let fica: Vec<u32> = todos.as_chunks::<3>().0.iter().filter(|t| cobre[t[0] as usize][0].round() as u32 & bits == 0 && !peles.iter().any(|p| p.esconde(t.map(|i| (1.0 - cobre[i as usize][1]).round() as u32)))).flatten().copied().collect();
    (fica.len() < todos.len()).then_some(fica)
}
pub fn recorta(est: Res<Estado>, med: Res<Medidas>, av: Res<Avulsas>, soltas: Query<(&Avulsa, &Visibility)>, mut copias: ResMut<Copias>, mut malhas: ResMut<Assets<Mesh>>, mut q: Query<(&mut Parte, &mut Mesh3d)>) {
    if av.espera { return }
    let bits = if est.corta { med.bits(&est.partes, |b, v| !av.tem(b, v)) } else { 0 };
    let mut vestidas: HashMap<Entity, Vec<(&str, &Arc<Pele>)>> = default();
    if est.corta { for (a, v) in &soltas { if let Some(p) = a.pele.as_ref().filter(|_| *v != Visibility::Hidden) { vestidas.entry(a.dono).or_default().push((&a.nome, p)) } } }
    for v in vestidas.values_mut() { v.sort_by_key(|x| x.0) }
    for (mut p, mut m) in &mut q {
        let dele = vestidas.get(&p.dono).map_or(&[][..], |v| v);
        if p.some.bits == bits && p.some.pecas.iter().map(String::as_str).eq(dele.iter().map(|x| x.0)) { continue }
        let some = Esconde { bits, pecas: dele.iter().map(|x| x.0.to_string()).collect() };
        let Some(base) = malhas.get(&p.original) else { continue };
        let k = (p.original.id(), some.clone());
        if !copias.0.contains_key(&k) {
            let nova = match sobra(base, bits, &dele.iter().map(|x| x.1.clone()).collect::<Vec<_>>()) {
                None => Some(p.original.clone()),
                Some(v) if v.is_empty() => None,
                Some(v) => { let mut c = base.clone(); c.insert_indices(Indices::U32(v)); Some(malhas.add(c)) }
            };
            copias.0.insert(k.clone(), nova);
        }
        p.some = some; p.vazio = copias.0[&k].is_none();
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
        assert_eq!(sobra(&m, 0, &[]), None); assert_eq!(sobra(&m, 2, &[]), None); // 5 = roupas 1 e 3; a 2 nao tampa
        assert_eq!(sobra(&m, 1, &[]), Some(vec![0, 1, 2])); assert_eq!(sobra(&m, 6, &[]), Some(vec![0, 1, 2]));
        // peca em arquivo proprio: pelos pontos (no arquivo, o numero vem como 1 - ponto)
        m.insert_attribute(Mesh::ATTRIBUTE_UV_1, (1..=6).map(|p| [0.0, 1.0 - p as f32]).collect::<Vec<[f32; 2]>>());
        let p = Arc::new(Pele::ler(&serde_json::json!({"pontos": [[1, 5]], "menos": []})).unwrap()); assert_eq!(sobra(&m, 0, &[p]), Some(vec![3, 4, 5]));
    }
}
