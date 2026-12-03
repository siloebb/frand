//! Body controls. Only reads the body's character.json (made in Blender, see blender/scripts/measures.py) and moves the bones.
use bevy::prelude::*;
use std::collections::BTreeMap;

type Axes = [Vec<String>; 3];
#[derive(Resource, Clone, PartialEq)]
pub struct Measures {
    pub limits: Vec<(String, f32, f32)>,
    pub value: BTreeMap<String, f32>,
    pub hairstyles: BTreeMap<String, BTreeMap<String, String>>, // ready hairstyles: which variant each part uses
    pub cat: crate::parts::Catalog, // parts, pieces and fields
    pub expressions: crate::expression::Expressions,
    scale: BTreeMap<String, Axes>,
    shift: BTreeMap<String, Axes>,
    root: String, hips: String,
    height: BTreeMap<String, [f32; 4]>, // per body: total, fixed, leg, foot
}
/// Bone moved by the controls, with its factory position.
#[derive(Component)] pub struct Bone { name: String, scale: Vec3, place: Vec3, height: [f32; 4] }

impl Measures {
    /// The bodies share the same controls; only the hip height is each one's own.
    pub fn load(bodies: &[(&str, &str)]) -> Self {
        let mut m = Self::one(bodies[0].1);
        for (name, txt) in bodies {
            let o = Self::one(txt); assert!(o.hairstyles == m.hairstyles && o.expressions == m.expressions && o.cat == m.cat && o.scale == m.scale && o.shift == m.shift && o.limits == m.limits, "different controls on the {name} body");
            m.height.insert(name.to_string(), o.height[""]);
        }
        crate::standalone::Standalones::load().complete(&mut m.cat); m
    }
    fn one(txt: &str) -> Self {
        let j: serde_json::Value = serde_json::from_str(txt).expect("measures file");
        let mapping = |k: &str| j[k].as_object().unwrap().iter().map(|(n, e)| {
            let axis = |i: usize| e[i].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
            (n.clone(), [axis(0), axis(1), axis(2)])
        }).collect();
        let limits: Vec<_> = j["controls"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v["min"].as_f64().unwrap() as f32, v["max"].as_f64().unwrap() as f32)).collect();
        let r = &j["root"]; let n = |k: &str| r[k].as_f64().unwrap() as f32; let t = |k: &str| r[k].as_str().unwrap().to_string();
        Self {
            value: limits.iter().map(|x| (x.0.clone(), 1.0)).collect(), limits, hairstyles: serde_json::from_value(j["hairstyles"].clone()).unwrap(), cat: crate::parts::Catalog::load(&j["parts"], &j["palettes"]), expressions: crate::expression::Expressions::load(&j["expressions"]), scale: mapping("scale"), shift: mapping("shift"),
            root: t("bone"), hips: t("hips"), height: [(String::new(), [n("total"), n("fixed"), n("leg"), n("foot")])].into(),
        }
    }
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
