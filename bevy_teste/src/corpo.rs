//! Tipos de corpo (assets/corpos/*.json, escritos em blender/tipos_de_corpo).
//!   base     "e um": female_body e um human_body, que e um body. Herda slots e padroes.
//!   slots    "tem": o corpo tem head, que tem olho, chapeu... Slot sem "slots" dentro e folha.
//!   compoe   soma os slots de uma composicao (outro arquivo), sem herdar dela.
//!   padroes  troca so a peca padrao de um slot.
//! Aqui tudo vira uma lista plana. Nada depende do Bevy.
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Clone, Debug, PartialEq, Default)] pub struct Slot { pub caminho: Vec<String>, pub lados: bool, pub padrao: Option<String> }
#[derive(Clone, Debug, PartialEq, Default)] pub struct Corpo { pub cadeia: Vec<String>, pub modelo: Option<String>, pub slots: BTreeMap<String, Slot> }
pub type Arquivos = BTreeMap<String, Value>;

impl Corpo {
    pub fn e_um(&self, tipo: &str) -> bool { self.cadeia.iter().any(|x| x == tipo) }
    /// `serve_em`: tipos de corpo em que a peca vai. Um human_body vale para todos os que vierem dele.
    pub fn aceita(&self, slot: &str, serve_em: &[String]) -> bool { self.slots.contains_key(slot) && serve_em.iter().any(|t| self.e_um(t)) }
}
fn soma(c: &mut Corpo, slots: &Value, caminho: &[String], quem: &str) -> Result<(), String> {
    for (n, x) in slots.as_object().into_iter().flatten() {
        let aqui: Vec<String> = caminho.iter().cloned().chain([n.clone()]).collect();
        // quem nao tem "padrao" so agrupa (head, torso)
        if let Some(p) = x.get("padrao") {
            if c.slots.get(n).is_some_and(|s| s.caminho != caminho) { return Err(format!("{quem}: o slot '{n}' ja existe em outro lugar")) }
            c.slots.insert(n.clone(), Slot { caminho: caminho.to_vec(), lados: x["lados"] == true, padrao: p.as_str().map(str::to_string) });
        }
        soma(c, &x["slots"], &aqui, quem)?;
    }
    Ok(())
}
pub fn resolve(id: &str, arqs: &Arquivos) -> Result<Corpo, String> {
    let mut fila = vec![]; let mut atual = id.to_string(); // do filho para o pai
    loop {
        if fila.contains(&atual) { fila.push(atual); return Err(format!("volta em circulo: {}", fila.join(" > "))) }
        let j = arqs.get(&atual).ok_or_else(|| format!("corpo '{atual}' nao existe"))?; fila.push(atual);
        match j["base"].as_str() { Some(b) => atual = b.to_string(), None => break }
    }
    let mut c = Corpo { cadeia: fila, ..Default::default() };
    for t in c.cadeia.clone().iter().rev() {
        let j = &arqs[t]; soma(&mut c, &j["slots"], &[], t)?; c.modelo = j["modelo"].as_str().map(str::to_string);
        for x in j["compoe"].as_array().into_iter().flatten().filter_map(Value::as_str) { soma(&mut c, &arqs.get(x).ok_or_else(|| format!("{t}: composicao '{x}' nao existe"))?["slots"], &[], x)? }
        for (s, p) in j["padroes"].as_object().into_iter().flatten() { c.slots.get_mut(s).ok_or_else(|| format!("{t}: slot '{s}' nao existe"))?.padrao = p.as_str().map(str::to_string) }
    }
    Ok(c)
}
pub fn le_pasta(p: &Path) -> Arquivos {
    let mut r = Arquivos::new();
    for f in fs::read_dir(p).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|x| x == "json")) {
        match fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string())) {
            Ok(j) => { r.insert(f.file_stem().unwrap().to_string_lossy().to_string(), j); }
            Err(e) => eprintln!("CORPO com erro {}: {e}", f.display()),
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn arqs(v: Value) -> Arquivos { v.as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect() }
    fn exemplo() -> Arquivos {
        arqs(json!({"body": {}, "human": {"base": "body", "slots": {"head": {"slots": {"olho": {"lados": true, "padrao": "anime"}, "chapeu": {"padrao": null, "slots": {"pena": {"padrao": null}}}}}, "legs": {"slots": {"calca": {"padrao": "calca"}}}}},
            "male": {"base": "human", "modelo": "m"}, "female": {"base": "human", "modelo": "f", "compoe": ["blush"], "padroes": {"calca": "saia"}}, "blush": {"slots": {"head": {"slots": {"blush": {"padrao": "suave"}}}}}}))
    }
    #[test] fn filho_herda_e_muda_so_o_dele() {
        let (f, m) = (resolve("female", &exemplo()).unwrap(), resolve("male", &exemplo()).unwrap());
        assert_eq!(f.cadeia, ["female", "human", "body"]); assert!(f.e_um("human") && f.e_um("body") && !f.e_um("male"));
        assert_eq!((f.slots["calca"].padrao.as_deref(), m.slots["calca"].padrao.as_deref()), (Some("saia"), Some("calca"))); assert!(f.slots["olho"].lados); assert_eq!(f.slots["chapeu"].padrao, None);
    }
    #[test] fn composicao_so_em_quem_pede() { assert_eq!(resolve("female", &exemplo()).unwrap().slots["blush"].caminho, ["head"]); assert!(!resolve("male", &exemplo()).unwrap().slots.contains_key("blush")); }
    #[test] fn slot_dentro_de_slot() { let c = resolve("male", &exemplo()).unwrap(); assert_eq!(c.slots["pena"].caminho, ["head", "chapeu"]); assert!(!c.slots.contains_key("head")); }
    #[test] fn peca_serve_em_quem_e_do_tipo() {
        let (f, m) = (resolve("female", &exemplo()).unwrap(), resolve("male", &exemplo()).unwrap()); let s = |x: &str| vec![x.to_string()];
        assert!(f.aceita("chapeu", &s("human")) && m.aceita("chapeu", &s("human"))); assert!(f.aceita("calca", &s("female")) && !m.aceita("calca", &s("female"))); assert!(!m.aceita("blush", &s("human")), "nao tem o slot"); assert!(!m.aceita("chapeu", &[]));
    }
    #[test] fn erros_tem_nome() {
        let e = |v: Value| resolve("a", &arqs(v)).unwrap_err();
        assert_eq!(e(json!({"a": {"base": "b"}, "b": {"base": "a"}})), "volta em circulo: a > b > a"); assert_eq!(e(json!({"a": {"base": "x"}})), "corpo 'x' nao existe");
        assert!(e(json!({"a": {"compoe": ["x"]}})).contains("composicao 'x'")); assert!(e(json!({"a": {"padroes": {"x": "y"}}})).contains("slot 'x'"));
        assert!(e(json!({"a": {"slots": {"p": {"slots": {"x": {"padrao": null}}}, "q": {"slots": {"x": {"padrao": null}}}}}})).contains("outro lugar"));
    }
    /// Os arquivos de verdade dizem o mesmo que o resto do programa.
    #[test] fn de_verdade_bate_com_o_catalogo() {
        let a = le_pasta(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/corpos"))); let cat = crate::Medidas::ler(&crate::CORPOS).cat;
        for (id, modelo) in [("male_body", "masculino"), ("female_body", "feminino")] {
            let c = resolve(id, &a).unwrap(); assert_eq!(c.modelo.as_deref(), Some(modelo)); assert_eq!(c.slots.len(), cat.partes.len());
            for p in &cat.partes { let s = &c.slots[&p.base]; assert_eq!((s.lados, s.padrao.as_deref().unwrap_or("nenhuma")), (p.lados, p.padrao.as_str()), "{}", p.base) }
        }
    }
}
