//! Guarda as opcoes da aba Visual (cel shading e fundo) em visual.json, para voltarem quando o programa abre de novo.
use crate::{fundo::Fundo, partes::{cor, hexa}, Cel, Estado};
use bevy::prelude::*;
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}};

fn arquivo() -> PathBuf { std::env::var("VISUAL").map(PathBuf::from).unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/visual.json").into()) }
fn escreve(k: &Cel, f: &Fundo) -> Value {
    json!({ "liga": k.liga, "contorno": k.contorno, "corte": k.corte, "maciez": k.maciez, "tres": k.tres, "borda": k.borda, "propria": k.propria, "forca": k.forca, "sombra": hexa(k.sombra),
        "linha_propria": k.linha_propria, "linha_clara": k.linha_clara, "linha": hexa(k.linha), "fundo": { "cima": hexa(f.cima), "baixo": hexa(f.baixo), "imagem": f.imagem } })
}
/// O que faltar ou estiver errado fica como ja estava.
fn le(j: &Value, k: &mut Cel, f: &mut Fundo) {
    let n = |c: &str, v: &mut f32, a: f32, z: f32| if let Some(x) = j[c].as_f64() { *v = (x as f32).clamp(a, z) };
    n("contorno", &mut k.contorno, 0.0, 6.0); n("corte", &mut k.corte, 0.2, 0.9); n("maciez", &mut k.maciez, 0.0, 0.25); n("borda", &mut k.borda, 0.0, 1.0); n("forca", &mut k.forca, 0.0, 2.0); n("linha_clara", &mut k.linha_clara, 0.0, 0.8);
    for (c, v) in [("liga", &mut k.liga), ("tres", &mut k.tres), ("propria", &mut k.propria), ("linha_propria", &mut k.linha_propria)] { if let Some(x) = j[c].as_bool() { *v = x } }
    // a cor so troca se for outra de verdade: no arquivo ela e arredondada
    let c = |j: &Value, v: &mut [f32; 3]| if let Some(x) = j.as_str().and_then(cor) && hexa(x) != hexa(*v) { *v = x };
    c(&j["sombra"], &mut k.sombra); c(&j["linha"], &mut k.linha); c(&j["fundo"]["cima"], &mut f.cima); c(&j["fundo"]["baixo"], &mut f.baixo);
    f.imagem = j["fundo"]["imagem"].as_str().filter(|x| !x.contains('/') && !x.contains("..")).map(str::to_string);
}
fn abre_de(p: &Path, k: &mut Cel, f: &mut Fundo) { if let Some(j) = fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(Value::is_object) { le(&j, k, f) } }
fn salva_em(p: &Path, k: &Cel, f: &Fundo) -> std::io::Result<()> { let tmp = p.with_extension("tmp"); fs::write(&tmp, serde_json::to_string_pretty(&escreve(k, f)).unwrap() + "\n")?; fs::rename(tmp, p) }
pub fn abre(mut est: ResMut<Estado>) { let (mut k, mut f) = (est.cel.clone(), est.fundo.clone()); abre_de(&arquivo(), &mut k, &mut f); est.cel = k; est.fundo = f; }
/// Grava meio segundo depois da ultima mudanca, e tambem ao fechar.
pub fn guarda(est: Res<Estado>, time: Res<Time>, saindo: MessageReader<AppExit>, mut gravado: Local<Option<(Cel, Fundo)>>, mut visto: Local<Option<(Cel, Fundo)>>, mut parado: Local<f32>) {
    let agora = (est.cel.clone(), est.fundo.clone());
    let Some(g) = gravado.as_ref() else { *gravado = Some(agora.clone()); *visto = Some(agora); return };
    if visto.as_ref() != Some(&agora) { *visto = Some(agora); *parado = 0.0; if saindo.is_empty() { return } } else { *parado += time.delta_secs() }
    let v = visto.clone().unwrap();
    if *g != v && (*parado > 0.5 || !saindo.is_empty()) { if let Err(e) = salva_em(&arquivo(), &v.0, &v.1) { eprintln!("VISUAL nao salvou: {e}") } *gravado = Some(v) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn vai_e_volta() {
        let mut k = Cel { contorno: 1.25, tres: true, propria: false, linha_propria: false, linha: cor("#102030").unwrap(), ..default() }; let f = Fundo { cima: cor("#112233").unwrap(), baixo: cor("#445566").unwrap(), imagem: Some("a.png".into()) };
        k.sombra = cor("#AA8877").unwrap(); let (mut k2, mut f2) = (Cel::default(), Fundo::default()); le(&escreve(&k, &f), &mut k2, &mut f2); assert!(k == k2); assert_eq!(f, f2);
    }
    #[test] fn arquivo_ruim_nao_muda_nada() {
        for t in ["[]", "3", r#"{"corte": "x", "liga": 3, "sombra": "zz", "fundo": {"cima": 1, "imagem": "../../x.png"}}"#] { let (mut k, mut f) = (Cel::default(), Fundo::default()); le(&serde_json::from_str(t).unwrap(), &mut k, &mut f); assert!(k == Cel::default()); assert_eq!(f, Fundo::default()); }
        let (mut k, mut f) = (Cel::default(), Fundo::default()); le(&json!({"corte": 99, "contorno": -3}), &mut k, &mut f); assert_eq!((k.corte, k.contorno), (0.9, 0.0)); abre_de(Path::new("/nao/existe"), &mut k, &mut f);
    }
    #[test] fn padrao_continua_padrao() { let (mut k, mut f) = (Cel::default(), Fundo::default()); le(&escreve(&Cel::default(), &Fundo::default()), &mut k, &mut f); assert!(k == Cel::default()); assert_eq!(f, Fundo::default()); }
}
