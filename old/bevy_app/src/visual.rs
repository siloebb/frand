//! Stores the Visual tab options (cel shading and backdrop) in visual.json, so they return when the program opens again.
use crate::{backdrop::Backdrop, parts::{color, hexa}, Cel, State};
use bevy::prelude::*;
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}};

fn file() -> PathBuf { std::env::var("VISUAL").map(PathBuf::from).unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/visual.json").into()) }
fn write_out(k: &Cel, f: &Backdrop, author: &str, show: (bool, bool)) -> Value {
    json!({ "lang": crate::lang::now(), "author": author, "stats": show.0, "ruler": show.1, "on": k.on, "outline": k.outline, "cut": k.cut, "softness": k.softness, "three": k.three, "border": k.border, "own": k.own, "strength": k.strength, "shadow": hexa(k.shadow),
        "own_line": k.own_line, "line_light": k.line_light, "line": hexa(k.line), "backdrop": { "top": hexa(f.top), "bottom": hexa(f.bottom), "image": f.picture } })
}
/// What is missing or wrong stays as it was.
fn read_in(j: &Value, k: &mut Cel, f: &mut Backdrop) {
    if let Some(l) = j["lang"].as_str() { crate::lang::set(l) }
    let n = |c: &str, v: &mut f32, a: f32, z: f32| if let Some(x) = j[c].as_f64() { *v = (x as f32).clamp(a, z) };
    n("outline", &mut k.outline, 0.0, 6.0); n("cut", &mut k.cut, 0.2, 0.9); n("softness", &mut k.softness, 0.0, 0.25); n("border", &mut k.border, 0.0, 1.0); n("strength", &mut k.strength, 0.0, 2.0); n("line_light", &mut k.line_light, 0.0, 0.8);
    for (c, v) in [("on", &mut k.on), ("three", &mut k.three), ("own", &mut k.own), ("own_line", &mut k.own_line)] { if let Some(x) = j[c].as_bool() { *v = x } }
    // the color only changes if it is really another one: in the file it is rounded
    let c = |j: &Value, v: &mut [f32; 3]| if let Some(x) = j.as_str().and_then(color) && hexa(x) != hexa(*v) { *v = x };
    c(&j["shadow"], &mut k.shadow); c(&j["line"], &mut k.line); c(&j["backdrop"]["top"], &mut f.top); c(&j["backdrop"]["bottom"], &mut f.bottom);
    f.picture = j["backdrop"]["image"].as_str().filter(|x| !x.contains('/') && !x.contains("..")).map(str::to_string);
}
/// Returns the author's name, and whether the statistics and the ruler show.
fn open_from(p: &Path, k: &mut Cel, f: &mut Backdrop) -> (String, (bool, bool)) { let Some(j) = fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(Value::is_object) else { return default() }; read_in(&j, k, f); (j["author"].as_str().unwrap_or("").chars().take(80).collect(), (j["stats"] == true, j["ruler"] == true)) }
fn save_to(p: &Path, k: &Cel, f: &Backdrop, author: &str, show: (bool, bool)) -> std::io::Result<()> { let tmp = p.with_extension("tmp"); fs::write(&tmp, serde_json::to_string_pretty(&write_out(k, f, author, show)).unwrap() + "\n")?; fs::rename(tmp, p) }
pub fn opens(mut est: ResMut<State>) { let (mut k, mut f) = (est.cel.clone(), est.backdrop.clone()); (est.author, (est.stats, est.ruler)) = open_from(&file(), &mut k, &mut f); est.cel = k; est.backdrop = f; }
type Kept = (Cel, Backdrop, String, String, (bool, bool));
/// Saves half a second after the last change, and also on closing.
pub fn store(est: Res<State>, time: Res<Time>, leaving: MessageReader<AppExit>, mut recorded: Local<Option<Kept>>, mut seen: Local<Option<Kept>>, mut idle: Local<f32>) {
    let now = (est.cel.clone(), est.backdrop.clone(), crate::lang::now(), est.author.clone(), (est.stats, est.ruler));
    let Some(g) = recorded.as_ref() else { *recorded = Some(now.clone()); *seen = Some(now); return };
    if seen.as_ref() != Some(&now) { *seen = Some(now); *idle = 0.0; if leaving.is_empty() { return } } else { *idle += time.delta_secs() }
    let v = seen.clone().unwrap();
    if *g != v && (*idle > 0.5 || !leaving.is_empty()) { if let Err(e) = save_to(&file(), &v.0, &v.1, &v.3, v.4) { eprintln!("VISUAL not saved: {e}") } *recorded = Some(v) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn round_trip() {
        let mut k = Cel { outline: 1.25, three: true, own: false, own_line: false, line: color("#102030").unwrap(), ..default() }; let f = Backdrop { top: color("#112233").unwrap(), bottom: color("#445566").unwrap(), picture: Some("a.png".into()) };
        k.shadow = color("#AA8877").unwrap(); let (mut k2, mut f2) = (Cel::default(), Backdrop::default()); read_in(&write_out(&k, &f, "", (false, false)), &mut k2, &mut f2); assert!(k == k2); assert_eq!(f, f2);
    }
    #[test] fn show_is_kept() { let p = std::env::temp_dir().join(format!("frand_visual_{}.json", std::process::id())); save_to(&p, &Cel::default(), &Backdrop::default(), "Ana", (true, false)).unwrap(); assert_eq!(open_from(&p, &mut Cel::default(), &mut Backdrop::default()), ("Ana".into(), (true, false))); fs::remove_file(p).unwrap(); }
    #[test] fn bad_file_changes_nothing() {
        for t in ["[]", "3", r#"{"cut": "x", "on": 3, "shadow": "zz", "backdrop": {"top": 1, "image": "../../x.png"}}"#] { let (mut k, mut f) = (Cel::default(), Backdrop::default()); read_in(&serde_json::from_str(t).unwrap(), &mut k, &mut f); assert!(k == Cel::default()); assert_eq!(f, Backdrop::default()); }
        let (mut k, mut f) = (Cel::default(), Backdrop::default()); read_in(&json!({"cut": 99, "outline": -3}), &mut k, &mut f); assert_eq!((k.cut, k.outline), (0.9, 0.0)); open_from(Path::new("/not/exists"), &mut k, &mut f);
    }
    #[test] fn default_stays_default() { let (mut k, mut f) = (Cel::default(), Backdrop::default()); read_in(&write_out(&Cel::default(), &Backdrop::default(), "", (false, false)), &mut k, &mut f); assert!(k == Cel::default()); assert_eq!(f, Backdrop::default()); }
}
