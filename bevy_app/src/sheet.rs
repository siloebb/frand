//! The character in a file: body, skin color, pieces and measures. Blender reads and writes the same format (pieces_panel.py).
use crate::{measures::Measures, parts, State};
use bevy::prelude::*;
use serde_json::{json, Map, Value};
use std::{fs, path::PathBuf};

pub fn folder() -> PathBuf { PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../characters")) }
/// Only letters, numbers, space, - and _ : the name becomes a file name.
pub fn clean_name(n: &str) -> String { n.trim().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(40).collect::<String>().trim().to_string() }
pub fn listing() -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(folder()).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".json").map(str::to_string)).collect();
    v.sort(); v
}
fn rounded(x: f32) -> f64 { (x as f64 * 1000.0).round() / 1000.0 }
pub fn write_out(est: &State, med: &Measures) -> String {
    let measures: Map<String, Value> = med.value.iter().filter(|(_, v)| (**v - 1.0).abs() > 0.0005).map(|(k, v)| (k.clone(), json!(rounded(*v)))).collect();
    let face: Map<String, Value> = med.expressions.clean(&est.face).into_iter().map(|(k, v)| (k, json!(rounded(v)))).collect();
    let j = json!({ "version": 2, "body": est.body, "skin": parts::hexa(est.skin), "parts": parts::write_out(&med.cat, &est.parts), "face": face, "measures": measures });
    serde_json::to_string_pretty(&j).unwrap() + "\n"
}
/// Reads the sheet. What is missing stays at default; what does not exist is ignored and comes back in the warning list.
pub fn read_in(txt: &str, est: &mut State, med: &mut Measures) -> Result<Vec<String>, String> {
    let j: Value = serde_json::from_str(txt).map_err(|e| format!("file with an error: {e}"))?;
    let o = j.as_object().ok_or("the file is not a sheet")?;
    if o.get("version").and_then(Value::as_u64) != Some(2) { return Err("unknown version".into()) }
    let c = o.get("body").and_then(Value::as_str).unwrap_or(crate::BODIES[0].0);
    let Some(c) = crate::BODIES.iter().find(|x| x.0 == c) else { return Err(format!("body '{c}' does not exist here yet")) };
    est.body = c.0.into();
    let mut warnings = vec![];
    est.parts = parts::read_in(&med.cat, o.get("parts"), &mut warnings);
    let mut look = crate::expression::Look::new();
    for (k, v) in o.get("face").and_then(Value::as_object).into_iter().flatten() {
        match v.as_f64().filter(|_| med.expressions.controls.contains(k) && med.expressions.from_expression(k)) {
            Some(x) => { if !(0.0..=1.0).contains(&x) { warnings.push(format!("{k} out of limits")) } look.insert(k.clone(), x.clamp(0.0, 1.0) as f32); }
            None => warnings.push(format!("face '{k}' is not valid")),
        }
    }
    med.expressions.express(&mut est.face, &look);
    med.set_measures(&[]);
    for (k, v) in o.get("measures").and_then(Value::as_object).into_iter().flatten() {
        match (med.limits.iter().find(|x| x.0 == *k).cloned(), v.as_f64()) {
            (Some((_, a, z)), Some(x)) => {
                let x = x as f32; if x < a || x > z { warnings.push(format!("{k} out of limits")) }
                med.value.insert(k.clone(), x.clamp(a, z));
            }
            _ => warnings.push(format!("measure '{k}' is not valid")),
        }
    }
    match o.get("skin").and_then(Value::as_str).map(Srgba::hex) {
        Some(Ok(c)) => { let c = LinearRgba::from(c); est.skin = [c.red, c.green, c.blue] }
        Some(Err(_)) => warnings.push("skin color has an error".into()),
        None => est.skin = crate::SKIN,
    }
    Ok(warnings)
}
/// Saves to a file next to it and only then swaps: if something fails halfway, the old sheet stays whole.
pub fn save(name: &str, est: &State, med: &Measures) -> Result<String, String> {
    let n = clean_name(name); if n.is_empty() { return Err("type a name".into()) }
    let (p, tmp) = (folder().join(format!("{n}.json")), folder().join(format!(".{n}.tmp")));
    fs::create_dir_all(folder()).and_then(|_| fs::write(&tmp, write_out(est, med))).and_then(|_| fs::rename(&tmp, p)).map_err(|e| e.to_string())?;
    Ok(format!("saved: {n}"))
}
pub fn load(name: &str, est: &mut State, med: &mut Measures) -> Result<String, String> {
    let txt = fs::read_to_string(folder().join(format!("{name}.json"))).map_err(|e| e.to_string())?;
    let a = read_in(&txt, est, med)?;
    Ok(if a.is_empty() { format!("loaded: {name}") } else { format!("loaded: {name} ({})", a.join("; ")) })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn new_one() -> (State, Measures) {
        let mut e = State::default();
        let m = Measures::load(&crate::BODIES); e.parts = m.cat.factory(); (e, m)
    }
    #[test] fn round_trip_is_equal() {
        let (mut e, mut m) = new_one(); e.body = "female".into(); e.parts.get_mut("eye_L").unwrap().piece = "angry".into(); e.skin = [0.2, 0.1, 0.05]; e.parts.get_mut("pants").unwrap().piece = "skirt".into(); e.parts.get_mut("glove").unwrap().values.insert("color".into(), parts::FieldValue::Color([0.5, 0.5, 0.5])); e.face.insert("brow_raise_L".into(), 0.357); e.face.insert("mouth_A".into(), 1.0); m.set_measures(&[("head", 1.234), ("leg_length", 0.85)]);
        let t = write_out(&e, &m); let (mut e2, mut m2) = new_one();
        assert_eq!(read_in(&t, &mut e2, &mut m2), Ok(vec![])); assert_eq!(write_out(&e2, &m2), t); assert_eq!((e2.parts["eye_L"].piece.as_str(), e2.parts["eye_R"].piece.as_str()), ("angry", "anime")); assert_eq!(m2.value, m.value); assert_eq!(e2.body, "female"); assert_eq!(e2.face["brow_raise_L"], 0.357); assert!(!e2.face.contains_key("mouth_A"));
    }
    #[test] fn bad_input_does_not_break() {
        let (mut e, mut m) = new_one();
        for t in ["", "{", "[]", "{}", r#"{"version":1}"#, r#"{"version":2,"body":"dragon"}"#] { assert!(read_in(t, &mut e, &mut m).is_err(), "{t}") }
        let a = read_in(r##"{"version":2,"skin":"xx","parts":{"nose":{"piece":"laser"},"wing":{},"pants":{"piece":"armor","color":"zz"}},"face":{"eye_sleepy_L":7,"mouth_A":1,"mustache":1},"measures":{"head":99,"tail":1,"foot":"a"}}"##, &mut e, &mut m).unwrap();
        assert_eq!(e.parts["pants"].piece, "pants"); assert_eq!(e.face["eye_sleepy_L"], 1.0); assert_eq!(a.len(), 11, "{a:?}"); assert_eq!(e.parts["nose"].piece, "anime"); assert_eq!(m.value["head"], 1.4); assert_eq!(m.value["foot"], 1.0);
    }
    #[test] fn imported_piece_round_trips() {
        let (mut e, mut m) = new_one(); let clean = write_out(&e, &m); assert!(!clean.contains("hat")); // an accessory only goes into the sheet when used
        let j = r##"{"version":2,"parts":{"hat":{"piece":"straw","ribbon":"#00FF00"},"shirt":{"piece":"striped","color":"#FFDDAA"},"nose":{"piece":"pig"},"ear_L":{"piece":"cat","fur":"#102030"}}}"##;
        assert_eq!(read_in(j, &mut e, &mut m), Ok(vec![])); let t = write_out(&e, &m); assert!(t.contains("#00FF00") && t.contains("#FFDDAA") && t.contains("#102030"), "{t}");
        let (mut e2, mut m2) = new_one(); assert_eq!(read_in(&t, &mut e2, &mut m2), Ok(vec![])); assert_eq!(write_out(&e2, &m2), t);
    }
    #[test] fn safe_file_name() { assert_eq!(clean_name(" ../../Zé do Pé*1 "), "Zé do Pé1"); assert_eq!(clean_name("../"), ""); }
}
