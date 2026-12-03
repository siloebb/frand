//! Pecas em arquivo proprio: assets/pecas/<slot>/<peca>/{peca.json, <corpo>.glb, <corpo>.json}. So o que o boneco usa e carregado.
//! Para as pecas que ainda nao tem arquivo, vale o .glb do corpo. Com --juntas, vale para todas (para comparar).
use crate::{corpo::{self, Corpo}, mola::Panos, partes::{base, Catalogo, Usos, Variante}, Boneco, Estado};
use bevy::{asset::LoadState, platform::collections::{HashMap, HashSet}, prelude::*};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}, sync::Arc};

/// `espera`: o boneco da tela esta trocando de peca. Ate ela chegar, ele fica como estava.
#[derive(Resource, Default)] pub struct Avulsas { corpos: BTreeMap<String, (String, Corpo)>, pecas: BTreeMap<(String, String), Value>, pub espera: bool } // modelo -> (id, corpo); (slot, peca) -> peca.json
/// Os ossos do corpo, pelo nome, e onde cada um fica com o corpo parado e sem medidas.
#[derive(Component)] pub struct Ossos { pub nome: HashMap<String, Entity>, pub parado: HashMap<Entity, Mat4> }
/// Ja apareceu inteiro uma vez.
#[derive(Component)] pub struct Completo;
/// Uma peca carregada, filha do boneco. `passo`: 0 = carregando, 1 e 2 = pintando, 3 = pode aparecer, FALHOU = o arquivo nao abriu.
#[derive(Component)] pub struct Avulsa { pub dono: Entity, pub slot: String, pub peca: String, pub passo: u8, pub nome: String, pub pele: Option<Arc<Pele>>, pub molas: Vec<Value>, cena: Handle<bevy::world_serialization::WorldAsset> }
pub const FALHOU: u8 = 9;
/// A pele que a peca esconde: pontos do corpo, e os triangulos que ficam mesmo com os tres pontos na lista.
#[derive(Default, Debug)] pub struct Pele { pontos: HashSet<u32>, menos: HashSet<[u32; 3]> }
impl Pele {
    pub fn ler(j: &Value) -> Option<Self> {
        let n = |v: &Value| v.as_u64().map(|x| x as u32); let mut r = Self::default();
        for f in j["pontos"].as_array()? { r.pontos.extend(n(&f[0])?..=n(&f[1])?) }
        for t in j["menos"].as_array()? { r.menos.insert([n(&t[0])?, n(&t[1])?, n(&t[2])?]); }
        Some(r)
    }
    pub fn esconde(&self, mut t: [u32; 3]) -> bool { t.iter().all(|p| self.pontos.contains(p)) && { t.sort(); !self.menos.contains(&t) } }
}
pub fn assets() -> PathBuf { PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")) }
fn le(p: &Path) -> Option<Value> { fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).map_err(|e| eprintln!("ARQUIVO com erro {}: {e}", p.display())).ok()) }

impl Avulsas {
    pub fn ler() -> Self {
        let raiz = assets(); let arqs = corpo::le_pasta(&raiz.join("corpos")); let mut r = Self::default();
        for id in arqs.iter().filter(|x| x.1["modelo"].is_string()).map(|x| x.0) { match corpo::resolve(id, &arqs) { Ok(c) => { r.corpos.insert(c.modelo.clone().unwrap(), (id.clone(), c)); } Err(e) => eprintln!("CORPO {id}: {e}") } }
        for s in fs::read_dir(raiz.join("pecas")).into_iter().flatten().flatten().filter(|s| !s.file_name().to_string_lossy().starts_with('.')) { for p in fs::read_dir(s.path()).into_iter().flatten().flatten() {
            if let Some(j) = le(&p.path().join("peca.json")) { r.pecas.insert((s.file_name().to_string_lossy().into(), p.file_name().to_string_lossy().into()), j); }
        } }
        r
    }
    pub fn tem(&self, slot: &str, peca: &str) -> bool { self.pecas.contains_key(&(slot.to_string(), peca.to_string())) }
    /// O peca.json, se ela tem arquivo proprio.
    pub fn ficha(&self, slot: &str, peca: &str) -> Option<&Value> { self.pecas.get(&(slot.to_string(), peca.to_string())) }
    /// Os slots do corpo que usa esse .glb.
    pub fn corpo(&self, modelo: &str) -> Option<&Corpo> { self.corpos.get(modelo).map(|x| &x.1) }
    /// Quantas pecas do .glb de um corpo continuam valendo (as de arquivo proprio ficam de fora).
    pub fn juntas(&self, de_fabrica: &Catalogo) -> usize { de_fabrica.partes.iter().map(|p| p.slots().len() * p.variantes.iter().filter(|v| !self.tem(&p.base, &v.id)).count()).sum() }
    pub fn corpos_que_aceitam(&self, slot: &str, serve: &[String]) -> Vec<String> { self.corpos.values().filter(|(_, c)| c.aceita(slot, serve)).map(|x| x.0.clone()).collect() }
    /// O .glb do corpo, sem a terminacao.
    pub fn modelo(&self, id: &str) -> Option<&str> { self.corpos.iter().find(|x| x.1.0 == id).map(|x| x.0.as_str()) }
    /// Poe no catalogo as pecas que so existem em arquivo proprio (recem-importadas).
    pub fn completa(&self, cat: &mut Catalogo) {
        for ((s, id), j) in &self.pecas { match cat.partes.iter_mut().find(|p| p.base == *s) {
            Some(p) => if !p.variantes.iter().any(|v| v.id == *id) { p.variantes.push(Variante::ler(j)) }
            None => eprintln!("PECA {s}/{id}: o slot nao existe"),
        } }
    }
    /// A peca vai nesse corpo? A que mora dentro do .glb do corpo vai sempre.
    pub fn vai(&self, modelo: &str, slot: &str, peca: &str) -> bool { !self.tem(base(slot), peca) || self.arquivo(modelo, slot, peca).is_some() }
    /// O arquivo da peca nesse corpo, sem a terminacao, se ela existe e serve nele.
    fn arquivo(&self, modelo: &str, slot: &str, peca: &str) -> Option<String> {
        let slot = base(slot); // orelha_E e orelha_D vem do mesmo arquivo; cada uma fica so com o seu lado
        let (id, c) = self.corpos.get(modelo)?; let j = self.pecas.get(&(slot.to_string(), peca.to_string()))?;
        let serve: Vec<String> = j["serve_em"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
        c.aceita(slot, &serve).then(|| format!("pecas/{slot}/{peca}/{id}"))
    }
    /// No teste de fotos os dois corpos estao carregados: espera a peca aparecer em todos.
    pub fn falta(&self, u: &Usos, soltas: &Query<&Avulsa>) -> bool {
        u.iter().any(|(s, x)| { let n = self.corpos.keys().filter(|m| self.arquivo(m, s, &x.peca).is_some()).count(); soltas.iter().filter(|a| a.slot == *s && a.peca == x.peca && a.passo >= 3).count() < n })
    }
}
/// Carrega o que falta e tira o que sobra. As pecas velhas so saem quando todas as novas ja podem aparecer.
pub fn veste(mut c: Commands, mut av: ResMut<Avulsas>, est: Res<Estado>, srv: Res<AssetServer>, mut bonecos: Query<(Entity, &Boneco, &mut Panos, Has<Completo>)>, mut soltas: Query<(Entity, &mut Avulsa, &mut Visibility)>) {
    for (_, mut a, _) in &mut soltas {
        if a.passo == 0 && let LoadState::Failed(_) = srv.load_state(&a.cena) { eprintln!("PECA {} nao abriu", a.nome); a.passo = FALHOU }
        if (1..3).contains(&a.passo) { a.passo += 1 }
    }
    let mut espera = false;
    for (dono, b, mut panos, completo) in &mut bonecos {
        let quer: Vec<(&String, &String, String)> = est.partes.iter().filter_map(|(s, u)| Some((s, &u.peca, av.arquivo(b.0, s, &u.peca)?))).collect(); let mut falta = false;
        for (s, p, arq) in &quer {
            match soltas.iter().find(|(_, a, _)| a.dono == dono && a.slot == **s && a.peca == **p) {
                Some((_, a, _)) => falta |= a.passo < 3,
                None => {
                    let j = { let f = assets().join(format!("{arq}.json")); if f.exists() { le(&f) } else { None } }.unwrap_or_default(); let cena = srv.load(GltfAssetLabel::Scene(0).from_asset(format!("{arq}.glb"))); falta = true;
                    c.spawn((Avulsa { dono, slot: s.to_string(), peca: p.to_string(), passo: 0, nome: arq.clone(), pele: Pele::ler(&j["pele"]).map(Arc::new), molas: j["molas"].as_array().cloned().unwrap_or_default(), cena: cena.clone() }, WorldAssetRoot(cena), Visibility::Hidden, Transform::default(), ChildOf(dono))).observe(crate::pronto);
                }
            }
        }
        if falta { espera |= completo && b.0 == est.corpo; continue }
        for (e, a, mut v) in &mut soltas {
            if a.dono != dono { continue }
            if quer.iter().any(|(s, p, _)| **s == a.slot && **p == a.peca) { if a.passo == 3 && *v != Visibility::Inherited { *v = Visibility::Inherited } }
            else { panos.tira(e); c.entity(e).despawn(); }
        }
        if !completo { c.entity(dono).insert(Completo); }
    }
    if av.espera != espera { av.espera = espera }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test] fn pele_some_so_onde_deve() {
        let p = Pele::ler(&json!({"pontos": [[1, 3], [7, 7]], "menos": [[1, 3, 7]]})).unwrap();
        assert!(p.esconde([1, 2, 3]) && p.esconde([7, 2, 1])); assert!(!p.esconde([1, 2, 4]), "um ponto de fora"); assert!(!p.esconde([7, 1, 3]), "esta em menos, em qualquer ordem"); assert!(Pele::ler(&Value::Null).is_none());
    }
    /// Os peca.json dizem o mesmo que o catalogo do corpo; e todo corpo em que a peca serve tem o seu arquivo.
    #[test] fn arquivos_batem_com_o_catalogo() {
        let (av, cat) = (Avulsas::ler(), crate::Medidas::ler(&crate::CORPOS).cat); assert!(!av.pecas.is_empty());
        for ((s, id), j) in &av.pecas {
            if let Some(v) = cat.parte(s).unwrap().variantes.iter().find(|v| v.id == *id) { assert!(*v == Variante::ler(j), "{s}/{id}: rode exportar_peca.py") }
            for (m, _) in crate::CORPOS { if let Some(a) = av.arquivo(m, s, id) { assert!(assets().join(format!("{a}.glb")).exists(), "{a}") } }
        }
    }
    #[test] fn peca_de_um_corpo_so() {
        let mut av = Avulsas::ler(); let mut por = |id: &str, s: &str| { av.pecas.insert(("camisa".into(), id.into()), json!({"id": id, "serve_em": [s]})); }; por("a", "female_body"); por("b", "human_body");
        assert!(av.vai("feminino", "camisa", "a") && !av.vai("masculino", "camisa", "a")); for m in ["feminino", "masculino"] { assert!(av.vai(m, "camisa", "b") && av.vai(m, "camisa", "de_fabrica")) }
    }
    #[test] fn peca_nova_entra_no_catalogo() {
        let mut cat = crate::Medidas::ler(&crate::CORPOS).cat; let mut av = Avulsas::default(); let antes = cat.parte("chapeu").unwrap().variantes.len();
        av.pecas.insert(("chapeu".into(), "novo".into()), json!({"id": "novo", "nome": "Novo", "cobre": [], "campos": []})); av.pecas.insert(("asa".into(), "x".into()), json!({}));
        av.completa(&mut cat); av.completa(&mut cat); assert_eq!(cat.parte("chapeu").unwrap().variantes.len(), antes + 1); assert!(cat.parte("chapeu").unwrap().tem("novo"));
    }
}
