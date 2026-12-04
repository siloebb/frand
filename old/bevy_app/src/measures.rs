//! Body controls. Only reads the body's character.json (made in Blender, see blender/scripts/measures.py) and moves the bones.
use bevy::prelude::*;
use std::collections::BTreeMap;

type Axes = [Vec<String>; 3];
#[derive(Resource, Clone, PartialEq)]
pub struct Measures {
    pub limits: Vec<(String, f32, f32)>,
    only: BTreeMap<String, Vec<String>>, // controls that not every body has: which ones do
    pub value: BTreeMap<String, f32>,
    pub hairstyles: BTreeMap<String, BTreeMap<String, String>>, // ready hairstyles: which variant each part uses
    pub cat: crate::parts::Catalog, // parts, pieces and fields
    pub expressions: crate::expression::Expressions,
    scale: BTreeMap<String, Axes>,
    shift: BTreeMap<String, Axes>,
    root: String, hips: String,
    height: BTreeMap<String, [f32; 4]>, // per body: total, fixed, leg, foot
}
fn limits(j: &serde_json::Value) -> Vec<(String, f32, f32)> { j.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v["min"].as_f64().unwrap() as f32, v["max"].as_f64().unwrap() as f32)).collect() }
fn axes(j: &serde_json::Value) -> BTreeMap<String, Axes> { j.as_object().into_iter().flatten().map(|(n, e)| (n.clone(), std::array::from_fn(|i| e[i].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()))).collect() }
/// Bone moved by the controls, with its factory position.
#[derive(Component)] pub struct Bone { name: String, scale: Vec3, place: Vec3, height: [f32; 4] }

impl Measures {
    /// The bodies share the same controls; only the hip height is each one's own.
    pub fn load(bodies: &[(&str, &str)]) -> Self {
        let mut m = Self::one(bodies[0].1);
        for (name, txt) in bodies {
            let o = Self::one(txt); assert!(o.hairstyles == m.hairstyles && o.expressions == m.expressions && o.cat == m.cat && o.scale.iter().all(|x| m.scale.get(x.0) == Some(x.1)) && o.shift == m.shift && o.limits[..] == m.limits[..o.limits.len()], "different controls on the {name} body");
            m.height.insert(name.to_string(), o.height[""]);
            let j: serde_json::Value = serde_json::from_str(txt).expect("measures file"); // soft parts (blender/scripts/soft.py)
            for (k, a, z) in limits(&j["soft"]["controls"]) { m.only.entry(k.clone()).or_default().push(name.to_string()); m.value.insert(k.clone(), 1.0); if !m.limits.iter().any(|x| x.0 == k) { m.limits.push((k, a, z)) } }
            m.scale.extend(axes(&j["soft"]["scale"]));
        }
        crate::standalone::Standalones::load().complete(&mut m.cat); m
    }
    fn one(txt: &str) -> Self {
        let j: serde_json::Value = serde_json::from_str(txt).expect("measures file");
        let limits = limits(&j["controls"]);
        let r = &j["root"]; let n = |k: &str| r[k].as_f64().unwrap() as f32; let t = |k: &str| r[k].as_str().unwrap().to_string();
        Self {
            value: limits.iter().map(|x| (x.0.clone(), 1.0)).collect(), limits, only: default(), hairstyles: serde_json::from_value(j["hairstyles"].clone()).unwrap(), cat: crate::parts::Catalog::load(&j["parts"], &j["palettes"]), expressions: crate::expression::Expressions::load(&j["expressions"]), scale: axes(&j["scale"]), shift: axes(&j["shift"]),
            root: t("bone"), hips: t("hips"), height: [(String::new(), [n("total"), n("fixed"), n("leg"), n("foot")])].into(),
        }
    }
    /// Does this body have the control?
    pub fn has(&self, body: &str, control: &str) -> bool { self.only.get(control).is_none_or(|b| b.iter().any(|x| x == body)) }
    /// How much the controls enlarge a bone.
    pub fn grows(&self, name: &str) -> Vec3 { self.scale.get(name).map_or(Vec3::ONE, |x| self.factor(x)) }
    pub fn bone(&self, body: &str, name: &str, t: &Transform) -> Option<Bone> {
        let uses = name == self.root || name == self.hips || self.scale.contains_key(name) || self.shift.contains_key(name);
        uses.then(|| Bone { name: name.into(), scale: t.scale, place: t.translation, height: self.height[body] })
    }
    pub fn set_measures(&mut self, v: &[(&str, f32)]) {
        for x in self.value.values_mut() { *x = 1.0 }
        for (k, x) in v { *self.value.get_mut(*k).expect("control") = *x }
    }
    /// Scale and place of a bone with the current measures, from the factory ones.
    pub fn place(&self, body: &str, name: &str, scale: Vec3, place: Vec3) -> (Vec3, Vec3) { self.moved(self.height[body], name, scale, place) }
    fn moved(&self, [total, fixed, leg, foot]: [f32; 4], name: &str, mut e: Vec3, place: Vec3) -> (Vec3, Vec3) {
        let f = (fixed + leg * self.value["leg_length"] + foot * self.value["foot"]) / total; // how much the hips rise
        if name == self.root { e *= f * self.value["height"] }
        if name == self.hips { e /= f }
        if let Some(x) = self.scale.get(name) { e *= self.factor(x) }
        (e, self.shift.get(name).map_or(place, |x| place * self.factor(x)))
    }
    fn factor(&self, e: &Axes) -> Vec3 { Vec3::from_array(std::array::from_fn(|i| e[i].iter().map(|k| self.value[k]).product())) }
}
pub fn apply(m: Res<Measures>, mut q: Query<(&Bone, &mut Transform)>) {
    for (o, mut t) in &mut q {
        let (e, p) = m.moved(o.height, &o.name, o.scale, o.place);
        if t.scale != e { t.scale = e }
        if m.shift.contains_key(&o.name) && t.translation != p { t.translation = p }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn soft_parts_only_where_they_exist() {
        let mut m = Measures::load(&crate::BODIES); for k in ["breast", "breast_motion"] { assert!(m.has("female", k) && !m.has("male", k), "{k}"); assert_eq!(m.value[k], 1.0) } assert!(m.has("male", "height") && m.has("female", "height"));
        let n = "mixamorig:soft_breast_L"; assert_eq!(m.grows(n), Vec3::ONE); m.set_measures(&[("breast", 1.4)]); assert_eq!(m.grows(n), Vec3::splat(1.4)); assert_eq!(m.grows("other"), Vec3::ONE);
    }
}
