//! Controles de corpo. So le <corpo>.json (feito no Blender, ver blender/scripts/medidas.py) e mexe nos ossos.
use bevy::prelude::*;
use std::collections::BTreeMap;

type Eixos = [Vec<String>; 3];
/// Uma roupa: qual e a de fabrica, a cor, e a pele que cada variante esconde.
#[derive(Clone, PartialEq)]
pub struct Roupa { pub padrao: String, pub cor: [f32; 3], pub cobre: BTreeMap<String, Vec<String>> }
#[derive(Resource, Clone, PartialEq)]
pub struct Medidas {
    pub faixa: Vec<(String, f32, f32)>,
    pub valor: BTreeMap<String, f32>,
    pub roupas: BTreeMap<String, Roupa>,
    pub penteados: BTreeMap<String, BTreeMap<String, String>>, // cabelos prontos: que variante cada parte usa
    pub props: Vec<crate::propriedade::Def>,
    pub expressoes: crate::expressao::Expressoes,
    pub mascara: Vec<String>, // ordem das roupas no mapa "cobre" do corpo
    escala: BTreeMap<String, Eixos>,
    desloca: BTreeMap<String, Eixos>,
    raiz: String, quadril: String,
    altura: BTreeMap<String, [f32; 4]>, // por corpo: total, fixo, perna, pe
}
/// Osso que os controles mexem, com a posicao de fabrica.
#[derive(Component)] pub struct Osso { nome: String, escala: Vec3, lugar: Vec3, altura: [f32; 4] }

impl Medidas {
    /// Os corpos usam os mesmos controles; so a altura do quadril e propria de cada um.
    pub fn ler(corpos: &[(&str, &str)]) -> Self {
        let mut m = Self::um(corpos[0].1);
        for (nome, txt) in corpos {
            let o = Self::um(txt); assert!(o.roupas == m.roupas && o.mascara == m.mascara && o.penteados == m.penteados && o.expressoes == m.expressoes && o.props == m.props && o.escala == m.escala && o.desloca == m.desloca && o.faixa == m.faixa, "controles diferentes no corpo {nome}");
            m.altura.insert(nome.to_string(), o.altura[""]);
        }
        m
    }
    fn um(txt: &str) -> Self {
        let j: serde_json::Value = serde_json::from_str(txt).expect("arquivo de medidas");
        let mapa = |k: &str| j[k].as_object().unwrap().iter().map(|(n, e)| {
            let eixo = |i: usize| e[i].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
            (n.clone(), [eixo(0), eixo(1), eixo(2)])
        }).collect();
        let faixa: Vec<_> = j["controles"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v["min"].as_f64().unwrap() as f32, v["max"].as_f64().unwrap() as f32)).collect();
        let txt = |v: &serde_json::Value| v.as_str().unwrap().to_string();
        let roupas = j["roupas"].as_object().unwrap().iter().map(|(b, r)| {
            let c = LinearRgba::from(Srgba::hex(txt(&r["cor"])).unwrap());
            let cobre = r["variantes"].as_object().unwrap().iter().map(|(v, x)| (v.clone(), x["cobre"].as_array().unwrap().iter().map(txt).collect())).collect();
            (b.clone(), Roupa { padrao: txt(&r["padrao"]), cor: [c.red, c.green, c.blue], cobre })
        }).collect();
        let r = &j["raiz"]; let n = |k: &str| r[k].as_f64().unwrap() as f32; let t = |k: &str| r[k].as_str().unwrap().to_string();
        Self {
            valor: faixa.iter().map(|x| (x.0.clone(), 1.0)).collect(), faixa, roupas, penteados: serde_json::from_value(j["penteados"].clone()).unwrap(), props: crate::propriedade::ler(&j["propriedades"]), expressoes: crate::expressao::Expressoes::ler(&j["expressoes"]), mascara: j["mascara"].as_array().unwrap().iter().map(txt).collect(), escala: mapa("escala"), desloca: mapa("desloca"),
            raiz: t("osso"), quadril: t("quadril"), altura: [(String::new(), [n("total"), n("fixo"), n("perna"), n("pe")])].into(),
        }
    }
    pub fn osso(&self, corpo: &str, nome: &str, t: &Transform) -> Option<Osso> {
        let usa = nome == self.raiz || nome == self.quadril || self.escala.contains_key(nome) || self.desloca.contains_key(nome);
        usa.then(|| Osso { nome: nome.into(), escala: t.scale, lugar: t.translation, altura: self.altura[corpo] })
    }
    pub fn roupa_padrao(&self) -> BTreeMap<String, (String, [f32; 3])> { self.roupas.iter().map(|(b, r)| (b.clone(), (r.padrao.clone(), r.cor))).collect() }
    /// Pele que some sob o que esta vestido.
    pub fn coberto(&self, veste: &BTreeMap<String, (String, [f32; 3])>) -> Vec<String> {
        veste.iter().filter_map(|(b, (v, _))| self.roupas.get(b)?.cobre.get(v)).flatten().cloned().collect()
    }
    /// As roupas vestidas como um numero: cada uma liga um bit, na ordem de `mascara`.
    pub fn bits(&self, veste: &BTreeMap<String, (String, [f32; 3])>) -> u32 {
        self.mascara.iter().enumerate().filter(|(_, n)| n.split_once("__").is_some_and(|(b, v)| veste.get(b).is_some_and(|x| x.0 == v))).map(|(i, _)| 1 << i).sum()
    }
    pub fn medir(&mut self, v: &[(&str, f32)]) {
        for x in self.valor.values_mut() { *x = 1.0 }
        for (k, x) in v { *self.valor.get_mut(*k).expect("controle") = *x }
    }
    fn fator(&self, e: &Eixos) -> Vec3 { Vec3::from_array(std::array::from_fn(|i| e[i].iter().map(|k| self.valor[k]).product())) }
}
pub fn aplica(m: Res<Medidas>, mut q: Query<(&Osso, &mut Transform)>) {
    for (o, mut t) in &mut q {
        let [total, fixo, perna, pe] = o.altura;
        let f = (fixo + perna * m.valor["perna_comp"] + pe * m.valor["pe"]) / total; // quanto o quadril sobe
        let mut e = o.escala;
        if o.nome == m.raiz { e *= f * m.valor["altura"] }
        if o.nome == m.quadril { e /= f }
        if let Some(x) = m.escala.get(&o.nome) { e *= m.fator(x) }
        if t.scale != e { t.scale = e }
        if let Some(x) = m.desloca.get(&o.nome) { let p = o.lugar * m.fator(x); if t.translation != p { t.translation = p } }
    }
}
