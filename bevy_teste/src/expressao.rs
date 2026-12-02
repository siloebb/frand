//! Expressoes do rosto. A lista de controles e as expressoes prontas vem do Blender, em <corpo>.json (receita: blender/expressoes.json).
use crate::{medidas::Medidas, Estado};
use bevy::{mesh::morph::MorphWeights, prelude::*};
use std::collections::BTreeMap;

pub type Cara = BTreeMap<String, f32>;
#[derive(Clone, PartialEq, Default)]
pub struct Expressoes { pub controles: Vec<String>, pub fala: Vec<String>, pub prontas: BTreeMap<String, Cara> }
impl Expressoes {
    pub fn ler(j: &serde_json::Value) -> Self {
        let le = |k: &str| serde_json::from_value(j[k].clone()).expect("expressoes");
        Self { controles: le("controles"), fala: le("fala"), prontas: serde_json::from_value(j["prontas"].clone()).expect("expressoes") }
    }
    /// Piscar e falar sao passageiros: nao fazem parte da expressao nem vao para a ficha.
    pub fn da_expressao(&self, k: &str) -> bool { !k.starts_with("piscar") && !self.fala.iter().any(|x| x == k) }
    /// So o que e da expressao e nao esta em zero, com 3 casas: serve para comparar e para salvar.
    pub fn limpa(&self, c: &Cara) -> Cara {
        self.controles.iter().filter(|k| self.da_expressao(k)).filter_map(|k| c.get(k).filter(|v| **v > 0.0005).map(|v| (k.clone(), (v * 1000.0).round() / 1000.0))).collect()
    }
    pub fn expressa(&self, c: &mut Cara, novo: &Cara) { for k in &self.controles { if self.da_expressao(k) { c.insert(k.clone(), novo.get(k).copied().unwrap_or(0.0)); } } }
}
/// Quanto vale uma shape key. A mesma conta esta nos drivers do Blender (painel_pecas.py, "mistura").
pub fn peso(nome: &str, c: &Cara, ex: &Expressoes) -> f32 {
    let v = |k: &str| c.get(k).copied().unwrap_or(0.0);
    let soma = |f: &dyn Fn(&str) -> bool| ex.controles.iter().filter(|k| f(k)).map(|k| v(k)).sum::<f32>();
    let pisca = |l: &str| v(&format!("piscar{l}")) * (1.0 - v(&format!("olho_feliz{l}"))); // olho feliz ja esta fechado: nao pisca
    if let Some(l) = nome.strip_prefix("piscar") { pisca(l) } else if nome.starts_with("olho_") { // palpebras: juntas nao passam de 1, e somem enquanto o olho pisca
        let l = &nome[nome.len() - 2..];
        v(nome) / soma(&|k| k.starts_with("olho_") && k.ends_with(l)).max(1.0) * (1.0 - pisca(l))
    } else if nome.starts_with("boca_") && ex.da_expressao(nome) { // boca da expressao: perde forca enquanto fala
        v(nome) / soma(&|k| k.starts_with("boca_") && ex.da_expressao(k)).max(1.0) * (1.0 - 0.6 * soma(&|k| !ex.da_expressao(k) && k.starts_with("boca_")).min(1.0))
    } else { v(nome) }
}
/// Piscar, falar e mudar de expressao aos poucos; cada shape key segue o controle de mesmo nome.
pub fn rosto(time: Res<Time>, est: Res<Estado>, med: Res<Medidas>, meshes: Res<Assets<Mesh>>, mut q: Query<&mut MorphWeights>, mut vivo: Local<Cara>) {
    let (t, dt, ex) = (time.elapsed_secs(), time.delta_secs(), &med.expressoes);
    if est.tempo_fixo.is_some() { vivo.clone_from(&est.rosto) } else {
        let seq = ["boca_A", "boca_fechada", "boca_E", "boca_O", "boca_I", "boca_U", "boca_A", "boca_O", "boca_fechada"];
        let silaba = seq[(t / 0.17) as usize % seq.len()];
        let f = t % 2.6; let pisca = if !est.piscar { 0.0 } else if f < 0.09 { f / 0.09 } else if f < 0.13 { 1.0 } else if f < 0.26 { 1.0 - (f - 0.13) / 0.13 } else { 0.0 };
        for k in &ex.controles {
            let quer = est.rosto.get(k).copied().unwrap_or(0.0);
            let v = vivo.entry(k.clone()).or_default();
            let fala = ex.fala.iter().any(|x| x == k);
            if k.starts_with("piscar") { *v = quer.max(pisca); continue }
            let alvo = if fala && est.falar { if k == silaba { 1.0 } else { 0.0 } } else { quer };
            *v += (alvo - *v) * (dt * if fala { 16.0 } else { 12.0 }).min(1.0); // expressao nova entra em uns 0,2 s
            if (*v - alvo).abs() < 0.001 { *v = alvo }
        }
    }
    let pesos: Cara = ex.controles.iter().map(|k| (k.clone(), peso(k, &vivo, ex))).collect(); // uma conta por quadro, para todas as pecas
    for mut m in &mut q {
        let Some(nomes) = m.first_mesh().and_then(|h| meshes.get(h)).and_then(|x| x.morph_target_names()) else { continue };
        let novo = |n: &String| pesos.get(n).copied().unwrap_or(0.0);
        if m.weights().iter().zip(nomes).any(|(v, n)| *v != novo(n)) { for (v, n) in m.weights_mut().iter_mut().zip(nomes) { *v = novo(n) } }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ex() -> Expressoes { Medidas::ler(&crate::CORPOS).expressoes }
    fn cara(v: &[(&str, f32)]) -> Cara { v.iter().map(|x| (x.0.to_string(), x.1)).collect() }
    #[test] fn piscar_esconde_a_palpebra() { let e = ex(); let c = cara(&[("olho_bravo_E", 1.0), ("olho_bravo_D", 1.0), ("piscar_E", 0.75)]); assert_eq!(peso("olho_bravo_E", &c, &e), 0.25); assert_eq!(peso("olho_bravo_D", &c, &e), 1.0); }
    #[test] fn olho_feliz_nao_pisca() { let e = ex(); let c = cara(&[("olho_feliz_E", 1.0), ("piscar_E", 1.0), ("piscar_D", 1.0)]); assert_eq!((peso("piscar_E", &c, &e), peso("olho_feliz_E", &c, &e), peso("piscar_D", &c, &e)), (0.0, 1.0, 1.0)); }
    #[test] fn nao_passa_de_um() { let e = ex(); let c = cara(&[("olho_bravo_E", 1.0), ("olho_sono_E", 1.0), ("boca_riso", 1.0), ("boca_triste", 1.0), ("boca_A", 1.0)]); assert_eq!(peso("olho_sono_E", &c, &e), 0.5); assert!((peso("boca_riso", &c, &e) - 0.2).abs() < 1e-6); assert_eq!(peso("boca_A", &c, &e), 1.0); }
    #[test] fn prontas_usam_controles_que_existem() { let e = ex(); assert!(e.prontas.len() >= 10); for (n, p) in &e.prontas { for (k, v) in p { assert!(e.controles.contains(k) && e.da_expressao(k) && *v > 0.0 && *v <= 1.0, "{n} {k}") } assert_eq!(&e.limpa(p), p, "{n}") } }
}
