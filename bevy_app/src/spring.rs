//! Sway of loose clothes (spring bones). The bones and settings come with each piece, made in Blender (see blender/scripts/springs.py).
//! Each joint has a resting place, given by the body's bones, and tries to get back there with a delay.
use bevy::{platform::collections::HashMap, prelude::*};
use crate::{Puppet, State};

const STEP: f32 = 1.0 / 120.0; // the math runs in small steps: same result on a fast or slow computer
const JOLT: f32 = 1.2; // the arm pushes at this speed at most, so nothing whips
const LEG_JOLT: f32 = 3.0; // the leg moves faster than the arm
const RISE: f32 = 0.55; // how much of the push goes to the joint above, so the lock curves instead of folding
const GONE: f32 = 0.4; // if the body jumps more than this in one frame, the clothes go along, without whipping

#[derive(Clone, Copy)] pub struct Tweak { pub freq: f32, pub damping: f32, pub cone: f32 }
/// Body part that pushes the cloth: from one point to another, with thickness.
#[derive(Clone, Copy)] pub struct Capsula { pub a: Vec3, pub b: Vec3, pub radius: f32 }
#[derive(Clone, Copy, Default)] pub struct Point { pub pos: Vec3, pub vel: Vec3, pub target: Vec3, pub emp: Vec3 }

/// `side`: which side of each arm the lock is on, while touching.
/// `far`: distance and direction (seen from the first bone in `follows`) from each arm, with the body idle, counted from the joint above. `radius`: lock thickness.
struct Link { bone: Entity, name: String, follows: Vec<(Entity, f32, Mat4)>, radius: f32, far: Vec<(f32, Vec3)>, side: Vec<Vec3> }
struct Fabric { standalone: Option<Entity>, base: String, variant: String, tweak: Tweak, links: Vec<Vec<Link>>, points: Vec<Vec<Point>>, loose: bool, legs: bool, leaf: Vec<Option<(usize, f32)>>, /** A soft part of the body: the control that says how much it sways. Nothing pushes it. */ control: Option<String> }
struct Collider { from: Entity, until: Entity, scale: Entity, radius: f32, arm: bool, leg: bool }
#[derive(Component)] pub struct Cloths { fabrics: Vec<Fabric>, colliders: Vec<Collider> }

impl Capsula {
    fn near(&self, p: Vec3) -> Vec3 { let d = self.b - self.a; self.a + d * ((p - self.a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0) }
    /// Pushes away from the thigh, but never farther than the rest position already is.
    fn push(&self, p: Vec3, target: Vec3) -> Vec3 {
        let r = self.radius.min((target - self.near(target)).length()); let c = self.near(p); let d = p - c;
        if d.length() >= r { return p }
        let to = d.try_normalize().or((target - c).try_normalize()).unwrap_or(Vec3::Y);
        c + to * r
    }
}
/// Closest points between two straight segments: how far along each one (0 to 1).
fn near2(p: Vec3, q: Vec3, a: Vec3, b: Vec3) -> (f32, f32) {
    let (d1, d2, r) = (q - p, b - a, p - a); let (l1, l2, f, c, k) = (d1.length_squared().max(1e-9), d2.length_squared().max(1e-9), d2.dot(r), d1.dot(r), d1.dot(d2));
    let den = l1 * l2 - k * k; let s = if den > 1e-9 { ((k * f - c * l2) / den).clamp(0.0, 1.0) } else { 0.0 };
    let t = ((k * s + f) / l2).clamp(0.0, 1.0); (((k * t - c) / l1).clamp(0.0, 1.0), t)
}
/// An arm in one frame. `side`: where it pushes; zero = not touching. `goes`: cloth from there to the neighboring chain (zero = loose lock). `outside`: legs only, which side of them the cloth is on with the body idle.
#[derive(Clone, Copy)] pub struct Arm { pub c: Capsula, pub side: Vec3, pub goes: Vec3, pub outside: Option<Vec3> }
/// Removes from `d` what lies along the cloth, up to the gap size: that way the leg pushes the sheet back, and not the chains sideways.
fn na_leaf(d: Vec3, goes: Vec3) -> Vec3 { let l = goes.length(); if l < 1e-6 { return d } let u = goes / l; d - u * d.dot(u).clamp(-l, l) }
/// The arm pushes the piece of lock going from `parent` to `q`. Returns the new `q`.
/// The radius is already limited: it never pushes more than the distance with the body idle, so when idle nothing moves.
/// While touching, the lock stays on the same side: if the arm passes its middle, it does not jump to the other.
fn arm(x: &mut Arm, parent: Vec3, q: Vec3, target: Vec3, max: f32) -> Vec3 {
    let c = &x.c; let (s, t) = near2(parent, q, c.a, c.b); let (p, y) = (parent.lerp(q, s), c.a.lerp(c.b, t)); let d = na_leaf(p - y, x.goes);
    if d.length() >= c.radius { x.side = Vec3::ZERO; return q }
    if s < 0.15 { return q }
    let n = d.try_normalize().or(na_leaf(target - y, x.goes).try_normalize()).unwrap_or(Vec3::Y);
    // the side follows the arm as it turns, but does not flip at once
    let to = if let Some(f) = x.outside { if n.dot(f) < 0.0 { -n } else { n } } else if x.side == Vec3::ZERO || n.dot(x.side) > 0.0 { n } else { x.side };
    x.side = to; q + to * ((c.radius - d.dot(to)) / s.max(0.5)).clamp(0.0, max * ((s - 0.15) / 0.35).min(1.0)) // near the root it pushes little
}
/// One chain, one frame. The first point stays attached; the others sway.
/// `strength`: 0 = stiff, 1 = normal, 2 = sways twice as much. Changes the size of the sway, not the speed.
pub fn walk(c: &mut [Point], targets: &[Vec3], dt: f32, adj: Tweak, cols: &[Capsula], arms: &mut [Vec<Arm>], strength: f32) {
    let n = (dt / STEP).ceil().clamp(1.0, 12.0) as usize; let h = dt.min(n as f32 * STEP) / n as f32;
    if h <= 0.0 { return }
    let before: Vec<Vec3> = c.iter().map(|p| p.target).collect(); let w = std::f32::consts::TAU * adj.freq;
    let cone = if strength > 1.0 { (adj.cone * strength).min(80.0) } else { adj.cone };
    for k in 1..=n {
        let f = k as f32 / n as f32;
        // how much the point is carried along with the body: all (strength 0), none (1) or the opposite way (2)
        for j in 0..c.len() { let new_one = before[j].lerp(targets[j], f); let carry = (new_one - c[j].target) * (1.0 - strength); c[j].pos += carry; c[j].target = new_one }
        c[0].pos = c[0].target; c[0].vel = Vec3::ZERO;
        let mut rise = vec![Vec3::ZERO; c.len()];
        for j in (1..c.len().saturating_sub(1)).rev() { rise[j] = (c[j + 1].emp + rise[j + 1]) * RISE }
        for j in 1..c.len() {
            let (parent, p) = (c[j - 1], c[j]);
            let mut v = p.vel + (p.target - p.pos) * (w * w * h); v /= 1.0 + 2.0 * adj.damping * w * h;
            let mut q = p.pos + v * h + rise[j]; let livre = q;
            if let Some(b) = arms.get_mut(j) { for x in b { q = arm(x, parent.pos, q, p.target, if x.outside.is_some() { LEG_JOLT } else { JOLT } * h) } }
            c[j].emp = q - livre;
            for x in cols { q = x.push(q, p.target) }
            // locked length and a cone around the rest position
            let rest_pose = p.target - parent.target; let l = rest_pose.length();
            let r = rest_pose.try_normalize().unwrap_or(Vec3::NEG_Y); let mut d = (q - parent.pos).try_normalize().unwrap_or(r);
            let ang = r.angle_between(d); let max = cone.to_radians();
            if ang > max { let axis = r.cross(d).try_normalize().unwrap_or(r.any_orthonormal_vector()); d = Quat::from_axis_angle(axis, max) * r }
            q = parent.pos + d * l;
            c[j].vel = (q - p.pos) / h; c[j].pos = q;
        }
    }
}

/// The body loaded: what pushes the clothes, and its soft parts. The clothes arrive later, each with its piece. `txt` is the body's character.json.
pub fn on(txt: &str, by_name: &HashMap<String, Entity>, idle: impl Fn(Entity) -> Mat4) -> Cloths {
    let j: serde_json::Value = serde_json::from_str(txt).expect("body json");
    let find = |v: &serde_json::Value| by_name[v.as_str().unwrap()]; let num = |v: &serde_json::Value| v.as_f64().unwrap() as f32;
    let fabrics = j["soft"]["springs"].as_array().into_iter().flatten().map(|m| fabric(m, "", "", None, by_name, &idle, &[])).collect();
    Cloths { fabrics, colliders: j["colliders"].as_array().unwrap().iter().map(|c| Collider { from: find(&c["from"]), until: find(&c["until"]), scale: find(&c["scale"]), radius: num(&c["radius"]), arm: c["arm"].as_bool().unwrap_or(false), leg: c["leg"].as_bool().unwrap_or(false) }).collect() }
}
impl Cloths {
    /// A standalone piece arrived: `by_name` has the body's bones and its spring ones.
    pub fn put(&mut self, piece: Entity, base: &str, variant: &str, springs: &[serde_json::Value], by_name: &HashMap<String, Entity>, idle: impl Fn(Entity) -> Mat4) {
        for m in springs { let t = fabric(m, base, variant, Some(piece), by_name, &idle, &self.colliders); self.fabrics.push(t) }
    }
    pub fn strip(&mut self, piece: Entity) { self.fabrics.retain(|t| t.standalone != Some(piece)) }
}
fn fabric(m: &serde_json::Value, b: &str, v: &str, standalone: Option<Entity>, by_name: &HashMap<String, Entity>, idle: &impl Fn(Entity) -> Mat4, colliders: &[Collider]) -> Fabric {
    let find = |v: &serde_json::Value| by_name[v.as_str().unwrap()]; let num = |v: &serde_json::Value| v.as_f64().unwrap() as f32; let where_ = |e: Entity| idle(e).w_axis.truncate();
        let legs = m["legs"].as_bool().unwrap_or(false);
        let mut links: Vec<Vec<Link>> = m["chains"].as_array().unwrap().iter().map(|c| c.as_array().unwrap().iter().map(|e| {
            let bone = find(&e["bone"]); let home = idle(bone);
            let follows = e["follows"].as_object().unwrap().iter().filter(|x| num(x.1) > 0.0).map(|(n, w)| { let s = by_name[n]; (s, num(w), idle(s).inverse() * home) }).collect();
            Link { bone, name: e["bone"].as_str().unwrap().into(), follows, radius: num(&e["radius"]), far: vec![], side: vec![] }
        }).collect()).collect();
        let leaf: Vec<Option<(usize, f32)>> = (0..links.len()).map(|k| { let x = m["leaf"].get(k)?.as_array()?; Some((x[0].as_u64()? as usize, num(&x[1]))) }).collect();
        let home: Vec<Vec<Vec3>> = links.iter().map(|c| c.iter().map(|e| where_(e.bone)).collect()).collect();
        let control = m["motion"].as_str().map(str::to_string);
        for (k, c) in links.iter_mut().enumerate().filter(|_| control.is_none()) { for j in 1..c.len() {
            let goes = leaf[k].map_or(Vec3::ZERO, |(v, m)| (home[v][j] - home[k][j]).normalize_or_zero() * m);
            let (p, q) = (home[k][j - 1], home[k][j]); let spin = c[j].follows.first().map_or(Quat::IDENTITY, |x| idle(x.0).to_scale_rotation_translation().1);
            c[j].far = colliders.iter().filter(|x| x.arm && (legs || !x.leg)).map(|x| { let (a, b) = (where_(x.from), where_(x.until)); let (s, t) = near2(p, q, a, b); let d = na_leaf(p.lerp(q, s) - a.lerp(b, t), goes); (d.length(), spin.inverse() * d.normalize_or_zero()) }).collect();
        } }
        let points = links.iter().map(|c| vec![Point::default(); c.len()]).collect();
        Fabric { standalone, base: b.into(), variant: v.into(), tweak: Tweak { freq: num(&m["freq"]), damping: num(&m["damping"]), cone: num(&m["cone"]) }, links, points, loose: false, legs, leaf, control }
}
/// Runs after the body is already in the frame's pose.
pub fn sways(time: Res<Time>, est: Res<State>, med: Res<crate::Measures>, mut q: Query<(&Puppet, &mut Cloths)>, mut g: Query<&mut GlobalTransform>) {
    for (b, mut cloths) in &mut q {
        let Cloths { fabrics, colliders } = &mut *cloths;
        let measured = colliders.iter().map(|c| {
            let e = g.get(c.scale).map(|x| x.to_matrix().x_axis.truncate().length()).unwrap_or(1.0); let p = |x| g.get(x).map(|x| x.translation()).unwrap_or_default();
            (c.arm, c.leg, e, Capsula { a: p(c.from), b: p(c.until), radius: c.radius })
        });
        let (arms, body): (Vec<_>, Vec<_>) = measured.partition(|x: &(bool, bool, f32, Capsula)| x.0);
        let cols: Vec<Capsula> = body.iter().map(|(_, _, e, c)| Capsula { radius: c.radius * e, ..*c }).collect();
        for t in fabrics {
            if b.0 != est.body || t.standalone.is_none() && t.control.is_none() && est.parts.get(&t.base).is_none_or(|x| x.piece != t.variant) { t.loose = false; continue }
            let strength = match &t.control { Some(k) => med.value.get(k).copied().unwrap_or(1.0), None => med.cat.motion(&est.parts, &t.base) }; let soft = t.control.is_some();
            // in the photo test time is frozen: no sway, unless the photo asks (step)
            let dt = match (est.fixed_time, est.step) { (_, Some(p)) => Some(p), (Some(_), None) => None, _ => Some(time.delta_secs()) };
            // which side each joint's cloth is on, as in the previous frame
            let gaps: Vec<Vec<Vec3>> = t.points.iter().enumerate().map(|(k, c)| match t.leaf[k] { Some((v, m)) => c.iter().zip(&t.points[v]).map(|(a, b)| (b.pos - a.pos).normalize_or_zero() * m).collect(), None => vec![Vec3::ZERO; c.len()] }).collect();
            for ((links, points), gaps) in t.links.iter_mut().zip(&mut t.points).zip(&gaps) {
                let homes: Vec<Mat4> = links.iter().map(|e| e.follows.iter().fold(Mat4::ZERO, |m, (s, w, rel)| m + g.get(*s).map(|x| x.to_matrix()).unwrap_or(Mat4::IDENTITY) * *rel * *w) * Mat4::from_scale(if soft { med.grows(&e.name) } else { Vec3::ONE })).collect();
                let targets: Vec<Vec3> = homes.iter().map(|m| m.w_axis.truncate()).collect();
                let skipped = (targets[0] - points[0].target).length() > GONE;
                match dt.filter(|_| t.loose && est.spring && !skipped) {
                    Some(dt) => {
                        let alt = med.value.get("height").copied().unwrap_or(1.0);
                        let turns: Vec<Quat> = links.iter().map(|x| x.follows.first().and_then(|y| g.get(y.0).ok()).map_or(Quat::IDENTITY, |y| y.rotation())).collect();
                        let mut bs: Vec<Vec<Arm>> = links.iter().zip(&homes).zip(gaps).zip(&turns).map(|(((x, home), goes), spin)| {
                            let at = home.x_axis.truncate().length();
                            arms.iter().filter(|y| t.legs || !y.1).zip(&x.far).enumerate().map(|(k, ((_, leg, e, c), l))| Arm { outside: leg.then(|| *spin * l.1), goes: *goes, side: x.side.get(k).copied().unwrap_or_default(), c: Capsula { radius: (c.radius * e + x.radius * at).min(l.0 * alt) * strength.min(1.0), ..*c } }).collect()
                        }).collect();
                        walk(points, &targets, dt, t.tweak, if soft { &[] } else { &cols }, &mut bs, strength);
                        for (x, b) in links.iter_mut().zip(&bs) { x.side = b.iter().map(|y| y.side).collect() }
                    }
                    None => { links.iter_mut().for_each(|x| x.side.clear()); for (p, a) in points.iter_mut().zip(&targets) { *p = Point { pos: *a, vel: Vec3::ZERO, target: *a, emp: Vec3::ZERO } } }
                }
                for (j, (e, home)) in links.iter().zip(&homes).enumerate() {
                    let (x, y) = if j + 1 < links.len() { (j, j + 1) } else { (j - 1, j) };
                    let (r, d) = ((targets[y] - targets[x]).normalize_or_zero(), (points[y].pos - points[x].pos).normalize_or_zero());
                    let yaw = if r == Vec3::ZERO || d == Vec3::ZERO { Quat::IDENTITY } else { Quat::from_rotation_arc(r, d) };
                    let mut a = bevy::math::Affine3A::from_mat4(Mat4::from_quat(yaw) * *home); a.translation = points[j].pos.into();
                    if let Ok(mut x) = g.get_mut(e.bone) { *x = GlobalTransform::from(a) }
                }
            }
            t.loose = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ADJ: Tweak = Tweak { freq: 1.7, damping: 0.4, cone: 28.0 };
    fn chain() -> (Vec<Point>, Vec<Vec3>) { let a: Vec<Vec3> = (0..3).map(|i| Vec3::new(0.0, -0.1 * i as f32, 0.0)).collect(); (a.iter().map(|x| Point { pos: *x, vel: Vec3::ZERO, target: *x, emp: Vec3::ZERO }).collect(), a) }
    fn check(c: &[Point]) {
        for j in 1..c.len() {
            assert!(c[j].pos.is_finite()); let d = c[j].pos - c[j - 1].pos; assert!((d.length() - (c[j].target - c[j - 1].target).length()).abs() < 1e-3);
            assert!((c[j].target - c[j - 1].target).angle_between(d) < 28.5f32.to_radians());
        }
    }
    #[test] fn idle_does_not_move() { let (mut c, a) = chain(); for _ in 0..300 { walk(&mut c, &a, 1.0 / 60.0, ADJ, &[], &mut [], 1.0) } for (p, x) in c.iter().zip(&a) { assert!((p.pos - x).length() < 1e-4) } }
    #[test] fn lags_and_returns() {
        let (mut c, a) = chain(); let b: Vec<Vec3> = a.iter().map(|x| *x + Vec3::X * 0.05).collect();
        walk(&mut c, &b, 1.0 / 60.0, ADJ, &[], &mut [], 1.0); assert!(c[2].pos.x < 0.045, "did not lag: {}", c[2].pos.x); check(&c);
        let (mut passed, mut flipped, mut side) = (0.0f32, 0, -1.0f32);
        for _ in 0..240 { walk(&mut c, &b, 1.0 / 60.0, ADJ, &[], &mut [], 1.0); check(&c); let d = c[2].pos.x - 0.05; passed = passed.max(d); if d * side < -1e-5 { flipped += 1; side = -side } }
        assert!(passed > 0.0005 && flipped < 12, "passed {passed} flipped {flipped}"); assert!((c[2].pos - b[2]).length() < 1e-3);
    }
    #[test] fn jolts_do_not_explode() {
        let (mut c, a) = chain(); let mut s = 7u32; let mut rnd = || { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s >> 16) as f32 / 65535.0 - 0.5 };
        for _ in 0..2000 { let d = Vec3::new(rnd(), rnd(), rnd()) * 0.5; let b: Vec<Vec3> = a.iter().map(|x| *x + d).collect(); walk(&mut c, &b, (rnd() + 0.5) * 0.4, ADJ, &[], &mut [], 1.0); check(&c) }
        let before = c.clone(); let b: Vec<Vec3> = c.iter().map(|p| p.target).collect(); walk(&mut c, &b, 0.0, ADJ, &[], &mut [], 1.0); assert!(c[2].pos == before[2].pos);
    }
    #[test] fn frame_rate_does_not_matter() {
        let end = |fps: usize| { let (mut c, a) = chain(); for i in 1..=fps { let x = (i as f32 / fps as f32 * 6.0).sin() * 0.08; let b: Vec<Vec3> = a.iter().map(|y| *y + Vec3::X * x).collect(); walk(&mut c, &b, 1.0 / fps as f32, ADJ, &[], &mut [], 1.0) } c[2].pos };
        let (x, y) = (end(30), end(120)); assert!((x - y).length() < 0.012, "{x} {y}");
    }
    #[test] fn strength_changes_the_size() {
        let larger = |strength: f32| { let (mut c, a) = chain(); let mut m = 0.0f32; for i in 1..=240 { let x = (i as f32 / 60.0 * 5.0).sin() * 0.02; let b: Vec<Vec3> = a.iter().map(|y| *y + Vec3::X * x).collect(); walk(&mut c, &b, 1.0 / 60.0, ADJ, &[], &mut [], strength); m = m.max((c[2].pos - c[2].target).length()) } m };
        let (z, u, d) = (larger(0.0), larger(1.0), larger(2.0)); assert!(z < 1e-4 && u > 0.005 && (d / u - 2.0).abs() < 0.25, "{z} {u} {d}");
    }
    #[test] fn max_strength_does_not_explode() {
        let (mut c, a) = chain(); let mut s = 3u32; let mut rnd = || { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s >> 16) as f32 / 65535.0 - 0.5 };
        for _ in 0..2000 { let d = Vec3::new(rnd(), rnd(), rnd()) * 0.5; let b: Vec<Vec3> = a.iter().map(|x| *x + d).collect(); walk(&mut c, &b, (rnd() + 0.5) * 0.4, ADJ, &[], &mut [], 2.5); for j in 1..3 { let d = c[j].pos - c[j - 1].pos; assert!(c[j].pos.is_finite() && (d.length() - 0.1).abs() < 1e-3) } }
        let b: Vec<Vec3> = c.iter().map(|p| p.target).collect(); for _ in 0..600 { walk(&mut c, &b, 1.0 / 60.0, ADJ, &[], &mut [], 2.5) } assert!((c[2].pos - b[2]).length() < 1e-3);
    }
    #[test] fn thigh_pushes() { let k = Capsula { a: Vec3::ZERO, b: Vec3::NEG_Y, radius: 0.06 }; let p = k.push(Vec3::new(0.01, -0.5, 0.0), Vec3::new(0.1, -0.5, 0.0)); assert!((p.x - 0.06).abs() < 1e-5); assert_eq!(k.push(Vec3::new(0.2, -0.5, 0.0), Vec3::X), Vec3::new(0.2, -0.5, 0.0)); }
    #[test] fn arm_pushes_and_releases() {
        let (mut c, a) = chain(); let k = Capsula { a: Vec3::new(-0.3, -0.15, -0.01), b: Vec3::new(0.3, -0.15, -0.01), radius: 0.03 }; let b = Arm { c: k, side: Vec3::ZERO, goes: Vec3::ZERO, outside: None }; let mut bs = vec![vec![], vec![b], vec![b]];
        for _ in 0..120 { walk(&mut c, &a, 1.0 / 60.0, ADJ, &[], &mut bs, 1.0); check(&c) }
        let (s, t) = near2(c[1].pos, c[2].pos, k.a, k.b); let d = (c[1].pos.lerp(c[2].pos, s) - k.a.lerp(k.b, t)).length(); assert!(d > 0.027, "went in {d}");
        let before = c[2].pos; for _ in 0..60 { walk(&mut c, &a, 1.0 / 60.0, ADJ, &[], &mut bs, 1.0) } assert!((c[2].pos - before).length() < 2e-3, "shakes {}", (c[2].pos - before).length());
        for _ in 0..240 { walk(&mut c, &a, 1.0 / 60.0, ADJ, &[], &mut [], 1.0) } assert!((c[2].pos - a[2]).length() < 1e-3);
    }
    #[test] fn leg_does_not_pass_between_two_chains() {
        // cloth of two chains, 7 cm apart; the leg comes right in the middle, from behind
        let mut cs: Vec<(Vec<Point>, Vec<Vec3>)> = [-0.035f32, 0.035].iter().map(|x| { let (mut c, a) = chain(); for p in &mut c { p.pos.x = *x; p.target.x = *x } (c, a.iter().map(|y| *y + Vec3::X * *x).collect()) }).collect();
        for i in 0..120 { let z = -0.06 + 0.06 * (i as f32 / 60.0).min(1.0); let k = Capsula { a: Vec3::new(0.0, -0.05, z), b: Vec3::new(0.0, -0.4, z), radius: 0.03 };
            for (n, (c, a)) in cs.iter_mut().enumerate() { let b = Arm { c: k, side: Vec3::ZERO, goes: Vec3::X * if n == 0 { 0.035 } else { -0.035 }, outside: Some(Vec3::Z) }; walk(c, a, 1.0 / 60.0, ADJ, &[], &mut [vec![], vec![b], vec![b]], 1.0); check(c) } }
        for (c, _) in &cs { assert!(c[2].pos.z > 0.02, "passed {}", c[2].pos); assert!((c[2].pos.x.abs() - 0.035).abs() < 0.01, "opened {}", c[2].pos) }
    }
    #[test] fn passing_arm_does_not_explode() {
        let (mut c, a) = chain(); let b = Arm { c: Capsula { a: Vec3::ZERO, b: Vec3::ZERO, radius: 0.0 }, side: Vec3::ZERO, goes: Vec3::ZERO, outside: None }; let mut bs = vec![vec![], vec![b], vec![b]];
        for i in 0..1200 { let z = (i as f32 / 60.0 * 7.0).sin() * 0.2; let k = Capsula { a: Vec3::new(-0.3, -0.12, z), b: Vec3::new(0.3, -0.18, z), radius: 0.05 }; for b in bs.iter_mut().flatten() { b.c = k } let before = c[2].pos; walk(&mut c, &a, 1.0 / 60.0, ADJ, &[], &mut bs, 1.0); check(&c); assert!((c[2].pos - before).length() < 0.06) }
    }
}
