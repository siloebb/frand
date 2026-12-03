//! As partes do personagem: que pecas cada uma tem e o que da para mudar. Tudo vem do Blender, em <corpo>.json (receitas: blender/partes/*.json).
//! Nada aqui conhece "olho" ou "cabelo": parte nova, peca nova e campo novo aparecem sozinhos.
use crate::Estado;
use bevy::{asset::RenderAssetUsages, camera::Hdr, post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter}, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Valor { Cor([f32; 3]), Numero(f32), Nada }
/// Um campo: uma cor ou um numero. "iris.cima" mora no grupo Iris.
#[derive(Clone, PartialEq)]
pub struct Campo { pub id: String, pub grupo: Vec<String>, pub nome: String, pub tipo: String, pub padrao: Valor, pub liga: [f32; 3], pub faixa: (f32, f32), alvos: Vec<String>, paleta: bool, pub canal: String, segue: String }
#[derive(Clone, PartialEq)] pub struct Variante { pub id: String, pub nome: String, pub cobre: Vec<String>, pub campos: Vec<Campo> }
#[derive(Clone, PartialEq)] pub struct Parte { pub base: String, pub nome: String, pub aba: String, pub lados: bool, pub roupa: bool, pub padrao: String, pub variantes: Vec<Variante> }
#[derive(Clone, PartialEq, Default)] pub struct Catalogo { pub partes: Vec<Parte>, paletas: BTreeMap<String, BTreeMap<String, [usize; 4]>> }
/// O que um encaixe (olho_E, boca, calca...) esta usando. Campo que nao estiver em `valores` esta de fabrica.
#[derive(Clone, PartialEq, Debug)] pub struct Uso { pub peca: String, pub valores: BTreeMap<String, Valor> }
pub type Usos = BTreeMap<String, Uso>;

pub fn base(slot: &str) -> &str { slot.split('_').next().unwrap() }
pub fn cor(h: &str) -> Option<[f32; 3]> { let c = LinearRgba::from(Srgba::hex(h).ok()?); Some([c.red, c.green, c.blue]) }
pub fn hexa(c: [f32; 3]) -> String { Srgba::from(LinearRgba::rgb(c[0], c[1], c[2])).to_hex()[..7].to_string() }
fn campo(d: &Value) -> Campo {
    let t = |k: &str| d[k].as_str().unwrap_or("").to_string(); let n = |k: &str| d[k].as_f64().unwrap_or(0.0) as f32; let l = |k: &str| d[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
    let padrao = match &d["padrao"] { Value::String(h) => Valor::Cor(cor(h).expect("cor")), Value::Number(_) => Valor::Numero(n("padrao")), _ => Valor::Nada };
    Campo { id: t("id"), grupo: l("grupo"), nome: t("nome"), tipo: t("tipo"), padrao, liga: cor(&t("liga")).unwrap_or_default(), faixa: (n("min"), n("max")), alvos: l("alvos"), paleta: d["paleta"] == json!(true), canal: t("canal"), segue: t("segue") }
}
impl Uso {
    pub fn valor(&self, d: &Campo) -> Valor { self.valores.get(&d.id).copied().unwrap_or(d.padrao) }
    pub fn por(&mut self, d: &Campo, v: Valor) { if v == d.padrao { self.valores.remove(&d.id); } else { self.valores.insert(d.id.clone(), v); } }
}
impl Parte {
    pub fn slots(&self) -> Vec<String> { if self.lados { vec![format!("{}_E", self.base), format!("{}_D", self.base)] } else { vec![self.base.clone()] } }
    /// Os campos da peca. Sem peca ("nenhuma"), a cor continua guardada.
    pub fn campos(&self, peca: &str) -> Vec<&Campo> {
        match self.variantes.iter().find(|v| v.id == peca) { Some(v) => v.campos.iter().collect(), None => self.variantes[0].campos.iter().filter(|d| d.id == "cor").collect() }
    }
    pub fn tem(&self, peca: &str) -> bool { self.roupa && peca == "nenhuma" || self.variantes.iter().any(|v| v.id == peca) }
}
impl Catalogo {
    pub fn ler(partes: &Value, paletas: &Value) -> Self {
        let t = |d: &Value, k: &str| d[k].as_str().unwrap_or("").to_string();
        let variante = |v: &Value| Variante { id: t(v, "id"), nome: t(v, "nome"), cobre: v["cobre"].as_array().into_iter().flatten().map(|x| x.as_str().unwrap().to_string()).collect(), campos: v["campos"].as_array().unwrap().iter().map(campo).collect() };
        Self { partes: partes.as_array().expect("partes").iter().map(|p| Parte { base: t(p, "base"), nome: t(p, "nome"), aba: t(p, "aba"), lados: p["lados"] == json!(true), roupa: p["roupa"] == json!(true), padrao: t(p, "padrao"), variantes: p["variantes"].as_array().unwrap().iter().map(variante).collect() }).collect(), paletas: serde_json::from_value(paletas.clone()).expect("paletas") }
    }
    pub fn parte(&self, b: &str) -> Option<&Parte> { self.partes.iter().find(|p| p.base == b) }
    pub fn de_fabrica(&self) -> Usos { self.partes.iter().flat_map(|p| p.slots().into_iter().map(|s| (s, Uso { peca: p.padrao.clone(), valores: default() }))).collect() }
    pub fn veste(&self, u: &mut Usos, b: &str, peca: &str) { for s in self.parte(b).into_iter().flat_map(Parte::slots) { if let Some(x) = u.get_mut(&s) { x.peca = peca.into() } } }
    pub fn campos(&self, u: &Usos, slot: &str) -> Vec<&Campo> { match (self.parte(base(slot)), u.get(slot)) { (Some(p), Some(x)) => p.campos(&x.peca), _ => vec![] } }
    /// A cor que aparece: a do campo ou, desligada, a que ele segue. `None` = o pedaco some.
    fn cor(&self, u: &Usos, pele: [f32; 3], slot: &str, id: &str, voltas: u8) -> Option<[f32; 3]> {
        let d = self.campos(u, slot).into_iter().find(|d| d.id == id)?;
        match u[slot].valor(d) { Valor::Cor(c) => return Some(c), Valor::Numero(_) => return None, Valor::Nada if d.segue.is_empty() || voltas == 0 => return None, _ => {} }
        if d.segue == "pele" { return Some(pele) }
        let (b, k) = d.segue.split_once('.')?; if b.is_empty() { return self.cor(u, pele, slot, k, voltas - 1) }
        let ss = self.parte(b)?.slots(); let lado = slot.rsplit_once('_').map(|x| x.1).unwrap_or("");
        self.cor(u, pele, ss.iter().find(|s| s.ends_with(&format!("_{lado}"))).unwrap_or(&ss[0]), k, voltas - 1)
    }
    /// Quanto esta parte balanca (1 = de fabrica).
    pub fn movimento(&self, u: &Usos, slot: &str) -> f32 { match self.campos(u, slot).into_iter().find(|d| d.canal == "movimento").map(|d| u[slot].valor(d)) { Some(Valor::Numero(n)) => n, _ => 1.0 } }
    pub fn brilha(&self, u: &Usos) -> bool { u.iter().any(|(s, x)| self.campos(u, s).iter().any(|d| d.canal == "brilho" && matches!(x.valor(d), Valor::Numero(n) if n > 0.0))) }
    /// Pele que some sob o que esta vestido.
    pub fn coberto(&self, u: &Usos) -> Vec<String> { u.iter().filter_map(|(s, x)| self.parte(base(s))?.variantes.iter().find(|v| v.id == x.peca)).flat_map(|v| v.cobre.clone()).collect() }
    /// Pedacos opcionais que nao aparecem (unha sem cor, por exemplo), pelo nome do material.
    pub fn desligados(&self, u: &Usos) -> BTreeSet<String> {
        u.keys().flat_map(|s| self.campos(u, s).into_iter().filter(|d| !d.paleta && d.tipo == "cor_opcional" && d.segue.is_empty() && u[s].valor(d) == Valor::Nada).flat_map(move |d| d.alvos.iter().map(move |m| format!("tecido_{s}+{m}")))).collect()
    }
    /// Material -> como fica.
    pub fn pinturas(&self, u: &Usos, pele: [f32; 3]) -> BTreeMap<String, Pinta> {
        let mut r: BTreeMap<String, Pinta> = BTreeMap::new();
        for (s, x) in u { for d in self.campos(u, s) {
            if d.canal == "movimento" { continue }
            let c = if let Valor::Numero(n) = x.valor(d) { [n; 3] } else { match self.cor(u, pele, s, &d.id, 4) { Some(c) => c, None => continue } };
            for m in &d.alvos {
                if !d.paleta { r.insert(if m == "tecido" { format!("tecido_{s}") } else { format!("tecido_{s}+{m}") }, Pinta::Cor(c)); continue }
                let Pinta::Paleta(cs) = r.entry(format!("paleta_{s}")).or_insert(Pinta::Paleta(vec![])) else { continue }; let lugar = self.paletas[base(s)][m];
                let i = cs.iter().position(|c| c.lugar == lugar).unwrap_or_else(|| { cs.push(Cel { lugar, baixo: [1.0; 3], cima: [1.0; 3], brilho: 0.0 }); cs.len() - 1 });
                match d.canal.as_str() { "cima" => cs[i].cima = c, "baixo" => cs[i].baixo = c, "brilho" => cs[i].brilho = c[0], _ => { cs[i].cima = c; cs[i].baixo = c } }
            }
        } }
        r
    }
}
/// Um pedaco da paleta: uma cor (cima = baixo) ou um degrade.
#[derive(Clone, PartialEq, Debug)] pub struct Cel { lugar: [usize; 4], baixo: [f32; 3], cima: [f32; 3], brilho: f32 }
impl Cel { pub fn brilha(&self) -> bool { self.brilho > 0.0 } }
#[derive(Clone, PartialEq, Debug)] pub enum Pinta { Cor([f32; 3]), Paleta(Vec<Cel>) }
const LADO: usize = 64;
/// A paleta de um encaixe e so a parte que brilha. No alfa da primeira: quanto brilha (o cel shading usa). A mesma conta esta no Blender (painel_pecas.py, "pintar_paleta").
pub fn paleta(cs: &[Cel]) -> (Image, Image) {
    let s = |c: [f32; 3]| { let x = Srgba::from(LinearRgba::rgb(c[0], c[1], c[2])); [x.red, x.green, x.blue] }; let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    let (mut cor, mut luz) = (vec![255u8; LADO * LADO * 4], vec![0u8; LADO * LADO * 4]);
    for p in cor.chunks_exact_mut(4) { p[3] = 0 } for p in luz.chunks_exact_mut(4) { p[3] = 255 }
    for c in cs { let ([x, y, w, h], a, z) = (c.lugar, s(c.baixo), s(c.cima)); for j in 0..h {
        let t = (((j as f32 + 0.5) / h as f32 - 0.15) / 0.7).clamp(0.0, 1.0); let t = t * t * (3.0 - 2.0 * t); let k: [f32; 3] = std::array::from_fn(|i| a[i] + (z[i] - a[i]) * t);
        let l = { let x = LinearRgba::from(Srgba::rgb(k[0], k[1], k[2])) * c.brilho; s([x.red, x.green, x.blue]) };
        for i in x..x + w { let o = ((LADO - 1 - y - j) * LADO + i) * 4; // na imagem a primeira linha e a de cima
            for q in 0..3 { cor[o + q] = b(k[q]); luz[o + q] = b(l[q]) } cor[o + 3] = b(c.brilho) }
    } }
    let im = |px: Vec<u8>| { let mut im = Image::new(Extent3d { width: LADO as u32, height: LADO as u32, depth_or_array_layers: 1 }, TextureDimension::D2, px, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default()); im.sampler = bevy::image::ImageSampler::linear(); im };
    (im(cor), im(luz))
}
// ---------- na ficha: {"olho": {"peca": ..., "iris": {"cima": ...}}}, ou "olho_E" e "olho_D" quando os lados sao diferentes. So o que nao esta de fabrica ----------
fn escreve_um(cat: &Catalogo, u: &Usos, s: &str) -> Value {
    let mut j = json!({ "peca": u[s].peca });
    for d in cat.campos(u, s) {
        let v = match (u[s].valor(d), d.padrao) {
            (Valor::Cor(a), Valor::Cor(b)) if hexa(a) == hexa(b) => continue, (Valor::Cor(a), _) => json!(hexa(a)),
            (Valor::Numero(a), Valor::Numero(b)) if (a - b).abs() < 0.0005 => continue, (Valor::Numero(a), _) => json!((a as f64 * 1000.0).round() / 1000.0),
            (Valor::Nada, Valor::Nada) => continue, (Valor::Nada, _) => Value::Null,
        };
        let mut x = &mut j; let ids: Vec<&str> = d.id.split('.').collect(); for g in &ids[..ids.len() - 1] { if x.get(g).is_none() { x[*g] = json!({}) } x = &mut x[*g]; } x[ids[ids.len() - 1]] = v;
    }
    j
}
pub fn escreve(cat: &Catalogo, u: &Usos) -> Value {
    let mut r = Map::new();
    for p in &cat.partes {
        let ss = p.slots(); let js: Vec<Value> = ss.iter().map(|s| escreve_um(cat, u, s)).collect();
        if js.iter().all(|x| *x == js[0]) { r.insert(p.base.clone(), js[0].clone()); } else { for (s, x) in ss.into_iter().zip(js) { r.insert(s, x); } }
    }
    Value::Object(r)
}
fn junta(a: &mut Value, b: &Value) { match (a, b) { (Value::Object(a), Value::Object(b)) => for (k, v) in b { junta(a.entry(k.clone()).or_insert(Value::Null), v) }, (a, b) => *a = b.clone() } }
fn ids(j: &Value, antes: &str, r: &mut Vec<String>) { for (k, v) in j.as_object().into_iter().flatten() { if v.is_object() { ids(v, &format!("{antes}{k}."), r) } else { r.push(format!("{antes}{k}")) } } }
/// O que faltar fica de fabrica; o que nao existir e ignorado e vira aviso.
pub fn le(cat: &Catalogo, j: Option<&Value>, avisos: &mut Vec<String>) -> Usos {
    let mut u = cat.de_fabrica(); let vazio = json!({}); let j = j.filter(|x| x.is_object()).unwrap_or(&vazio);
    for k in j.as_object().unwrap().keys() { if cat.parte(k).is_none() && !u.contains_key(k) { avisos.push(format!("parte '{k}' nao existe")) } }
    for p in &cat.partes { for s in p.slots() {
        let mut x = json!({}); for k in [&p.base, &s] { if let Some(y) = j.get(k).filter(|y| y.is_object()) { junta(&mut x, y) } }
        let uso = u.get_mut(&s).unwrap();
        if let Some(v) = x.as_object_mut().unwrap().remove("peca") { let v = v.as_str().unwrap_or(""); if p.tem(v) { uso.peca = v.into() } else { avisos.push(format!("{s} '{v}' nao existe")) } }
        let cs = p.campos(&uso.peca).into_iter().cloned().collect::<Vec<_>>(); let mut tem = vec![]; ids(&x, "", &mut tem);
        for k in &tem { if !cs.iter().any(|d| &d.id == k) { avisos.push(format!("'{s}.{k}' nao vale para {}", uso.peca)) } }
        for d in &cs {
            let Some(y) = x.pointer(&format!("/{}", d.id.replace('.', "/"))) else { continue };
            let v = if y.is_null() && d.tipo == "cor_opcional" { Some(Valor::Nada) } else if d.tipo == "numero" { y.as_f64().map(|n| { let n = n as f32; if n < d.faixa.0 || n > d.faixa.1 { avisos.push(format!("{s}.{} fora da faixa", d.id)) } Valor::Numero(n.clamp(d.faixa.0, d.faixa.1)) }) } else { y.as_str().and_then(cor).map(Valor::Cor) };
            match v { Some(v) => uso.por(d, v), None => avisos.push(format!("{s}.{} com erro", d.id)) }
        }
    } }
    u
}
/// O clarao em volta do que brilha so liga quando alguma coisa brilha: sem brilho, a imagem fica igual a de sempre.
pub fn clarao(mut c: Commands, est: Res<Estado>, med: Res<crate::Medidas>, cams: Query<(Entity, Has<Bloom>), With<crate::Olhar>>) {
    let brilha = med.cat.brilha(&est.partes);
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
    fn cat() -> Catalogo { crate::Medidas::ler(&crate::CORPOS).cat }
    fn lido(j: Value) -> (Usos, Vec<String>) { let mut a = vec![]; (le(&cat(), Some(&j), &mut a), a) }
    #[test] fn vai_e_volta() {
        let c = cat(); let quer = json!({"olho_E": {"peca": "bravo", "iris": {"baixo": "#FF8800", "incandescencia": 0.5}}, "olho_D": {"peca": "anime"}, "mao": {"peca": "padrao", "unha": "#FF0000"}, "cabelo-tras": {"peca": "twintails", "movimento": 1.7, "elastico": {"cor": "#00FF00"}}, "sobrancelha": {"peca": "normal", "cor": null}});
        let (u, a) = lido(quer.clone()); assert!(a.is_empty(), "{a:?}"); let e = escreve(&c, &u); for (k, v) in quer.as_object().unwrap() { assert_eq!(&e[k], v, "{k}") } assert_eq!(le(&c, Some(&e), &mut vec![]), u);
        for (_, v) in escreve(&c, &c.de_fabrica()).as_object().unwrap() { assert_eq!(v.as_object().unwrap().len(), 1, "de fabrica so guarda a peca: {v}") }
    }
    #[test] fn lado_por_cima_do_par() { let (u, a) = lido(json!({"olho": {"peca": "redondo", "iris": {"cima": "#FF0000"}}, "olho_D": {"iris": {"cima": "#0000FF"}}})); assert!(a.is_empty()); assert_eq!((u["olho_E"].peca.as_str(), u["olho_D"].peca.as_str()), ("redondo", "redondo")); assert_eq!(u["olho_D"].valores["iris.cima"], Valor::Cor([0.0, 0.0, 1.0])); assert_eq!(u["olho_E"].valores["iris.cima"], Valor::Cor([1.0, 0.0, 0.0])); }
    #[test] fn ruim_avisa() { let (u, a) = lido(json!({"asa": {}, "olho": {"peca": "laser", "iris": {"cima": "zz", "incandescencia": 9, "x": 1}}, "pe_E": {"unha": "#FF0000"}, "boca": 3})); assert_eq!(a.len(), 10, "{a:?}"); assert_eq!(u["olho_E"].peca, "anime"); assert_eq!(u["olho_E"].valores["iris.incandescencia"], Valor::Numero(1.0)); }
    #[test] fn cada_peca_so_mostra_o_que_tem() {
        let c = cat(); let ids = |b: &str, v: &str| c.parte(b).unwrap().campos(v).iter().map(|d| d.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids("cabelo-tras", "curto"), ["cor"]); assert_eq!(ids("cabelo-tras", "rabo"), ["cor", "movimento"]); assert_eq!(ids("cabelo-tras", "twintails"), ["cor", "movimento", "elastico.cor"]); assert_eq!(ids("calca", "saia"), ["cor", "movimento"]); assert_eq!(ids("calca", "calca"), ["cor"]);
        assert_eq!(ids("mao", "padrao"), ["unha"]); assert_eq!(ids("mao", "gancho"), ["pintura"]); assert!(ids("olho", "liso").is_empty() && ids("boca", "lisa").is_empty()); assert_eq!(ids("luva", "nenhuma"), ["cor"]);
    }
    #[test] fn segue_outra_cor() {
        let c = cat(); let mut u = c.de_fabrica(); let pele = [0.1, 0.2, 0.3]; let p = |u: &Usos, m: &str| c.pinturas(u, pele).get(m).cloned();
        u.get_mut("cabelo-base").unwrap().valores.insert("cor".into(), Valor::Cor([1.0, 0.0, 0.0])); assert_eq!(p(&u, "tecido_cabelo-tras"), Some(Pinta::Cor([1.0, 0.0, 0.0])));
        u.get_mut("cabelo-base").unwrap().peca = "nenhuma".into(); assert_eq!(p(&u, "tecido_cabelo-tras"), Some(Pinta::Cor([1.0, 0.0, 0.0])));
        let s = u.get_mut("sobrancelha_D").unwrap(); s.valores.insert("cor".into(), Valor::Nada); assert_eq!(p(&u, "tecido_sobrancelha_D"), Some(Pinta::Cor([1.0, 0.0, 0.0]))); assert_ne!(p(&u, "tecido_sobrancelha_E"), p(&u, "tecido_sobrancelha_D"));
        u.get_mut("mao_E").unwrap().peca = "gancho".into(); assert_eq!(p(&u, "tecido_mao_E+peca"), Some(Pinta::Cor(pele)));
    }
    #[test] fn unha_sem_cor_some() { let c = cat(); let mut u = c.de_fabrica(); assert!(c.desligados(&u).contains("tecido_mao_E+unha")); u.get_mut("mao_E").unwrap().valores.insert("unha".into(), Valor::Cor([1.0, 0.0, 0.0])); let f = c.desligados(&u); assert!(!f.contains("tecido_mao_E+unha") && f.contains("tecido_mao_D+unha")); }
    #[test] fn paleta_pinta_no_lugar() {
        let (a, l) = paleta(&[Cel { lugar: [0, 0, 32, 64], baixo: [0.0; 3], cima: [1.0; 3], brilho: 1.0 }, Cel { lugar: [32, 8, 8, 8], baixo: [1.0, 0.0, 0.0], cima: [1.0, 0.0, 0.0], brilho: 0.0 }]);
        let (a, l) = (a.data.unwrap(), l.data.unwrap()); let px = |d: &[u8], x: usize, y: usize| { let o = ((63 - y) * 64 + x) * 4; [d[o], d[o + 1], d[o + 2], d[o + 3]] };
        assert_eq!(px(&a, 5, 63), [255, 255, 255, 255]); assert_eq!(px(&a, 5, 0), [0, 0, 0, 255]); assert_eq!(px(&a, 33, 9), [255, 0, 0, 0]); assert_eq!(px(&l, 33, 9), [0, 0, 0, 255]); assert_eq!(px(&l, 5, 63), [255; 4]); assert_eq!(px(&a, 33, 7), [255, 255, 255, 0]);
    }
}
