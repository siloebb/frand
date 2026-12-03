//! As partes do personagem: que pecas cada uma tem e o que da para mudar. Tudo vem do Blender, em <corpo>.json (receitas: blender/partes/*.json).
//! Nada aqui conhece "olho" ou "cabelo": parte nova, peca nova e campo novo aparecem sozinhos.
use crate::Estado;
use bevy::{asset::RenderAssetUsages, camera::Hdr, image::{CompressedImageFormats, ImageType}, post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter}, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};
use serde_json::{json, Map, Value};
use std::{collections::{BTreeMap, BTreeSet}, sync::LazyLock};

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Valor { Cor([f32; 3]), Numero(f32), Nada, /** Desenho: qual da lista de opcoes. */ Opcao(usize) }
/// Um campo: uma cor ou um numero. "iris.cima" mora no grupo Iris.
#[derive(Clone, PartialEq)]
pub struct Campo { pub id: String, pub grupo: Vec<String>, pub nome: String, pub tipo: String, pub padrao: Valor, pub liga: [f32; 3], pub faixa: (f32, f32), pub opcoes: Vec<String>, pasta: String, pub alvos: Vec<String>, paleta: bool, pub canal: String, pub segue: String }
#[derive(Clone, PartialEq)] pub struct Variante { pub id: String, pub nome: String, pub cobre: Vec<String>, pub campos: Vec<Campo> }
#[derive(Clone, PartialEq)] pub struct Parte { pub base: String, pub nome: String, pub aba: String, pub lados: bool, pub roupa: bool, pub opcional: bool, pub padrao: String, pub variantes: Vec<Variante> }
#[derive(Clone, PartialEq, Default)] pub struct Catalogo { pub partes: Vec<Parte>, paletas: BTreeMap<String, Paleta> }
/// A imagem de um encaixe: tamanho, lugar de cada cor e as camadas das areas pintadas.
#[derive(Clone, PartialEq)] struct Paleta { lado: usize, celas: BTreeMap<String, [usize; 4]>, pinturas: BTreeMap<String, Vec<Value>> }
/// O que um encaixe (olho_E, boca, calca...) esta usando. Campo que nao estiver em `valores` esta de fabrica.
#[derive(Clone, PartialEq, Debug)] pub struct Uso { pub peca: String, pub valores: BTreeMap<String, Valor> }
pub type Usos = BTreeMap<String, Uso>;

pub fn base(slot: &str) -> &str { slot.split('_').next().unwrap() }
pub fn cor(h: &str) -> Option<[f32; 3]> { let c = LinearRgba::from(Srgba::hex(h).ok()?); Some([c.red, c.green, c.blue]) }
pub fn hexa(c: [f32; 3]) -> String { Srgba::from(LinearRgba::rgb(c[0], c[1], c[2])).to_hex()[..7].to_string() }
fn campo(d: &Value) -> Campo {
    let t = |k: &str| d[k].as_str().unwrap_or("").to_string(); let n = |k: &str| d[k].as_f64().unwrap_or(0.0) as f32; let l = |k: &str| -> Vec<String> { d[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect() };
    let opcoes: Vec<String> = l("opcoes");
    let padrao = match &d["padrao"] { Value::String(x) if t("tipo") == "desenho" => Valor::Opcao(opcoes.iter().position(|o| o == x).expect("desenho")), Value::String(h) => Valor::Cor(cor(h).expect("cor")), Value::Number(_) => Valor::Numero(n("padrao")), _ => Valor::Nada };
    Campo { id: t("id"), grupo: l("grupo"), nome: t("nome"), tipo: t("tipo"), padrao, liga: cor(&t("liga")).unwrap_or_default(), faixa: (n("min"), n("max")), opcoes, pasta: t("pasta"), alvos: l("alvos"), paleta: d["paleta"] == json!(true), canal: t("canal"), segue: t("segue") }
}
impl Variante {
    pub fn ler(v: &Value) -> Self { let t = |k: &str| v[k].as_str().unwrap_or("").to_string(); Self { id: t("id"), nome: t("nome"), cobre: v["cobre"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect(), campos: v["campos"].as_array().into_iter().flatten().map(campo).collect() } }
}
impl Uso {
    pub fn valor(&self, d: &Campo) -> Valor { self.valores.get(&d.id).copied().unwrap_or(d.padrao) }
    pub fn por(&mut self, d: &Campo, v: Valor) { if v == d.padrao { self.valores.remove(&d.id); } else { self.valores.insert(d.id.clone(), v); } }
}
impl Parte {
    pub fn slots(&self) -> Vec<String> { if self.lados { vec![format!("{}_E", self.base), format!("{}_D", self.base)] } else { vec![self.base.clone()] } }
    /// Os campos da peca. Sem peca ("nenhuma"), a cor continua guardada.
    pub fn campos(&self, peca: &str) -> Vec<&Campo> {
        match self.variantes.iter().find(|v| v.id == peca) { Some(v) => v.campos.iter().collect(), None => self.variantes.first().into_iter().flat_map(|v| &v.campos).filter(|d| d.id == "cor").collect() }
    }
    pub fn tem(&self, peca: &str) -> bool { self.roupa && peca == "nenhuma" || self.variantes.iter().any(|v| v.id == peca) }
}
impl Catalogo {
    pub fn ler(partes: &Value, paletas: &Value) -> Self {
        let t = |d: &Value, k: &str| d[k].as_str().unwrap_or("").to_string();
        let variante = Variante::ler;
        Self { partes: partes.as_array().expect("partes").iter().map(|p| Parte { base: t(p, "base"), nome: t(p, "nome"), aba: t(p, "aba"), lados: p["lados"] == json!(true), roupa: p["roupa"] == json!(true), opcional: p["opcional"] == json!(true), padrao: t(p, "padrao"), variantes: p["variantes"].as_array().unwrap().iter().map(variante).collect() }).collect(), paletas: paletas.as_object().expect("paletas").iter().map(|(b, p)| (b.clone(), Paleta { lado: p["lado"].as_u64().unwrap() as usize, celas: serde_json::from_value(p["celas"].clone()).unwrap(), pinturas: serde_json::from_value(p["pinturas"].clone()).unwrap() })).collect() }
    }
    pub fn parte(&self, b: &str) -> Option<&Parte> { self.partes.iter().find(|p| p.base == b) }
    pub fn de_fabrica(&self) -> Usos { self.partes.iter().flat_map(|p| p.slots().into_iter().map(|s| (s, Uso { peca: p.padrao.clone(), valores: default() }))).collect() }
    pub fn veste(&self, u: &mut Usos, b: &str, peca: &str) { for s in self.parte(b).into_iter().flat_map(Parte::slots) { if let Some(x) = u.get_mut(&s) { x.peca = peca.into() } } }
    pub fn campos(&self, u: &Usos, slot: &str) -> Vec<&Campo> { match (self.parte(base(slot)), u.get(slot)) { (Some(p), Some(x)) => p.campos(&x.peca), _ => vec![] } }
    /// A cor que aparece: a do campo ou, desligada, a que ele segue. `None` = o pedaco some.
    fn cor(&self, u: &Usos, pele: [f32; 3], slot: &str, id: &str, voltas: u8) -> Option<[f32; 3]> {
        let d = self.campos(u, slot).into_iter().find(|d| d.id == id)?;
        match u[slot].valor(d) { Valor::Cor(c) => return Some(c), Valor::Numero(_) | Valor::Opcao(_) => return None, Valor::Nada if d.segue.is_empty() || voltas == 0 => return None, _ => {} }
        if d.segue == "pele" { return Some(pele) }
        let (b, k) = d.segue.split_once('.')?; if b.is_empty() { return self.cor(u, pele, slot, k, voltas - 1) }
        let ss = self.parte(b)?.slots(); let lado = slot.rsplit_once('_').map(|x| x.1).unwrap_or("");
        self.cor(u, pele, ss.iter().find(|s| s.ends_with(&format!("_{lado}"))).unwrap_or(&ss[0]), k, voltas - 1)
    }
    /// Quanto esta parte balanca (1 = de fabrica).
    pub fn movimento(&self, u: &Usos, slot: &str) -> f32 { match self.campos(u, slot).into_iter().find(|d| d.canal == "movimento").map(|d| u[slot].valor(d)) { Some(Valor::Numero(n)) => n, _ => 1.0 } }
    /// Pele que some sob o que esta vestido.
    pub fn coberto(&self, u: &Usos) -> Vec<String> { u.iter().filter_map(|(s, x)| self.parte(base(s))?.variantes.iter().find(|v| v.id == x.peca)).flat_map(|v| v.cobre.clone()).collect() }
    /// Pedacos opcionais que nao aparecem (unha sem cor, por exemplo), pelo nome do material.
    pub fn desligados(&self, u: &Usos) -> BTreeSet<String> {
        u.keys().flat_map(|s| self.campos(u, s).into_iter().filter(|d| !d.paleta && d.tipo == "cor_opcional" && d.segue.is_empty() && u[s].valor(d) == Valor::Nada).flat_map(move |d| d.alvos.iter().map(move |m| format!("tecido_{s}+{m}")))).collect()
    }
    /// Material -> como fica.
    pub fn pinturas(&self, u: &Usos, pele: [f32; 3]) -> BTreeMap<String, Pinta> {
        let mut r: BTreeMap<String, Pinta> = BTreeMap::new();
        for (s, x) in u {
            let (campos, pal) = (self.campos(u, s), &self.paletas.get(base(s))); let mut cels = vec![];
            for d in campos.iter().filter(|d| d.canal == "cor") {
                let Some(c) = self.cor(u, pele, s, &d.id, 4) else { continue };
                for m in &d.alvos {
                    if d.paleta { if let Some(l) = pal.and_then(|p| p.celas.get(m)) { cels.push(Cel { lugar: *l, camadas: vec![Camada { forma: Forma::Cheia, cor: c, brilho: 0.0 }] }) } }
                    else { r.insert(if m == "tecido" { format!("tecido_{s}") } else { format!("tecido_{s}+{m}") }, Pinta::Cor(c)); }
                }
            }
            let Some(pal) = pal else { continue };
            let cor = |k: &Value| self.cor(u, pele, s, k.as_str()?, 4); let achado = |k: &Value| campos.iter().find(|d| Some(d.id.as_str()) == k.as_str()).map(|d| (*d, x.valor(d)));
            let num = |k: &Value, sem: f32| if k.is_null() { Some(sem) } else { match achado(k)?.1 { Valor::Numero(n) => Some(n), _ => None } };
            let quatro = |v: &Value| -> [f32; 4] { std::array::from_fn(|i| v[i].as_f64().unwrap_or(0.0) as f32) };
            for (m, cs) in &pal.pinturas { let Some(l) = pal.celas.get(m) else { continue };
                // a camada que usa um campo que a peca nao tem fica de fora
                let camadas: Vec<Camada> = cs.iter().filter_map(|c| { let brilho = num(&c["brilho"], 0.0)?; Some(
                    if c["degrade"].is_array() { Camada { forma: Forma::Degrade(cor(&c["degrade"][0])?), cor: cor(&c["degrade"][1])?, brilho } }
                    else if c["elipse"].is_array() { Camada { forma: Forma::Elipse(quatro(&c["elipse"]), false), cor: cor(&c["cor"])?, brilho } }
                    else if c["fora"].is_array() { Camada { forma: Forma::Elipse(quatro(&c["fora"]), true), cor: cor(&c["cor"])?, brilho } }
                    else { let (d, Valor::Opcao(i)) = achado(&c["desenho"])? else { return None }; if d.opcoes[i] == "nenhum" { return None } let mut em = quatro(&c["em"]); let e = num(&c["escala"], 1.0)?; em[2] *= e; em[3] *= e; Camada { forma: Forma::Desenho(format!("{}/{}", d.pasta, d.opcoes[i]), em), cor: cor(&c["cor"])?, brilho } }) }).collect();
                if !camadas.is_empty() { cels.push(Cel { lugar: *l, camadas }) }
            }
            if !cels.is_empty() { r.insert(format!("paleta_{s}"), Pinta::Paleta(pal.lado, cels)); }
        }
        r
    }
    /// Roda a cada quadro: so olha os numeros de brilho, sem pintar nada.
    pub fn brilha(&self, u: &Usos) -> bool {
        u.iter().any(|(s, x)| self.paletas.get(base(s)).is_some_and(|p| p.pinturas.values().flatten().filter_map(|c| c["brilho"].as_str()).any(|k| self.campos(u, s).iter().any(|d| d.id == k && matches!(x.valor(d), Valor::Numero(n) if n > 0.0)))))
    }
}
/// Uma camada de pintura. Medidas de -1 a 1 dentro da area.
#[derive(Clone, PartialEq, Debug)] pub struct Camada { forma: Forma, cor: [f32; 3], brilho: f32 }
#[derive(Clone, PartialEq, Debug)] pub enum Forma { Cheia, /** cor de baixo */ Degrade([f32; 3]), /** x, y, largura, altura; pintar por fora? */ Elipse([f32; 4], bool), /** arquivo e lugar */ Desenho(String, [f32; 4]) }
/// Um pedaco da paleta e o que esta pintado nele, de tras para a frente.
#[derive(Clone, PartialEq, Debug)] pub struct Cel { lugar: [usize; 4], camadas: Vec<Camada> }
#[derive(Clone, PartialEq, Debug)] pub enum Pinta { Cor([f32; 3]), Paleta(usize, Vec<Cel>) }
impl Pinta { pub fn brilha(&self) -> bool { matches!(self, Pinta::Paleta(_, cs) if cs.iter().any(|c| c.camadas.iter().any(|x| x.brilho > 0.0))) } }
/// Os PNGs de assets/desenhos, lidos uma vez: "iris/raios" -> largura, altura, pontos.
static DESENHOS: LazyLock<BTreeMap<String, (usize, usize, Vec<u8>)>> = LazyLock::new(|| {
    let raiz = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/desenhos"); let mut r = BTreeMap::new();
    for d in std::fs::read_dir(raiz).into_iter().flatten().flatten() { for f in std::fs::read_dir(d.path()).into_iter().flatten().flatten() {
        let (n, p) = (f.file_name().to_string_lossy().to_string(), d.file_name().to_string_lossy().to_string()); let Some(n) = n.strip_suffix(".png") else { continue };
        let lido = std::fs::read(f.path()).ok().and_then(|b| Image::from_buffer(&b, ImageType::Extension("png"), CompressedImageFormats::NONE, true, default(), RenderAssetUsages::default()).ok().and_then(|im| im.convert(TextureFormat::Rgba8UnormSrgb)));
        match lido { Some(im) if im.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb => { let t = im.size(); r.insert(format!("{p}/{n}"), (t.x as usize, t.y as usize, im.data.unwrap_or_default())); } _ => eprintln!("DESENHO com erro: {p}/{n}") }
    } }
    r
});
impl Camada {
    /// Cor (0 a 1, como na tela) e o quanto cobre o ponto (x, y de -1 a 1). A mesma conta esta no Blender (painel_pecas.py, "camada").
    fn ponto(&self, des: Option<&(usize, usize, Vec<u8>)>, x: f32, y: f32, w: f32, h: f32) -> ([f32; 3], f32) {
        let s = |c: [f32; 3]| { let x = Srgba::from(LinearRgba::rgb(c[0], c[1], c[2])); [x.red, x.green, x.blue] };
        match &self.forma {
            Forma::Cheia => (self.cor, 1.0), // ja vem pronta (ver paleta)
            Forma::Degrade(a) => { let (a, z) = (s(*a), self.cor); let t = (((y + 1.0) / 2.0 - 0.15) / 0.7).clamp(0.0, 1.0); let t = t * t * (3.0 - 2.0 * t); (std::array::from_fn(|i| a[i] + (z[i] - a[i]) * t), 1.0) }
            Forma::Elipse([cx, cy, rx, ry], fora) => { let d = (1.0 - (((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2)).sqrt()) * (rx * w).min(ry * h) / 2.0; (self.cor, (if *fora { -d } else { d } + 0.5).clamp(0.0, 1.0)) }
            Forma::Desenho(_, [cx, cy, rx, ry]) => {
                let Some((dw, dh, px)) = des else { return (self.cor, 0.0) }; let (u, v) = ((x - cx) / rx, (y - cy) / ry); if u.abs() > 1.0 || v.abs() > 1.0 { return (self.cor, 0.0) }
                let (fx, fy) = (((u + 1.0) / 2.0 * *dw as f32 - 0.5).clamp(0.0, (dw - 1) as f32), ((v + 1.0) / 2.0 * *dh as f32 - 0.5).clamp(0.0, (dh - 1) as f32)); let (i, j) = (fx as usize, fy as usize); let (i2, j2) = ((i + 1).min(dw - 1), (j + 1).min(dh - 1)); let (fx, fy) = (fx - i as f32, fy - j as f32);
                let p = |i: usize, j: usize, q: usize| px[((dh - 1 - j) * dw + i) * 4 + q] as f32 / 255.0; // no arquivo a primeira linha e a de cima
                let q = |q: usize| (p(i, j, q) * (1.0 - fx) + p(i2, j, q) * fx) * (1.0 - fy) + (p(i, j2, q) * (1.0 - fx) + p(i2, j2, q) * fx) * fy;
                ([q(0) * self.cor[0], q(1) * self.cor[1], q(2) * self.cor[2]], q(3))
            }
        }
    }
}
/// A paleta de um encaixe e so a parte que brilha. No alfa da primeira: quanto brilha (o cel shading usa).
pub fn paleta(lado: usize, cs: &[Cel]) -> (Image, Image) {
    let s = |c: [f32; 3]| { let x = Srgba::from(LinearRgba::rgb(c[0], c[1], c[2])); [x.red, x.green, x.blue] }; let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    let (mut cor, mut luz) = (vec![255u8; lado * lado * 4], vec![0u8; lado * lado * 4]);
    for p in cor.chunks_exact_mut(4) { p[3] = 0 } for p in luz.chunks_exact_mut(4) { p[3] = 255 }
    for c in cs {
        let [x0, y0, w, h] = c.lugar; let camadas: Vec<(Camada, Option<&(usize, usize, Vec<u8>)>)> = c.camadas.iter().map(|k| (Camada { cor: s(k.cor), ..k.clone() }, if let Forma::Desenho(n, _) = &k.forma { DESENHOS.get(n) } else { None })).collect();
        for j in 0..h { for i in 0..w {
            let (x, y) = ((i as f32 + 0.5) / w as f32 * 2.0 - 1.0, (j as f32 + 0.5) / h as f32 * 2.0 - 1.0); let (mut k, mut br) = ([1.0f32; 3], 0.0f32);
            for (c, d) in &camadas { let (q, a) = c.ponto(*d, x, y, w as f32, h as f32); for n in 0..3 { k[n] += (q[n] - k[n]) * a } br += (c.brilho - br) * a }
            let o = ((lado - 1 - y0 - j) * lado + x0 + i) * 4; for n in 0..3 { cor[o + n] = b(k[n]) } cor[o + 3] = b(br);
            if br > 0.0 { let l = LinearRgba::from(Srgba::rgb(k[0], k[1], k[2])) * br; let l = s([l.red, l.green, l.blue]); for n in 0..3 { luz[o + n] = b(l[n]) } }
        } }
    }
    (imagem(lado, cor, 8), imagem(lado, luz, 8))
}
/// A textura de uma peca com versoes menores. So quadrada e de lado 2, 4, 8... (o importador deixa assim).
pub fn com_menores(im: &Image) -> Option<Image> {
    let t = im.size(); let px = im.data.clone()?;
    if t.x != t.y || !t.x.is_power_of_two() || im.texture_descriptor.format != TextureFormat::Rgba8UnormSrgb || px.len() != (t.x * t.y * 4) as usize { return None }
    let mut r = imagem(t.x as usize, px, 1); let mut s = bevy::image::ImageSamplerDescriptor::linear(); s.set_address_mode(bevy::image::ImageAddressMode::Repeat); r.sampler = bevy::image::ImageSampler::Descriptor(s); Some(r)
}
/// Com versoes menores (de longe nao cintila). Para quando um pedaco (na paleta, um quadradinho: 1/8 do lado) teria menos de 4 pontos.
fn imagem(lado: usize, px: Vec<u8>, pedacos: usize) -> Image {
    let (mut todos, mut nivel, mut l, mut n) = (px.clone(), px, lado, 1u32);
    while l / 2 / pedacos >= 4 {
        let m = l / 2; let mut v = vec![0u8; m * m * 4];
        for j in 0..m { for i in 0..m { for q in 0..4 { let p = |a: usize, b: usize| nivel[((j * 2 + b) * l + i * 2 + a) * 4 + q] as u32; v[(j * m + i) * 4 + q] = ((p(0, 0) + p(1, 0) + p(0, 1) + p(1, 1) + 2) / 4) as u8 } } }
        todos.extend(&v); nivel = v; l = m; n += 1;
    }
    let mut im = Image::new_uninit(Extent3d { width: lado as u32, height: lado as u32, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    im.texture_descriptor.mip_level_count = n; im.data = Some(todos); im.sampler = bevy::image::ImageSampler::linear(); im
}
// ---------- na ficha: {"olho": {"peca": ..., "iris": {"cima": ...}}}, ou "olho_E" e "olho_D" quando os lados sao diferentes. So o que nao esta de fabrica ----------
fn escreve_um(cat: &Catalogo, u: &Usos, s: &str) -> Value {
    let mut j = json!({ "peca": u[s].peca });
    for d in cat.campos(u, s) {
        let v = match (u[s].valor(d), d.padrao) {
            (Valor::Cor(a), Valor::Cor(b)) if hexa(a) == hexa(b) => continue, (Valor::Cor(a), _) => json!(hexa(a)),
            (Valor::Numero(a), Valor::Numero(b)) if (a - b).abs() < 0.0005 => continue, (Valor::Numero(a), _) => json!((a as f64 * 1000.0).round() / 1000.0),
            (Valor::Opcao(a), b) => if b == Valor::Opcao(a) { continue } else { json!(d.opcoes[a]) },
            (Valor::Nada, Valor::Nada) => continue, (Valor::Nada, _) => Value::Null,
        };
        let mut x = &mut j; let ids: Vec<&str> = d.id.split('.').collect(); for g in &ids[..ids.len() - 1] { if x.get(g).is_none() { x[*g] = json!({}) } x = &mut x[*g]; } x[ids[ids.len() - 1]] = v;
    }
    j
}
pub fn escreve(cat: &Catalogo, u: &Usos) -> Value {
    let mut r = Map::new();
    for p in &cat.partes {
        if p.opcional && u[&p.base].peca == "nenhuma" { continue }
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
            let v = if y.is_null() && d.tipo == "cor_opcional" { Some(Valor::Nada) } else if d.tipo == "numero" { y.as_f64().map(|n| { let n = n as f32; if n < d.faixa.0 || n > d.faixa.1 { avisos.push(format!("{s}.{} fora da faixa", d.id)) } Valor::Numero(n.clamp(d.faixa.0, d.faixa.1)) }) } else if d.tipo == "desenho" { d.opcoes.iter().position(|o| y.as_str() == Some(o)).map(Valor::Opcao) } else { y.as_str().and_then(cor).map(Valor::Cor) };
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
        let cheia = |cor| Camada { forma: Forma::Cheia, cor, brilho: 0.0 };
        let (a, l) = paleta(64, &[Cel { lugar: [0, 0, 32, 64], camadas: vec![Camada { forma: Forma::Degrade([0.0; 3]), cor: [1.0; 3], brilho: 1.0 }] }, Cel { lugar: [32, 8, 8, 8], camadas: vec![cheia([1.0, 0.0, 0.0])] }]);
        let (a, l) = (a.data.unwrap(), l.data.unwrap()); let px = |d: &[u8], x: usize, y: usize| { let o = ((63 - y) * 64 + x) * 4; [d[o], d[o + 1], d[o + 2], d[o + 3]] };
        assert_eq!(px(&a, 5, 63), [255, 255, 255, 255]); assert_eq!(px(&a, 5, 0), [0, 0, 0, 255]); assert_eq!(px(&a, 33, 9), [255, 0, 0, 0]); assert_eq!(px(&l, 33, 9), [0, 0, 0, 255]); assert_eq!(px(&l, 5, 63), [255; 4]); assert_eq!(px(&a, 33, 7), [255, 255, 255, 0]);
        assert_eq!(a.len(), (64 * 64 + 32 * 32) * 4); assert_eq!(paleta(256, &[]).0.texture_descriptor.mip_level_count, 4);
    }
    #[test] fn camadas_uma_sobre_a_outra() {
        let k = |forma, cor| Camada { forma, cor, brilho: 0.0 }; let (a, _) = paleta(64, &[Cel { lugar: [0, 0, 64, 64], camadas: vec![k(Forma::Cheia, [0.0, 0.0, 1.0]), k(Forma::Elipse([0.0, 0.0, 0.5, 0.5], false), [1.0, 0.0, 0.0]), k(Forma::Elipse([0.0, 0.0, 0.9, 0.9], true), [0.0, 1.0, 0.0]), k(Forma::Desenho("pupila/redonda".into(), [0.0, 0.0, 0.2, 0.2]), [1.0; 3])] }]);
        let a = a.data.unwrap(); let px = |x: usize, y: usize| { let o = ((63 - y) * 64 + x) * 4; [a[o], a[o + 1], a[o + 2]] };
        assert_eq!(px(32, 32), [255; 3]); assert_eq!(px(42, 32), [255, 0, 0]); assert_eq!(px(54, 32), [0, 0, 255]); assert_eq!(px(0, 0), [0, 255, 0]);
    }
    #[test] fn todo_desenho_da_lista_existe() { for p in &cat().partes { for v in &p.variantes { for d in v.campos.iter().filter(|d| d.tipo == "desenho") { for o in d.opcoes.iter().filter(|o| *o != "nenhum") { assert!(DESENHOS.contains_key(&format!("{}/{o}", d.pasta)), "{o}") } } } } }
    #[test] fn desenho_vai_na_ficha() { let (u, a) = lido(json!({"olho": {"peca": "anime", "iris": {"desenho": "raios"}, "pupila": {"forma": "gato", "tamanho": 1.3}}})); assert!(a.is_empty(), "{a:?}"); assert_eq!(escreve(&cat(), &u)["olho"], json!({"peca": "anime", "iris": {"desenho": "raios"}, "pupila": {"forma": "gato", "tamanho": 1.3}})); assert_eq!(lido(json!({"olho": {"pupila": {"forma": "dragao"}}})).1.len(), 2); }
}
