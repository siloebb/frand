//! Body controls. Only reads <body>.json (made in Blender, see blender/scripts/measures.py) and moves the bones.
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
    pub mask: Vec<String>, // order of the clothes in the body's "covers" map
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
            let o = Self::one(txt); assert!(o.mask == m.mask && o.hairstyles == m.hairstyles && o.expressions == m.expressions && o.cat == m.cat && o.scale == m.scale && o.shift == m.shift && o.limits == m.limits, "different controls on the {name} body");
            m.height.insert(name.to_string(), o.height[""]);
        }
        m
    }
    fn one(txt: &str) -> Self {
        let j: serde_json::Value = serde_json::from_str(txt).expect("measures file");
        let mapping = |k: &str| j[k].as_object().unwrap().iter().map(|(n, e)| {
            let axis = |i: usize| e[i].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
            (n.clone(), [axis(0), axis(1), axis(2)])
        }).collect();
        let limits: Vec<_> = j["controls"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v["min"].as_f64().unwrap() as f32, v["max"].as_f64().unwrap() as f32)).collect();
        let txt = |v: &serde_json::Value| v.as_str().unwrap().to_string();
        let r = &j["root"]; let n = |k: &str| r[k].as_f64().unwrap() as f32; let t = |k: &str| r[k].as_str().unwrap().to_string();
        Self {
            value: limits.iter().map(|x| (x.0.clone(), 1.0)).collect(), limits, hairstyles: serde_json::from_value(j["hairstyles"].clone()).unwrap(), cat: crate::parts::Catalog::load(&j["parts"], &j["palettes"]), expressions: crate::expression::Expressions::load(&j["expressions"]), mask: j["mask"].as_array().unwrap().iter().map(txt).collect(), scale: mapping("scale"), shift: mapping("shift"),
            root: t("bone"), hips: t("hips"), height: [(String::new(), [n("total"), n("fixed"), n("leg"), n("foot")])].into(),
        }
    }
    pub fn bone(&self, body: &str, name: &str, t: &Transform) -> Option<Bone> {
        let uses = name == self.root || name == self.hips || self.scale.contains_key(name) || self.shift.contains_key(name);
        uses.then(|| Bone { name: name.into(), scale: t.scale, place: t.translation, height: self.height[body] })
    }
    /// The worn clothes as a number: each turns on one bit, in the order of `mask`. `tally`: the standalone ones are left out.
    pub fn bits(&self, u: &crate::parts::Uses, tally: impl Fn(&str, &str) -> bool) -> u32 {
        self.mask.iter().enumerate().filter(|(_, n)| n.split_once("__").is_some_and(|(b, v)| tally(b, v) && u.get(b).is_some_and(|x| x.piece == v))).map(|(i, _)| 1 << i).sum()
    }
    pub fn set_measures(&mut self, v: &[(&str, f32)]) {
        for x in self.value.values_mut() { *x = 1.0 }
        for (k, x) in v { *self.value.get_mut(*k).expect("control") = *x }
    }
    fn factor(&self, e: &Axes) -> Vec3 { Vec3::from_array(std::array::from_fn(|i| e[i].iter().map(|k| self.value[k]).product())) }
}
pub fn apply(m: Res<Measures>, mut q: Query<(&Bone, &mut Transform)>) {
    for (o, mut t) in &mut q {
        let [total, fixed, leg, foot] = o.height;
        let f = (fixed + leg * m.value["leg_length"] + foot * m.value["foot"]) / total; // how much the hips rise
        let mut e = o.scale;
        if o.name == m.root { e *= f * m.value["height"] }
        if o.name == m.hips { e /= f }
        if let Some(x) = m.scale.get(&o.name) { e *= m.factor(x) }
        if t.scale != e { t.scale = e }
        if let Some(x) = m.shift.get(&o.name) { let p = o.place * m.factor(x); if t.translation != p { t.translation = p } }
    }
}
