//! Arquivo .frand: um zip com uma peca pronta (feito por blender/scripts/frand.py). Aqui ele e aberto, conferido e instalado, sem o Blender.
//! O arquivo pode vir de qualquer pessoa: nada e gravado antes de tudo ser conferido, e os nomes dos arquivos nao escolhem o lugar.
use crate::{avulsas::{self, Avulsas}, importa::codigo, partes::Catalogo};
use serde_json::{json, Value};
use std::{collections::{BTreeMap, BTreeSet}, fs, io::{Read, Seek}, path::Path};

const MAX_ARQUIVOS: usize = 32;
const MAX_UM: u64 = 24 << 20; // 24 MB, ja aberto
const MAX_TUDO: u64 = 64 << 20;
#[derive(Debug)] pub struct Pacote { pub slot: String, pub id: String, pub nome: String, pub campos: Vec<String>, pub foto: Option<Vec<u8>>, arquivos: BTreeMap<String, Vec<u8>> }
/// O que o app sabe, para conferir a peca: os ossos de cada corpo em que ela serve, pelo id do corpo.
pub struct Regras<'a> { pub cat: &'a Catalogo, pub av: &'a Avulsas, pub ossos: &'a dyn Fn(&str) -> Option<BTreeSet<String>> }

fn letras(t: &str, max: usize, extra: &str) -> bool { !t.is_empty() && t.len() <= max && t.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || extra.contains(c)) }
fn txt<'a>(j: &'a Value, k: &str) -> Result<&'a str, String> { j[k].as_str().ok_or(format!("falta '{k}'")) }
fn num(j: &Value, a: f64, z: f64, quem: &str) -> Result<f64, String> { j.as_f64().filter(|x| (a..=z).contains(x)).ok_or(format!("{quem} fora do normal")) }
fn cor(j: &Value) -> bool { j.as_str().is_some_and(|t| t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit())) }
fn lista<'a>(j: &'a Value, max: usize, quem: &str) -> Result<&'a Vec<Value>, String> { j.as_array().filter(|x| x.len() <= max).ok_or(format!("{quem} com erro")) }

fn le_zip(r: impl Read + Seek) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut z = zip::ZipArchive::new(r).map_err(|_| "não é um arquivo .frand".to_string())?; let (mut v, mut soma) = (BTreeMap::new(), 0u64);
    if z.len() > MAX_ARQUIVOS { return Err("tem arquivos demais".into()) }
    for i in 0..z.len() {
        let f = z.by_index(i).map_err(|_| "o arquivo está estragado".to_string())?; let n = f.name().map_err(|_| "o arquivo está estragado".to_string())?.to_string();
        // sem pastas, sem nomes estranhos: cada arquivo tem de ser um dos esperados
        let Some((a, b)) = n.split_once('.') else { return Err(format!("arquivo inesperado: {n}")) };
        if !f.is_file() || !letras(a, 40, "_") || !["json", "glb", "png"].contains(&b) { return Err(format!("arquivo inesperado: {n}")) }
        let mut d = vec![]; f.take(MAX_UM + 1).read_to_end(&mut d).map_err(|_| "o arquivo está estragado".to_string())?; soma += d.len() as u64;
        if d.len() as u64 > MAX_UM || soma > MAX_TUDO { return Err("é grande demais".into()) }
        if v.insert(n.clone(), d).is_some() { return Err(format!("arquivo repetido: {n}")) }
    }
    Ok(v)
}
fn confere_campo(c: &Value) -> Result<(), String> {
    let id = txt(c, "id")?; if !letras(id, 40, "_-") || id == "peca" { return Err("campo com código errado".into()) }
    let e = |x: &str| format!("campo '{id}': {x}"); if txt(c, "nome")?.chars().count() > 40 { return Err(e("nome comprido demais")) }
    if c["paleta"] == json!(true) || c["grupo"].as_array().is_some_and(|g| !g.is_empty()) { return Err(e("tipo que ainda não dá para importar")) }
    if !lista(&c["alvos"], 16, "alvos")?.iter().all(|a| a.as_str().is_some_and(|a| letras(a, 60, "-"))) { return Err(e("alvo errado")) }
    match c.get("segue") { None | Some(Value::Null) => {} Some(Value::String(s)) if s.is_empty() || letras(s, 60, "-_.") => {} _ => return Err(e("'segue' errado")) }
    let canal = c.get("canal").and_then(Value::as_str).unwrap_or("");
    match (txt(c, "tipo")?, canal) {
        ("cor", "cor") if cor(&c["padrao"]) => Ok(()),
        ("cor_opcional", "cor") if (c["padrao"].is_null() || cor(&c["padrao"])) && cor(&c["liga"]) => Ok(()),
        ("numero", "movimento") => { let (a, z) = (num(&c["min"], -100.0, 100.0, id)?, num(&c["max"], -100.0, 100.0, id)?); if a > z { return Err(e("faixa errada")) } num(&c["padrao"], a, z, id).map(|_| ()) }
        ("cor" | "cor_opcional" | "numero", _) => Err(e("valor errado")),
        _ => Err(e("tipo que ainda não dá para importar")),
    }
}
/// O .glb da peca: inteiro dentro de si mesmo, com a malha no nome certo e so com ossos que o corpo tem. Devolve os ossos de mola.
fn confere_glb(d: &[u8], slots: &[String], id: &str, ossos: &BTreeSet<String>) -> Result<BTreeSet<String>, String> {
    let u = |i: usize| d.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    if d.get(..4) != Some(b"glTF") || u(16) != Some(0x4E4F534A) { return Err("modelo estragado".into()) }
    let j: Value = u(12).and_then(|n| d.get(20..20usize.checked_add(n)?)).and_then(|b| serde_json::from_slice(b).ok()).ok_or("modelo estragado")?;
    let vazio = vec![]; let l = |k: &str| j[k].as_array().unwrap_or(&vazio);
    if l("buffers").iter().chain(l("images")).any(|x| x.get("uri").is_some()) { return Err("o modelo aponta para outros arquivos".into()) }
    if !l("animations").is_empty() || l("nodes").len() > 2000 || l("skins").len() > 8 { return Err("modelo com coisas demais".into()) }
    let nome = |i: &Value| i.as_u64().and_then(|i| l("nodes").get(i as usize)).and_then(|n| n["name"].as_str());
    let malhas: BTreeSet<&str> = l("nodes").iter().filter(|n| n.get("mesh").is_some()).filter_map(|n| n["name"].as_str()).collect();
    let quer: BTreeSet<String> = slots.iter().map(|s| format!("{s}__{id}")).collect(); if malhas.len() != quer.len() || !malhas.iter().all(|m| quer.contains(*m)) { return Err("as malhas do modelo não são as desta peça".into()) }
    if l("nodes").iter().any(|n| n.get("mesh").is_some() != n.get("skin").is_some()) { return Err("malha sem ossos".into()) }
    for s in l("skins") { for o in s["joints"].as_array().ok_or("modelo estragado")? { let n = nome(o).ok_or("modelo estragado")?; if !n.starts_with("mola_") && !ossos.contains(n) { return Err(format!("usa o osso '{n}', que o corpo não tem")) } } }
    Ok(l("nodes").iter().filter_map(|n| n["name"].as_str()).filter(|n| n.starts_with("mola_")).map(str::to_string).collect())
}
/// Balanco e pele escondida. mola.rs confia nestes numeros, entao aqui nada passa sem conferir.
fn confere_corpo(j: &Value, ossos: &BTreeSet<String>, molas: &BTreeSet<String>) -> Result<(), String> {
    if let Some(m) = j.get("molas") { for m in lista(m, 16, "balanço")? {
        num(&m["freq"], 0.05, 20.0, "balanço")?; num(&m["amortece"], 0.0, 5.0, "balanço")?; num(&m["cone"], 0.0, 180.0, "balanço")?;
        let cs = lista(&m["correntes"], 64, "balanço")?; let tam: Vec<usize> = cs.iter().map(|c| c.as_array().map_or(0, Vec::len)).collect();
        if cs.is_empty() || tam.iter().any(|n| !(2..=32).contains(n)) { return Err("corrente de balanço com erro".into()) }
        for e in cs.iter().flat_map(|c| c.as_array().unwrap()) {
            if !e["osso"].as_str().is_some_and(|o| molas.contains(o)) { return Err("balanço com osso que não existe".into()) } num(&e["raio"], 0.0, 1.0, "balanço")?;
            let s = e["segue"].as_object().filter(|s| !s.is_empty() && s.len() <= 16).ok_or("balanço com erro")?; let mut t = 0.0;
            for (o, w) in s { if !ossos.contains(o) { return Err(format!("balanço segue o osso '{o}', que o corpo não tem")) } t += num(w, 0.0, 1.0, "balanço")? }
            if !(0.9..=1.1).contains(&t) { return Err("balanço com pesos errados".into()) }
        }
        match m.get("folha") { None | Some(Value::Null) => {} Some(f) => for (k, x) in lista(f, cs.len(), "balanço")?.iter().enumerate() { if x.is_null() { continue }
            let v = x[0].as_u64().filter(|v| (*v as usize) < cs.len()).ok_or("balanço com vizinho errado")? as usize; num(&x[1], 0.0, 2.0, "balanço")?; if tam[v] < tam[k] { return Err("balanço com vizinho errado".into()) }
        } }
    } }
    if let Some(p) = j.get("pele") {
        let n = |v: &Value| v.as_u64().filter(|x| *x <= 100_000);
        for f in lista(&p["pontos"], 20_000, "pele")? { if f.as_array().is_none_or(|x| x.len() != 2) || n(&f[0]).zip(n(&f[1])).is_none_or(|(a, b)| a > b) { return Err("pele com erro".into()) } }
        for t in lista(&p["menos"], 20_000, "pele")? { if t.as_array().is_none_or(|x| x.len() != 3 || x.iter().any(|v| n(v).is_none())) { return Err("pele com erro".into()) } }
    }
    Ok(())
}
/// So abre fotos pequenas.
fn foto_boa(d: &[u8]) -> bool { let u = |i: usize| d.get(i..i + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap())); d.starts_with(b"\x89PNG\r\n\x1a\n") && [u(16), u(20)].iter().all(|x| x.is_some_and(|x| (1..=1024).contains(&x))) }

pub fn abre(r: impl Read + Seek, regras: &Regras) -> Result<Pacote, String> {
    let mut arquivos = le_zip(r)?; let j: Value = arquivos.get("peca.json").and_then(|d| serde_json::from_slice(d).ok()).ok_or("falta o peca.json, ou ele está com erro")?;
    match j["formato"].as_u64() { Some(1) => {} Some(n) if n > 1 => return Err("foi feito para uma versão mais nova do app".into()), _ => return Err("falta o número do formato".into()) }
    let (slot, id, nome) = (txt(&j, "slot")?, txt(&j, "id")?, txt(&j, "nome")?.trim());
    if id.is_empty() || id.len() > 30 || codigo(id) != id || id == "nenhuma" { return Err("código da peça errado".into()) } if nome.is_empty() || nome.chars().count() > 40 { return Err("nome da peça errado".into()) }
    let parte = regras.cat.parte(slot).filter(|p| crate::importa::da_para_importar(p)).ok_or(format!("o app não tem lugar para '{slot}'"))?;
    // o nome vale para o app inteiro: as texturas das pecas sao achadas por ele
    if regras.cat.partes.iter().any(|p| p.tem(id)) { return Err(format!("já existe uma peça com o código '{id}'")) }
    if !lista(&j["cobre"], 16, "cobre")?.iter().all(|x| x.as_str().is_some_and(|x| letras(x, 40, "_-"))) { return Err("'cobre' com erro".into()) }
    let serve: Vec<String> = lista(&j["serve_em"], 16, "serve_em")?.iter().map(|x| x.as_str().filter(|x| letras(x, 40, "_")).map(str::to_string).ok_or("'serve_em' com erro")).collect::<Result<_, _>>()?;
    let cs = lista(&j["campos"], 32, "campos")?; let mut vistos = BTreeSet::new(); for c in cs { confere_campo(c)?; if !vistos.insert(c["id"].as_str()) { return Err("campo repetido".into()) } }
    let corpos = regras.av.corpos_que_aceitam(slot, &serve); if corpos.is_empty() { return Err("não serve em nenhum corpo do app".into()) }
    let mut usados: BTreeSet<String> = ["peca.json", "original.glb", "foto.png"].map(String::from).into();
    for c in &corpos {
        let ossos = (regras.ossos)(c).ok_or(format!("não consegui ler o corpo {c}"))?; let glb = arquivos.get(&format!("{c}.glb")).ok_or(format!("falta a versão para {c}"))?;
        let molas = confere_glb(glb, &parte.slots(), id, &ossos).map_err(|e| format!("{c}: {e}"))?;
        if let Some(d) = arquivos.get(&format!("{c}.json")) { let x: Value = serde_json::from_slice(d).map_err(|_| format!("{c}.json com erro"))?; confere_corpo(&x, &ossos, &molas).map_err(|e| format!("{c}: {e}"))?; }
        usados.extend([format!("{c}.glb"), format!("{c}.json")]);
    }
    arquivos.retain(|n, _| usados.contains(n)); // o resto nao e gravado
    let foto = arquivos.get("foto.png").filter(|d| foto_boa(d)).cloned(); if foto.is_none() { arquivos.remove("foto.png"); }
    let campos = cs.iter().filter_map(|c| c["nome"].as_str().map(str::to_string)).collect(); let (slot, id, nome) = (slot.to_string(), id.to_string(), nome.to_string());
    let mut j = j; j["origem"] = json!("frand"); arquivos.insert("peca.json".into(), (serde_json::to_string_pretty(&j).unwrap() + "\n").into_bytes());
    Ok(Pacote { slot, id, nome, campos, foto, arquivos })
}
impl Pacote {
    /// Grava numa pasta ao lado e so no fim troca o nome: se algo falhar, nada fica pela metade.
    pub fn instala(&self, pecas: &Path) -> Result<(), String> {
        let (dest, tmp) = (pecas.join(&self.slot).join(&self.id), pecas.join(format!(".{}.tmp", self.id))); if dest.exists() { return Err("já existe uma peça com esse código".into()) }
        let faz = || -> std::io::Result<()> {
            if tmp.exists() { fs::remove_dir_all(&tmp)? } fs::create_dir_all(&tmp)?; fs::create_dir_all(dest.parent().unwrap())?;
            for (n, d) in &self.arquivos { fs::write(tmp.join(n), d)? } fs::rename(&tmp, &dest)
        };
        faz().map_err(|e| { let _ = fs::remove_dir_all(&tmp); format!("não consegui gravar: {e}") })
    }
}
/// Os ossos do corpo, lidos do arquivo dele.
pub fn ossos_de(av: &Avulsas, corpo: &str) -> Option<BTreeSet<String>> {
    let d = fs::read(avulsas::assets().join(format!("{}.glb", av.modelo(corpo)?))).ok()?; let n = u32::from_le_bytes(d.get(12..16)?.try_into().ok()?) as usize; let j: Value = serde_json::from_slice(d.get(20..20 + n)?).ok()?;
    Some(j["nodes"].as_array()?.iter().filter(|n| n.get("mesh").is_none()).filter_map(|n| n["name"].as_str()).filter(|n| !n.starts_with("mola_")).map(str::to_string).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    fn faz(a: &[(&str, Vec<u8>)]) -> Cursor<Vec<u8>> { let mut z = zip::ZipWriter::new(Cursor::new(vec![])); for (n, d) in a { z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(d).unwrap(); } let mut c = z.finish().unwrap(); c.set_position(0); c }
    fn glb(j: Value) -> Vec<u8> { let mut t = serde_json::to_vec(&j).unwrap(); while !t.len().is_multiple_of(4) { t.push(b' ') } let mut r = b"glTF".to_vec(); for x in [2u32, 20 + t.len() as u32, t.len() as u32, 0x4E4F534A] { r.extend(x.to_le_bytes()) } r.extend(t); r }
    fn malha() -> Value { json!({"nodes": [{"name": "Head"}, {"name": "mola_a"}, {"name": "costas__nova", "mesh": 0, "skin": 0}], "skins": [{"joints": [0, 1]}]}) }
    fn peca() -> Value { json!({"formato": 1, "slot": "costas", "id": "nova", "nome": "Nova", "cobre": [], "serve_em": ["human_body"], "campos": [{"id": "cor", "nome": "Cor", "tipo": "cor", "canal": "cor", "padrao": "#FF0000", "alvos": ["tecido"], "grupo": [], "paleta": false}]}) }
    fn mola() -> Value { let e = json!({"osso": "mola_a", "raio": 0.01, "segue": {"Head": 1.0}}); json!({"molas": [{"freq": 1.0, "amortece": 0.4, "cone": 30, "folha": [null], "correntes": [[e, e]]}], "pele": {"pontos": [[1, 4]], "menos": [[1, 2, 3]]}}) }
    fn abre_(j: &Value, m: Vec<u8>, c: &Value, mais: &[(&str, Vec<u8>)]) -> Result<Pacote, String> {
        let mut a = vec![("peca.json", j.to_string().into_bytes()), ("male_body.glb", m.clone()), ("female_body.glb", m), ("male_body.json", c.to_string().into_bytes())]; a.extend_from_slice(mais); abre_zip(faz(&a))
    }
    fn abre_zip(c: Cursor<Vec<u8>>) -> Result<Pacote, String> { let cat = crate::Medidas::ler(&crate::CORPOS).cat; let av = Avulsas::ler(); abre(c, &Regras { cat: &cat, av: &av, ossos: &|_| Some(["Head".to_string()].into()) }) }
    fn erro(j: Value) -> String { abre_(&j, glb(malha()), &mola(), &[]).unwrap_err() }
    fn com(p: &str, v: Value) -> Value { let mut j = peca(); let (a, k) = p.rsplit_once('/').unwrap(); j.pointer_mut(a).unwrap()[k] = v; j }
    #[test] fn bom_abre_e_instala() {
        let p = abre_(&peca(), glb(malha()), &mola(), &[("original.glb", vec![1]), ("extra.png", vec![2])]).unwrap(); assert_eq!((p.slot.as_str(), p.id.as_str(), p.campos.len()), ("costas", "nova", 1));
        let d = std::env::temp_dir().join(format!("frand_teste_{}", std::process::id())); let _ = fs::remove_dir_all(&d); p.instala(&d).unwrap();
        let mut n: Vec<String> = fs::read_dir(d.join("costas/nova")).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into()).collect(); n.sort(); assert_eq!(n, ["female_body.glb", "male_body.glb", "male_body.json", "original.glb", "peca.json"], "o extra nao entra");
        assert!(fs::read_to_string(d.join("costas/nova/peca.json")).unwrap().contains("\"origem\": \"frand\"")); assert!(p.instala(&d).is_err(), "nao grava por cima"); assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "nada sobra"); fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn nome_de_arquivo_nao_foge_da_pasta() {
        for n in ["../x.json", "/tmp/x.json", "a/b.json", "..\\x.json", "C:x.json", "x.exe", "x", ".json", "a.b.json", "A.json"] { let e = abre_(&peca(), glb(malha()), &mola(), &[(n, vec![1])]).unwrap_err(); assert!(e.contains("inesperado"), "{n}: {e}") }
    }
    #[test] fn grande_demais_para() { let e = abre_(&peca(), glb(malha()), &mola(), &[("foto.png", vec![0; MAX_UM as usize + 10])]).unwrap_err(); assert!(e.contains("grande"), "{e}"); let m: Vec<(String, Vec<u8>)> = (0..40).map(|i| (format!("a{i}.png"), vec![])).collect(); let m: Vec<(&str, Vec<u8>)> = m.iter().map(|x| (x.0.as_str(), x.1.clone())).collect(); assert!(abre_(&peca(), glb(malha()), &mola(), &m).unwrap_err().contains("demais")); }
    #[test] fn lixo_nao_abre() { for d in [vec![], b"oi".to_vec(), b"PK\x03\x04lixo".to_vec()] { assert!(abre_zip(Cursor::new(d)).unwrap_err().contains(".frand")) } assert!(abre_zip(faz(&[("peca.json", b"{".to_vec())])).unwrap_err().contains("peca.json")); assert!(abre_zip(faz(&[])).is_err()); }
    #[test] fn peca_json_errado() {
        for (p, v, quer) in [("/formato", json!(2), "mais nova"), ("/formato", json!("x"), "formato"), ("/slot", json!("asa"), "lugar"), ("/slot", json!("olho"), "lugar"), ("/id", json!("../x"), "código"), ("/id", json!("palha"), "já existe"), ("/nome", json!(""), "nome"), ("/serve_em", json!([]), "nenhum corpo"), ("/serve_em", json!("x"), "serve_em"), ("/cobre", json!([1]), "cobre"), ("/campos", json!({}), "campos"),
            ("/campos/0/tipo", json!("desenho"), "ainda não"), ("/campos/0/padrao", json!("vermelho"), "valor"), ("/campos/0/padrao", json!("#ÉÉÉ"), "valor"), ("/campos/0/id", json!("peca"), "código"), ("/campos/0/paleta", json!(true), "ainda não"), ("/campos/0/alvos", json!(["A B"]), "alvo"), ("/campos/0/segue", json!(3), "segue")] { let e = erro(com(p, v)); assert!(e.contains(quer), "{p}: {e}") }
    }
    #[test] fn modelo_errado() {
        let e = |j: Value| abre_(&peca(), glb(j), &mola(), &[]).unwrap_err(); let muda = |p: &str, v: Value| { let mut j = malha(); *j.pointer_mut(p).unwrap() = v; j };
        assert!(e(muda("/nodes/0/name", json!("Asa"))).contains("osso 'Asa'")); assert!(e(muda("/nodes/2/name", json!("olho_E__x"))).contains("malhas")); assert!(e(muda("/skins/0/joints", json!([99]))).contains("estragado"));
        let mut j = malha(); j["buffers"] = json!([{"uri": "../x.bin"}]); assert!(e(j).contains("outros arquivos")); assert!(abre_(&peca(), b"glTF".to_vec(), &mola(), &[]).unwrap_err().contains("estragado")); let mut g = glb(malha()); g[12] = 255; g[13] = 255; g[14] = 255; g[15] = 255; assert!(abre_(&peca(), g, &mola(), &[]).is_err());
    }
    #[test] fn balanco_errado() {
        let e = |p: &str, v: Value| { let mut j = mola(); *j.pointer_mut(p).unwrap() = v; abre_(&peca(), glb(malha()), &j, &[]).unwrap_err() };
        for (p, v) in [("/molas/0/freq", json!(0)), ("/molas/0/freq", json!("x")), ("/molas/0/correntes", json!([])), ("/molas/0/correntes/0", json!([])), ("/molas/0/correntes/0/0/osso", json!("mola_z")), ("/molas/0/correntes/0/0/segue", json!({"Asa": 1.0})), ("/molas/0/correntes/0/0/segue", json!({})), ("/molas/0/correntes/0/0/raio", json!(-1)), ("/molas/0/folha", json!([[7, 0.1]])), ("/pele/pontos", json!([[1, 4000000000u64]])), ("/pele/pontos", json!([[9, 1]])), ("/pele/menos", json!([[1, 2]]))] { e(p, v); }
    }
    /// Ao copiar do zip, um arquivo a menos num dos corpos aparece como falta.
    #[test] fn falta_um_corpo() { let e = abre_zip(faz(&[("peca.json", peca().to_string().into_bytes()), ("male_body.glb", glb(malha()))])).unwrap_err(); assert!(e.contains("falta a versão"), "{e}"); let mut j = peca(); j["serve_em"] = json!(["male_body"]); assert!(abre_zip(faz(&[("peca.json", j.to_string().into_bytes()), ("male_body.glb", glb(malha()))])).is_ok(), "so para um corpo"); }
}
