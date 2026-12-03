//! O personagem num arquivo: corpo, cor da pele, pecas e medidas. O Blender le e escreve o mesmo formato (painel_pecas.py).
use crate::{medidas::Medidas, Estado};
use bevy::prelude::*;
use serde_json::{json, Map, Value};
use std::{fs, path::PathBuf};

pub fn pasta() -> PathBuf { PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../personagens")) }
/// So letras, numeros, espaco, - e _ : o nome vira nome de arquivo.
pub fn nome_limpo(n: &str) -> String { n.trim().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(40).collect::<String>().trim().to_string() }
pub fn lista() -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(pasta()).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".json").map(str::to_string)).collect();
    v.sort(); v
}
fn arredonda(x: f32) -> f64 { (x as f64 * 1000.0).round() / 1000.0 }
pub fn escreve(est: &Estado, med: &Medidas) -> String {
    let medidas: Map<String, Value> = med.valor.iter().filter(|(_, v)| (**v - 1.0).abs() > 0.0005).map(|(k, v)| (k.clone(), json!(arredonda(*v)))).collect();
    let hexa = |c: [f32; 3]| Srgba::from(LinearRgba::rgb(c[0], c[1], c[2])).to_hex()[..7].to_string();
    let roupas: Map<String, Value> = est.roupa.iter().map(|(b, (v, cor))| (b.clone(), json!({ "peca": v, "cor": hexa(*cor) }))).collect();
    let rosto: Map<String, Value> = med.expressoes.limpa(&est.rosto).into_iter().map(|(k, v)| (k, json!(arredonda(v)))).collect();
    let j = json!({ "versao": 1, "corpo": est.corpo, "pele": hexa(est.pele), "pecas": est.escolha, "roupas": roupas, "rosto": rosto, "propriedades": crate::propriedade::escreve(&med.props, &est.props), "medidas": medidas });
    serde_json::to_string_pretty(&j).unwrap() + "\n"
}
/// Le a ficha. O que faltar fica no padrao; o que nao existir e ignorado e volta na lista de avisos.
pub fn le(txt: &str, est: &mut Estado, med: &mut Medidas) -> Result<Vec<String>, String> {
    let j: Value = serde_json::from_str(txt).map_err(|e| format!("arquivo com erro: {e}"))?;
    let o = j.as_object().ok_or("arquivo nao e uma ficha")?;
    if o.get("versao").and_then(Value::as_u64) != Some(1) { return Err("versao desconhecida".into()) }
    let c = o.get("corpo").and_then(Value::as_str).unwrap_or(crate::CORPOS[0].0);
    let Some(c) = crate::CORPOS.iter().find(|x| x.0 == c) else { return Err(format!("corpo '{c}' ainda nao existe aqui")) };
    est.corpo = c.0.into();
    let mut avisos = vec![];
    let pecas = o.get("pecas").and_then(Value::as_object).cloned().unwrap_or_default();
    for k in pecas.keys() { if !crate::ORDEM.contains(&k.as_str()) { avisos.push(format!("encaixe '{k}' nao existe")) } }
    for (b, padrao) in crate::ORDEM.iter().zip(crate::INICIO) {
        let quer = pecas.get(*b).and_then(Value::as_str).unwrap_or(padrao);
        let tem = est.variantes.get(*b).is_some_and(|v| v.iter().any(|x| x == quer));
        if !tem { avisos.push(format!("{b} '{quer}' nao existe")) }
        est.escolha.insert(b.to_string(), if tem { quer } else { padrao }.to_string());
    }
    let rp = o.get("roupas").and_then(Value::as_object).cloned().unwrap_or_default();
    for k in rp.keys() { if !med.roupas.contains_key(k) { avisos.push(format!("roupa '{k}' nao existe")) } }
    for (b, r) in &med.roupas {
        let f = rp.get(b); let quer = f.and_then(|x| x.get("peca")).and_then(Value::as_str).unwrap_or(&r.padrao);
        let tem = quer == "nenhuma" || r.cobre.contains_key(quer);
        if !tem { avisos.push(format!("{b} '{quer}' nao existe")) }
        let mut cor = r.cor;
        match f.and_then(|x| x.get("cor")).and_then(Value::as_str).map(Srgba::hex) {
            Some(Ok(c)) => { let c = LinearRgba::from(c); cor = [c.red, c.green, c.blue] }
            Some(Err(_)) => avisos.push(format!("cor de {b} com erro")), None => {}
        }
        est.roupa.insert(b.clone(), (if tem { quer.to_string() } else { r.padrao.clone() }, cor));
    }
    let mut cara = crate::expressao::Cara::new();
    for (k, v) in o.get("rosto").and_then(Value::as_object).into_iter().flatten() {
        match v.as_f64().filter(|_| med.expressoes.controles.contains(k) && med.expressoes.da_expressao(k)) {
            Some(x) => { if !(0.0..=1.0).contains(&x) { avisos.push(format!("{k} fora da faixa")) } cara.insert(k.clone(), x.clamp(0.0, 1.0) as f32); }
            None => avisos.push(format!("rosto '{k}' nao vale")),
        }
    }
    med.expressoes.expressa(&mut est.rosto, &cara);
    est.props = crate::propriedade::le(&med.props, o.get("propriedades"), &mut avisos);
    med.medir(&[]);
    for (k, v) in o.get("medidas").and_then(Value::as_object).into_iter().flatten() {
        match (med.faixa.iter().find(|x| x.0 == *k).cloned(), v.as_f64()) {
            (Some((_, a, z)), Some(x)) => {
                let x = x as f32; if x < a || x > z { avisos.push(format!("{k} fora da faixa")) }
                med.valor.insert(k.clone(), x.clamp(a, z));
            }
            _ => avisos.push(format!("medida '{k}' nao vale")),
        }
    }
    match o.get("pele").and_then(Value::as_str).map(Srgba::hex) {
        Some(Ok(c)) => { let c = LinearRgba::from(c); est.pele = [c.red, c.green, c.blue] }
        Some(Err(_)) => avisos.push("cor da pele com erro".into()),
        None => est.pele = crate::PELE,
    }
    Ok(avisos)
}
/// Grava num arquivo ao lado e so depois troca: se algo falhar no meio, a ficha antiga continua inteira.
pub fn salva(nome: &str, est: &Estado, med: &Medidas) -> Result<String, String> {
    let n = nome_limpo(nome); if n.is_empty() { return Err("escreva um nome".into()) }
    let (p, tmp) = (pasta().join(format!("{n}.json")), pasta().join(format!(".{n}.tmp")));
    fs::create_dir_all(pasta()).and_then(|_| fs::write(&tmp, escreve(est, med))).and_then(|_| fs::rename(&tmp, p)).map_err(|e| e.to_string())?;
    Ok(format!("salvo: {n}"))
}
pub fn carrega(nome: &str, est: &mut Estado, med: &mut Medidas) -> Result<String, String> {
    let txt = fs::read_to_string(pasta().join(format!("{nome}.json"))).map_err(|e| e.to_string())?;
    let a = le(&txt, est, med)?;
    Ok(if a.is_empty() { format!("carregado: {nome}") } else { format!("carregado: {nome} ({})", a.join("; ")) })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn novo() -> (Estado, Medidas) {
        let mut e = Estado::default();
        for (b, v) in [("nariz", &["anime", "bola"][..]), ("olho", &["anime", "bravo"]), ("boca", &["neutra", "sorriso"]), ("orelha", &["padrao", "elfo"]), ("mao", &["padrao", "gancho"]), ("pe", &["padrao", "casco"])] {
            e.variantes.insert(b.into(), v.iter().map(|x| x.to_string()).collect());
        }
        let m = Medidas::ler(&crate::CORPOS); e.roupa = m.roupa_padrao(); (e, m)
    }
    #[test] fn vai_e_volta_igual() {
        let (mut e, mut m) = novo(); e.corpo = "feminino".into(); e.escolha.insert("olho".into(), "bravo".into()); e.pele = [0.2, 0.1, 0.05]; e.roupa.insert("calca".into(), ("saia".into(), [0.1, 0.2, 0.3])); e.roupa.insert("luva".into(), ("nenhuma".into(), [0.5, 0.5, 0.5])); e.rosto.insert("sobr_sobe_E".into(), 0.357); e.rosto.insert("boca_A".into(), 1.0); m.medir(&[("cabeca", 1.234), ("perna_comp", 0.85)]);
        let t = escreve(&e, &m); let (mut e2, mut m2) = novo();
        assert_eq!(le(&t, &mut e2, &mut m2), Ok(vec![])); assert_eq!(escreve(&e2, &m2), t); assert_eq!(e2.escolha, e.escolha); assert_eq!(m2.valor, m.valor); assert_eq!(e2.corpo, "feminino"); assert_eq!(e2.rosto["sobr_sobe_E"], 0.357); assert!(!e2.rosto.contains_key("boca_A"));
    }
    #[test] fn ruim_nao_quebra() {
        let (mut e, mut m) = novo();
        for t in ["", "{", "[]", "{}", r#"{"versao":2}"#, r#"{"versao":1,"corpo":"dragao"}"#] { assert!(le(t, &mut e, &mut m).is_err(), "{t}") }
        let a = le(r##"{"versao":1,"pele":"xx","pecas":{"olho":"laser","asa":"x"},"roupas":{"capa":{},"calca":{"peca":"armadura","cor":"zz"}},"rosto":{"olho_sono_E":7,"boca_A":1,"bigode":1},"medidas":{"cabeca":99,"rabo":1,"pe":"a"}}"##, &mut e, &mut m).unwrap();
        assert_eq!(e.roupa["calca"].0, "calca"); assert_eq!(e.rosto["olho_sono_E"], 1.0); assert_eq!(a.len(), 12, "{a:?}"); assert_eq!(e.escolha["olho"], "anime"); assert_eq!(m.valor["cabeca"], 1.4); assert_eq!(m.valor["pe"], 1.0);
    }
    #[test] fn nome_de_arquivo_seguro() { assert_eq!(nome_limpo(" ../../Zé do Pé*1 "), "Zé do Pé1"); assert_eq!(nome_limpo("../"), ""); }
}
