//! Balanco das roupas soltas (spring bones). Os ossos e os ajustes vem de <corpo>.json, feito no Blender (ver blender/scripts/molas.py).
//! Cada junta tem um lugar de repouso, dado pelos ossos do corpo, e tenta voltar para la com atraso.
use bevy::{platform::collections::HashMap, prelude::*};
use crate::{Boneco, Estado};

const PASSO: f32 = 1.0 / 120.0; // a conta anda em passos pequenos: da igual em computador rapido ou lento
const SUMIU: f32 = 0.4; // se o corpo pular mais que isso num quadro, a roupa vai junto, sem chicotear

#[derive(Clone, Copy)] pub struct Ajuste { pub freq: f32, pub amortece: f32, pub cone: f32 }
/// Coxa que empurra o pano: de um ponto a outro, com grossura.
#[derive(Clone, Copy)] pub struct Capsula { pub a: Vec3, pub b: Vec3, pub raio: f32 }
#[derive(Clone, Copy, Default)] pub struct Ponto { pub pos: Vec3, pub vel: Vec3, pub alvo: Vec3 }

struct Elo { osso: Entity, segue: Vec<(Entity, f32, Mat4)> }
struct Tecido { base: String, variante: String, ajuste: Ajuste, elos: Vec<Vec<Elo>>, pontos: Vec<Vec<Ponto>>, solto: bool }
struct Colisor { de: Entity, ate: Entity, escala: Entity, raio: f32 }
#[derive(Component)] pub struct Panos { tecidos: Vec<Tecido>, colisores: Vec<Colisor> }

impl Capsula {
    fn perto(&self, p: Vec3) -> Vec3 { let d = self.b - self.a; self.a + d * ((p - self.a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0) }
    /// Empurra para fora da coxa, mas nunca para mais longe do que o repouso ja fica.
    fn empurra(&self, p: Vec3, alvo: Vec3) -> Vec3 {
        let r = self.raio.min((alvo - self.perto(alvo)).length()); let c = self.perto(p); let d = p - c;
        if d.length() >= r { return p }
        let para = d.try_normalize().or((alvo - c).try_normalize()).unwrap_or(Vec3::Y);
        c + para * r
    }
}
/// Uma corrente, um quadro. O primeiro ponto fica preso; os outros balancam.
/// `forca`: 0 = duro, 1 = normal, 2 = balanca o dobro. Muda o tamanho do balanco, nao a rapidez.
pub fn anda(c: &mut [Ponto], alvos: &[Vec3], dt: f32, aj: Ajuste, cols: &[Capsula], forca: f32) {
    let n = (dt / PASSO).ceil().clamp(1.0, 12.0) as usize; let h = dt.min(n as f32 * PASSO) / n as f32;
    if h <= 0.0 { return }
    let antes: Vec<Vec3> = c.iter().map(|p| p.alvo).collect(); let w = std::f32::consts::TAU * aj.freq;
    let cone = if forca > 1.0 { (aj.cone * forca).min(80.0) } else { aj.cone };
    for k in 1..=n {
        let f = k as f32 / n as f32;
        // o quanto o ponto e levado junto com o corpo: tudo (forca 0), nada (1) ou para o lado contrario (2)
        for j in 0..c.len() { let novo = antes[j].lerp(alvos[j], f); let leva = (novo - c[j].alvo) * (1.0 - forca); c[j].pos += leva; c[j].alvo = novo }
        c[0].pos = c[0].alvo; c[0].vel = Vec3::ZERO;
        for j in 1..c.len() {
            let (pai, p) = (c[j - 1], c[j]);
            let mut v = p.vel + (p.alvo - p.pos) * (w * w * h); v /= 1.0 + 2.0 * aj.amortece * w * h;
            let mut q = p.pos + v * h;
            for x in cols { q = x.empurra(q, p.alvo) }
            // comprimento travado e cone em volta do repouso
            let repouso = p.alvo - pai.alvo; let l = repouso.length();
            let r = repouso.try_normalize().unwrap_or(Vec3::NEG_Y); let mut d = (q - pai.pos).try_normalize().unwrap_or(r);
            let ang = r.angle_between(d); let max = cone.to_radians();
            if ang > max { let eixo = r.cross(d).try_normalize().unwrap_or(r.any_orthonormal_vector()); d = Quat::from_axis_angle(eixo, max) * r }
            q = pai.pos + d * l;
            c[j].vel = (q - p.pos) / h; c[j].pos = q;
        }
    }
}

/// O arquivo carregou: liga os ossos de mola aos ossos do corpo. `txt` e o <corpo>.json.
pub fn liga(txt: &str, por_nome: &HashMap<String, Entity>, parado: impl Fn(Entity) -> Mat4) -> Panos {
    let j: serde_json::Value = serde_json::from_str(txt).expect("json do corpo");
    let acha = |v: &serde_json::Value| por_nome[v.as_str().unwrap()]; let num = |v: &serde_json::Value| v.as_f64().unwrap() as f32;
    let tecidos = j["molas"].as_object().unwrap().iter().map(|(nome, m)| {
        let (b, v) = nome.split('#').next().unwrap().split_once("__").unwrap();
        let elos: Vec<Vec<Elo>> = m["correntes"].as_array().unwrap().iter().map(|c| c.as_array().unwrap().iter().map(|e| {
            let osso = acha(&e["osso"]); let casa = parado(osso);
            let segue = e["segue"].as_object().unwrap().iter().filter(|x| num(x.1) > 0.0).map(|(n, w)| { let s = por_nome[n]; (s, num(w), parado(s).inverse() * casa) }).collect();
            Elo { osso, segue }
        }).collect()).collect();
        let pontos = elos.iter().map(|c| vec![Ponto::default(); c.len()]).collect();
        Tecido { base: b.into(), variante: v.into(), ajuste: Ajuste { freq: num(&m["freq"]), amortece: num(&m["amortece"]), cone: num(&m["cone"]) }, elos, pontos, solto: false }
    }).collect();
    let colisores = j["colisores"].as_array().unwrap().iter().map(|c| Colisor { de: acha(&c["de"]), ate: acha(&c["ate"]), escala: acha(&c["escala"]), raio: num(&c["raio"]) }).collect();
    Panos { tecidos, colisores }
}
/// Roda depois que o corpo ja esta na pose do quadro.
pub fn balanca(time: Res<Time>, est: Res<Estado>, med: Res<crate::Medidas>, mut q: Query<(&Boneco, &mut Panos)>, mut g: Query<&mut GlobalTransform>) {
    for (b, mut panos) in &mut q {
        let Panos { tecidos, colisores } = &mut *panos;
        let cols: Vec<Capsula> = colisores.iter().filter_map(|c| {
            let e = g.get(c.escala).ok()?.to_matrix().x_axis.truncate().length();
            Some(Capsula { a: g.get(c.de).ok()?.translation(), b: g.get(c.ate).ok()?.translation(), raio: c.raio * e })
        }).collect();
        for t in tecidos {
            if b.0 != est.corpo || est.roupa.get(&t.base).is_none_or(|x| x.0 != t.variante) { t.solto = false; continue }
            let forca = crate::propriedade::movimento(&med.props, &est.props, &t.base);
            // no teste de fotos o tempo e parado: sem balanco, a nao ser que a foto peca (passo)
            let dt = match (est.tempo_fixo, est.passo) { (_, Some(p)) => Some(p), (Some(_), None) => None, _ => Some(time.delta_secs()) };
            for (elos, pontos) in t.elos.iter().zip(&mut t.pontos) {
                let casas: Vec<Mat4> = elos.iter().map(|e| e.segue.iter().fold(Mat4::ZERO, |m, (s, w, rel)| m + g.get(*s).map(|x| x.to_matrix()).unwrap_or(Mat4::IDENTITY) * *rel * *w)).collect();
                let alvos: Vec<Vec3> = casas.iter().map(|m| m.w_axis.truncate()).collect();
                let pulou = (alvos[0] - pontos[0].alvo).length() > SUMIU;
                match dt.filter(|_| t.solto && est.mola && !pulou) {
                    Some(dt) => anda(pontos, &alvos, dt, t.ajuste, &cols, forca),
                    None => for (p, a) in pontos.iter_mut().zip(&alvos) { *p = Ponto { pos: *a, vel: Vec3::ZERO, alvo: *a } }
                }
                for (j, (e, casa)) in elos.iter().zip(&casas).enumerate() {
                    let (x, y) = if j + 1 < elos.len() { (j, j + 1) } else { (j - 1, j) };
                    let (r, d) = ((alvos[y] - alvos[x]).normalize_or_zero(), (pontos[y].pos - pontos[x].pos).normalize_or_zero());
                    let giro = if r == Vec3::ZERO || d == Vec3::ZERO { Quat::IDENTITY } else { Quat::from_rotation_arc(r, d) };
                    let mut a = bevy::math::Affine3A::from_mat4(Mat4::from_quat(giro) * *casa); a.translation = pontos[j].pos.into();
                    if let Ok(mut x) = g.get_mut(e.osso) { *x = GlobalTransform::from(a) }
                }
            }
            t.solto = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const AJ: Ajuste = Ajuste { freq: 1.7, amortece: 0.4, cone: 28.0 };
    fn corrente() -> (Vec<Ponto>, Vec<Vec3>) { let a: Vec<Vec3> = (0..3).map(|i| Vec3::new(0.0, -0.1 * i as f32, 0.0)).collect(); (a.iter().map(|x| Ponto { pos: *x, vel: Vec3::ZERO, alvo: *x }).collect(), a) }
    fn confere(c: &[Ponto]) {
        for j in 1..c.len() {
            assert!(c[j].pos.is_finite()); let d = c[j].pos - c[j - 1].pos; assert!((d.length() - (c[j].alvo - c[j - 1].alvo).length()).abs() < 1e-3);
            assert!((c[j].alvo - c[j - 1].alvo).angle_between(d) < 28.5f32.to_radians());
        }
    }
    #[test] fn parada_nao_mexe() { let (mut c, a) = corrente(); for _ in 0..300 { anda(&mut c, &a, 1.0 / 60.0, AJ, &[], 1.0) } for (p, x) in c.iter().zip(&a) { assert!((p.pos - x).length() < 1e-4) } }
    #[test] fn atrasa_e_volta() {
        let (mut c, a) = corrente(); let b: Vec<Vec3> = a.iter().map(|x| *x + Vec3::X * 0.05).collect();
        anda(&mut c, &b, 1.0 / 60.0, AJ, &[], 1.0); assert!(c[2].pos.x < 0.045, "nao atrasou: {}", c[2].pos.x); confere(&c);
        let (mut passou, mut viradas, mut lado) = (0.0f32, 0, -1.0f32);
        for _ in 0..240 { anda(&mut c, &b, 1.0 / 60.0, AJ, &[], 1.0); confere(&c); let d = c[2].pos.x - 0.05; passou = passou.max(d); if d * lado < -1e-5 { viradas += 1; lado = -lado } }
        assert!(passou > 0.0005 && viradas < 12, "passou {passou} viradas {viradas}"); assert!((c[2].pos - b[2]).length() < 1e-3);
    }
    #[test] fn solavancos_nao_explodem() {
        let (mut c, a) = corrente(); let mut s = 7u32; let mut rnd = || { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s >> 16) as f32 / 65535.0 - 0.5 };
        for _ in 0..2000 { let d = Vec3::new(rnd(), rnd(), rnd()) * 0.5; let b: Vec<Vec3> = a.iter().map(|x| *x + d).collect(); anda(&mut c, &b, (rnd() + 0.5) * 0.4, AJ, &[], 1.0); confere(&c) }
        let antes = c.clone(); let b: Vec<Vec3> = c.iter().map(|p| p.alvo).collect(); anda(&mut c, &b, 0.0, AJ, &[], 1.0); assert!(c[2].pos == antes[2].pos);
    }
    #[test] fn taxa_de_quadros_nao_muda() {
        let fim = |fps: usize| { let (mut c, a) = corrente(); for i in 1..=fps { let x = (i as f32 / fps as f32 * 6.0).sin() * 0.08; let b: Vec<Vec3> = a.iter().map(|y| *y + Vec3::X * x).collect(); anda(&mut c, &b, 1.0 / fps as f32, AJ, &[], 1.0) } c[2].pos };
        let (x, y) = (fim(30), fim(120)); assert!((x - y).length() < 0.012, "{x} {y}");
    }
    #[test] fn forca_muda_o_tamanho() {
        let maior = |forca: f32| { let (mut c, a) = corrente(); let mut m = 0.0f32; for i in 1..=240 { let x = (i as f32 / 60.0 * 5.0).sin() * 0.02; let b: Vec<Vec3> = a.iter().map(|y| *y + Vec3::X * x).collect(); anda(&mut c, &b, 1.0 / 60.0, AJ, &[], forca); m = m.max((c[2].pos - c[2].alvo).length()) } m };
        let (z, u, d) = (maior(0.0), maior(1.0), maior(2.0)); assert!(z < 1e-4 && u > 0.005 && (d / u - 2.0).abs() < 0.25, "{z} {u} {d}");
    }
    #[test] fn forca_maxima_nao_explode() {
        let (mut c, a) = corrente(); let mut s = 3u32; let mut rnd = || { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s >> 16) as f32 / 65535.0 - 0.5 };
        for _ in 0..2000 { let d = Vec3::new(rnd(), rnd(), rnd()) * 0.5; let b: Vec<Vec3> = a.iter().map(|x| *x + d).collect(); anda(&mut c, &b, (rnd() + 0.5) * 0.4, AJ, &[], 2.5); for j in 1..3 { let d = c[j].pos - c[j - 1].pos; assert!(c[j].pos.is_finite() && (d.length() - 0.1).abs() < 1e-3) } }
        let b: Vec<Vec3> = c.iter().map(|p| p.alvo).collect(); for _ in 0..600 { anda(&mut c, &b, 1.0 / 60.0, AJ, &[], 2.5) } assert!((c[2].pos - b[2]).length() < 1e-3);
    }
    #[test] fn coxa_empurra() { let k = Capsula { a: Vec3::ZERO, b: Vec3::NEG_Y, raio: 0.06 }; let p = k.empurra(Vec3::new(0.01, -0.5, 0.0), Vec3::new(0.1, -0.5, 0.0)); assert!((p.x - 0.06).abs() < 1e-5); assert_eq!(k.empurra(Vec3::new(0.2, -0.5, 0.0), Vec3::X), Vec3::new(0.2, -0.5, 0.0)); }
}
