//! Propriedades das partes: cores e numeros que cada uma deixa mudar. A lista vem do Blender (blender/propriedades.json).
use crate::Estado;
use bevy::{asset::RenderAssetUsages, camera::Hdr, post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter}, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Valor { Cor([f32; 3]), Numero(f32), Nada }
#[derive(Clone, PartialEq)]
pub struct Def { pub parte: String, pub id: String, pub nome: String, pub tipo: String, pub padrao: Valor, pub liga: [f32; 3], pub faixa: (f32, f32), pub materiais: Vec<String>, pub canal: String, pub segue: String }
/// (parte, id) -> valor. O que nao estiver aqui esta de fabrica.
pub type Props = BTreeMap<(String, String), Valor>;

fn cor(h: &str) -> Option<[f32; 3]> { let c = LinearRgba::from(Srgba::hex(h).ok()?); Some([c.red, c.green, c.blue]) }
pub fn hexa(c: [f32; 3]) -> String { Srgba::from(LinearRgba::rgb(c[0], c[1], c[2])).to_hex()[..7].to_string() }
pub fn ler(j: &Value) -> Vec<Def> {
    j.as_array().expect("propriedades").iter().map(|d| {
        let t = |k: &str| d[k].as_str().unwrap_or("").to_string(); let n = |k: &str| d[k].as_f64().unwrap_or(0.0) as f32;
        let padrao = match &d["padrao"] { Value::String(h) => Valor::Cor(cor(h).expect("cor")), Value::Number(_) => Valor::Numero(n("padrao")), _ => Valor::Nada };
        Def { parte: t("parte"), id: t("id"), nome: t("nome"), tipo: t("tipo"), padrao, liga: cor(&t("liga")).unwrap_or_default(), faixa: (n("min"), n("max")), materiais: t("material").split(',').filter(|x| !x.is_empty()).map(str::to_string).collect(), canal: t("canal"), segue: t("segue") }
    }).collect()
}
impl Def {
    pub fn valor(&self, p: &Props) -> Valor { p.get(&(self.parte.clone(), self.id.clone())).copied().unwrap_or(self.padrao) }
    pub fn por(&self, p: &mut Props, v: Valor) { let k = (self.parte.clone(), self.id.clone()); if v == self.padrao { p.remove(&k); } else { p.insert(k, v); } }
}
/// Quanto esta parte balanca (1 = de fabrica). As partes do cabelo usam o mesmo numero.
pub fn movimento(defs: &[Def], p: &Props, parte: &str) -> f32 { let b = parte.split('-').next().unwrap(); match defs.iter().find(|d| d.canal == "movimento" && d.parte == b).map(|d| d.valor(p)) { Some(Valor::Numero(n)) => n, _ => 1.0 } }
/// So o que nao esta de fabrica.
pub fn escreve(defs: &[Def], p: &Props) -> Value {
    let mut j: Map<String, Value> = Map::new();
    for d in defs {
        let (v, f) = (d.valor(p), d.padrao);
        let x = match (v, f) {
            (Valor::Cor(a), Valor::Cor(b)) if hexa(a) == hexa(b) => continue,
            (Valor::Cor(a), _) => json!(hexa(a)),
            (Valor::Numero(a), Valor::Numero(b)) if (a - b).abs() < 0.0005 => continue,
            (Valor::Numero(a), _) => json!((a as f64 * 1000.0).round() / 1000.0),
            (Valor::Nada, _) => continue,
        };
        j.entry(d.parte.clone()).or_insert_with(|| json!({}))[&d.id] = x;
    }
    Value::Object(j)
}
pub fn le(defs: &[Def], j: Option<&Value>, avisos: &mut Vec<String>) -> Props {
    let mut p = Props::new();
    for (b, x) in j.and_then(Value::as_object).into_iter().flatten() { for k in x.as_object().map(|o| o.keys().cloned().collect()).unwrap_or(vec![String::new()]) {
        if !defs.iter().any(|d| &d.parte == b && d.id == k) { avisos.push(format!("propriedade '{b}.{k}' nao existe")) }
    } }
    for d in defs {
        let Some(x) = j.and_then(|j| j.get(&d.parte)).and_then(|x| x.get(&d.id)).filter(|x| !x.is_null()) else { continue };
        let v = if d.tipo == "numero" { x.as_f64().map(|n| { let n = n as f32; if n < d.faixa.0 || n > d.faixa.1 { avisos.push(format!("{}.{} fora da faixa", d.parte, d.id)) } Valor::Numero(n.clamp(d.faixa.0, d.faixa.1)) }) } else { x.as_str().and_then(cor).map(Valor::Cor) };
        match v { Some(v) => d.por(&mut p, v), None => avisos.push(format!("{}.{} com erro", d.parte, d.id)) }
    }
    p
}
/// Como fica um material.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Pinta { pub cor: Option<[f32; 3]>, pub rampa: Option<([f32; 3], [f32; 3])>, pub brilho: f32 }
pub fn pinturas(defs: &[Def], p: &Props, tecido: impl Fn(&str) -> Option<[f32; 3]>) -> BTreeMap<String, Pinta> {
    let mut r: BTreeMap<String, Pinta> = BTreeMap::new();
    for d in defs { for m in &d.materiais {
        let x = r.entry(m.clone()).or_default();
        let c = match d.valor(p) { Valor::Numero(n) => { x.brilho = n; continue } Valor::Cor(c) => c, Valor::Nada => match tecido(&d.segue) { Some(c) => c, None => continue } };
        match d.canal.as_str() {
            "cima" => { let a = x.rampa.map_or(c, |r| r.0); x.rampa = Some((a, c)) }
            "baixo" => { let z = x.rampa.map_or(c, |r| r.1); x.rampa = Some((c, z)) }
            _ => x.cor = Some(c),
        }
    } }
    r
}
/// Degrade (embaixo, em cima) numa imagem fininha. A mesma conta esta no Blender (painel_pecas.py, "pintar_props").
pub fn rampa(baixo: [f32; 3], cima: [f32; 3]) -> Image {
    let s = |c: [f32; 3]| { let x = Srgba::from(LinearRgba::rgb(c[0], c[1], c[2])); [x.red, x.green, x.blue] };
    let (a, z) = (s(baixo), s(cima)); let mut px = vec![];
    for y in 0..64 {
        let t = (((63 - y) as f32 + 0.5) / 64.0 - 0.15) / 0.7; let t = t.clamp(0.0, 1.0); let t = t * t * (3.0 - 2.0 * t); // na imagem a primeira linha e a de cima
        for _ in 0..4 { for i in 0..3 { px.push(((a[i] + (z[i] - a[i]) * t).clamp(0.0, 1.0) * 255.0).round() as u8) } px.push(255) }
    }
    let mut im = Image::new(Extent3d { width: 4, height: 64, depth_or_array_layers: 1 }, TextureDimension::D2, px, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    im.sampler = bevy::image::ImageSampler::linear(); im
}
/// O clarao em volta do olho so liga quando alguma coisa brilha: sem brilho, a imagem fica igual a de sempre.
pub fn clarao(mut c: Commands, est: Res<Estado>, med: Res<crate::Medidas>, cams: Query<(Entity, Has<Bloom>), With<crate::Olhar>>) {
    let brilha = med.props.iter().any(|d| d.canal == "brilho" && matches!(d.valor(&est.props), Valor::Numero(n) if n > 0.0));
    // sem cel shading a pele clara passa de 1: o limite sobe para so o olho brilhar
    let limite = if est.cel.liga { 1.0 } else { 2.2 };
    for (e, tem) in &cams {
        if brilha && (!tem || est.is_changed()) { c.entity(e).insert(Bloom { intensity: 0.7, low_frequency_boost: 0.1, high_pass_frequency: 0.6, prefilter: BloomPrefilter { threshold: limite, threshold_softness: 0.0 }, composite_mode: BloomCompositeMode::Additive, ..Bloom::NATURAL }); }
        if !brilha && tem { c.entity(e).remove::<(Bloom, Hdr)>(); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn defs() -> Vec<Def> { crate::Medidas::ler(&crate::CORPOS).props }
    #[test] fn vai_e_volta() { let d = defs(); let mut a = vec![]; let j = json!({"olho": {"incandescencia": 0.5, "iris_baixo": "#FF8800"}, "sobrancelha": {"borda": "#000000"}}); let p = le(&d, Some(&j), &mut a); assert!(a.is_empty(), "{a:?}"); assert_eq!(escreve(&d, &p), j); assert_eq!(escreve(&d, &Props::new()), json!({})); }
    #[test] fn ruim_avisa() { let d = defs(); let mut a = vec![]; let p = le(&d, Some(&json!({"olho": {"incandescencia": 9, "aro": "xx", "laser": 1}, "asa": {"x": 1}, "boca": 3})), &mut a); assert_eq!(a.len(), 5, "{a:?}"); assert_eq!(p.len(), 1); }
    #[test] fn segunda_cor_segue_a_primeira() { let d = defs(); let t = |_: &str| Some([0.1, 0.2, 0.3]); let mut p = Props::new(); assert_eq!(pinturas(&d, &p, t)["sobrancelha_borda"].cor, Some([0.1, 0.2, 0.3])); let b = d.iter().find(|x| x.id == "borda").unwrap(); b.por(&mut p, Valor::Cor([1.0, 0.0, 0.0])); assert_eq!(pinturas(&d, &p, t)["sobrancelha_borda"].cor, Some([1.0, 0.0, 0.0])); }
    #[test] fn rampa_de_cima_para_baixo() { let im = rampa([0.0; 3], [1.0; 3]); let d = im.data.unwrap(); assert_eq!((d[0], d[63 * 16]), (255, 0)); }
}
