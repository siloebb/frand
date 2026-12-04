//! Face expressions. The list of controls and the presets come from Blender, in the body's .frand (recipe: blender/expressions.json).
use crate::{measures::Measures, State};
use bevy::{mesh::morph::MorphWeights, prelude::*};
use std::collections::BTreeMap;

pub type Look = BTreeMap<String, f32>;
#[derive(Clone, PartialEq, Default)]
pub struct Expressions { pub controls: Vec<String>, pub speech: Vec<String>, pub presets: BTreeMap<String, Look> }
impl Expressions {
    pub fn load(j: &serde_json::Value) -> Self {
        let read_in = |k: &str| serde_json::from_value(j[k].clone()).expect("expressions");
        Self { controls: read_in("controls"), speech: read_in("speech"), presets: serde_json::from_value(j["presets"].clone()).expect("expressions") }
    }
    /// Blinking and talking are temporary: they are not part of the expression and do not go into the sheet.
    pub fn from_expression(&self, k: &str) -> bool { !k.starts_with("blink") && !self.speech.iter().any(|x| x == k) }
    /// Only what belongs to the expression and is not zero, with 3 decimals: used to compare and to save.
    pub fn clean(&self, c: &Look) -> Look {
        self.controls.iter().filter(|k| self.from_expression(k)).filter_map(|k| c.get(k).filter(|v| **v > 0.0005).map(|v| (k.clone(), (v * 1000.0).round() / 1000.0))).collect()
    }
    pub fn express(&self, c: &mut Look, new_one: &Look) { for k in &self.controls { if self.from_expression(k) { c.insert(k.clone(), new_one.get(k).copied().unwrap_or(0.0)); } } }
}
/// How much a shape key is worth. The same math is in the Blender drivers (pieces_panel.py, "blend").
pub fn weight(name: &str, c: &Look, ex: &Expressions) -> f32 {
    let v = |k: &str| c.get(k).copied().unwrap_or(0.0);
    let total = |f: &dyn Fn(&str) -> bool| ex.controls.iter().filter(|k| f(k)).map(|k| v(k)).sum::<f32>();
    let blinks = |l: &str| v(&format!("blink{l}")) * (1.0 - v(&format!("eye_happy{l}"))); // a happy eye is already closed: it does not blink
    if let Some(l) = name.strip_prefix("blink") { blinks(l) } else if name.starts_with("eye_") { // eyelids: together they never pass 1, and they vanish while the eye blinks
        let l = &name[name.len() - 2..];
        v(name) / total(&|k| k.starts_with("eye_") && k.ends_with(l)).max(1.0) * (1.0 - blinks(l))
    } else if name.starts_with("mouth_") && ex.from_expression(name) { // expression mouth: loses strength while talking
        v(name) / total(&|k| k.starts_with("mouth_") && ex.from_expression(k)).max(1.0) * (1.0 - 0.6 * total(&|k| !ex.from_expression(k) && k.starts_with("mouth_")).min(1.0))
    } else { v(name) }
}
/// Blinks, talks and changes expression gradually; each shape key follows the control of the same name.
pub fn face(time: Res<Time>, est: Res<State>, med: Res<Measures>, meshes: Res<Assets<Mesh>>, mut q: Query<&mut MorphWeights>, mut alive: Local<Look>) {
    let (t, dt, ex) = (time.elapsed_secs(), time.delta_secs(), &med.expressions);
    if est.fixed_time.is_some() { alive.clone_from(&est.face) } else {
        let seq = ["mouth_A", "mouth_closed", "mouth_E", "mouth_O", "mouth_I", "mouth_U", "mouth_A", "mouth_O", "mouth_closed"];
        let syllable = seq[(t / 0.17) as usize % seq.len()];
        let f = t % 2.6; let blinks = if !est.blink { 0.0 } else if f < 0.09 { f / 0.09 } else if f < 0.13 { 1.0 } else if f < 0.26 { 1.0 - (f - 0.13) / 0.13 } else { 0.0 };
        for k in &ex.controls {
            let wanted = est.face.get(k).copied().unwrap_or(0.0);
            let v = alive.entry(k.clone()).or_default();
            let speech = ex.speech.iter().any(|x| x == k);
            if k.starts_with("blink") { *v = wanted.max(blinks); continue }
            let target = if speech && est.talk { if k == syllable { 1.0 } else { 0.0 } } else { wanted };
            *v += (target - *v) * (dt * if speech { 16.0 } else { 12.0 }).min(1.0); // a new expression comes in over about 0.2 s
            if (*v - target).abs() < 0.001 { *v = target }
        }
    }
    let weights: Look = ex.controls.iter().map(|k| (k.clone(), weight(k, &alive, ex))).collect(); // one calculation per frame, for every piece
    for mut m in &mut q {
        let Some(names) = m.first_mesh().and_then(|h| meshes.get(h)).and_then(|x| x.morph_target_names()) else { continue };
        let new_one = |n: &String| weights.get(n).copied().unwrap_or(0.0);
        if m.weights().iter().zip(names).any(|(v, n)| *v != new_one(n)) { for (v, n) in m.weights_mut().iter_mut().zip(names) { *v = new_one(n) } }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ex() -> Expressions { Measures::load(&crate::BODIES).expressions }
    fn look(v: &[(&str, f32)]) -> Look { v.iter().map(|x| (x.0.to_string(), x.1)).collect() }
    #[test] fn blink_hides_the_eyelid() { let e = ex(); let c = look(&[("eye_angry_L", 1.0), ("eye_angry_R", 1.0), ("blink_L", 0.75)]); assert_eq!(weight("eye_angry_L", &c, &e), 0.25); assert_eq!(weight("eye_angry_R", &c, &e), 1.0); }
    #[test] fn happy_eye_does_not_blink() { let e = ex(); let c = look(&[("eye_happy_L", 1.0), ("blink_L", 1.0), ("blink_R", 1.0)]); assert_eq!((weight("blink_L", &c, &e), weight("eye_happy_L", &c, &e), weight("blink_R", &c, &e)), (0.0, 1.0, 1.0)); }
    #[test] fn never_above_one() { let e = ex(); let c = look(&[("eye_angry_L", 1.0), ("eye_sleepy_L", 1.0), ("mouth_laugh", 1.0), ("mouth_sad", 1.0), ("mouth_A", 1.0)]); assert_eq!(weight("eye_sleepy_L", &c, &e), 0.5); assert!((weight("mouth_laugh", &c, &e) - 0.2).abs() < 1e-6); assert_eq!(weight("mouth_A", &c, &e), 1.0); }
    #[test] fn presets_use_existing_controls() { let e = ex(); assert!(e.presets.len() >= 10); for (n, p) in &e.presets { for (k, v) in p { assert!(e.controls.contains(k) && e.from_expression(k) && *v > 0.0 && *v <= 1.0, "{n} {k}") } assert_eq!(&e.clean(p), p, "{n}") } }
}
