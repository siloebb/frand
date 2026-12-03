//! Balanco das roupas soltas (spring bones). Os ossos e os ajustes vem de <corpo>.json, feito no Blender (ver blender/scripts/molas.py).
//! Cada junta tem um lugar de repouso, dado pelos ossos do corpo, e tenta voltar para la com atraso.
use bevy::{platform::collections::HashMap, prelude::*};
use crate::{Boneco, Estado};

const PASSO: f32 = 1.0 / 120.0; // a conta anda em passos pequenos: da igual em computador rapido ou lento
const TRANCO: f32 = 1.2; // o braco empurra no maximo a essa velocidade, para nao chicotear
const TRANCO_PERNA: f32 = 3.0; // a perna anda mais depressa que o braco
const SOBE: f32 = 0.55; // quanto do empurrao passa para a junta de cima, para a mecha fazer curva em vez de dobrar
const SUMIU: f32 = 0.4; // se o corpo pular mais que isso num quadro, a roupa vai junto, sem chicotear

#[derive(Clone, Copy)] pub struct Ajuste { pub freq: f32, pub amortece: f32, pub cone: f32 }
/// Parte do corpo que empurra o pano: de um ponto a outro, com grossura.
#[derive(Clone, Copy)] pub struct Capsula { pub a: Vec3, pub b: Vec3, pub raio: f32 }
#[derive(Clone, Copy, Default)] pub struct Ponto { pub pos: Vec3, pub vel: Vec3, pub alvo: Vec3, pub emp: Vec3 }

/// `lado`: de que lado de cada braco a mecha esta, enquanto encosta.
/// `longe`: distancia e direcao (vistas do primeiro osso de `segue`) desde cada braco, com o corpo parado, contadas desde a junta de cima. `raio`: grossura da mecha.
struct Elo { osso: Entity, segue: Vec<(Entity, f32, Mat4)>, raio: f32, longe: Vec<(f32, Vec3)>, lado: Vec<Vec3> }
struct Tecido { avulsa: Option<Entity>, base: String, variante: String, ajuste: Ajuste, elos: Vec<Vec<Elo>>, pontos: Vec<Vec<Ponto>>, solto: bool, pernas: bool, folha: Vec<Option<(usize, f32)>> }
struct Colisor { de: Entity, ate: Entity, escala: Entity, raio: f32, braco: bool, perna: bool }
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
/// Pontos mais proximos entre dois pedacos de reta: quanto andar em cada um (0 a 1).
fn perto2(p: Vec3, q: Vec3, a: Vec3, b: Vec3) -> (f32, f32) {
    let (d1, d2, r) = (q - p, b - a, p - a); let (l1, l2, f, c, k) = (d1.length_squared().max(1e-9), d2.length_squared().max(1e-9), d2.dot(r), d1.dot(r), d1.dot(d2));
    let den = l1 * l2 - k * k; let s = if den > 1e-9 { ((k * f - c * l2) / den).clamp(0.0, 1.0) } else { 0.0 };
    let t = ((k * s + f) / l2).clamp(0.0, 1.0); (((k * t - c) / l1).clamp(0.0, 1.0), t)
}
/// Braco em um quadro. `lado`: para onde ele empurra; zero = nao encosta. `vao`: pano que vai dali ate a corrente vizinha (zero = mecha solta). `fora`: so nas pernas, de que lado delas o pano fica com o corpo parado.
#[derive(Clone, Copy)] pub struct Braco { pub c: Capsula, pub lado: Vec3, pub vao: Vec3, pub fora: Option<Vec3> }
/// Tira de `d` o que esta ao longo do pano, ate o tamanho do vao: assim a perna empurra a folha para tras, e nao as correntes para os lados.
fn na_folha(d: Vec3, vao: Vec3) -> Vec3 { let l = vao.length(); if l < 1e-6 { return d } let u = vao / l; d - u * d.dot(u).clamp(-l, l) }
/// O braco empurra o pedaco de mecha que vai de `pai` ate `q`. Devolve o novo `q`.
/// O raio ja vem limitado: nunca empurra mais do que a distancia com o corpo parado, entao parado nada sai do lugar.
/// Enquanto encosta, a mecha fica do mesmo lado: se o braco passar do meio dela, ela nao pula para o outro.
fn braco(x: &mut Braco, pai: Vec3, q: Vec3, alvo: Vec3, max: f32) -> Vec3 {
    let c = &x.c; let (s, t) = perto2(pai, q, c.a, c.b); let (p, y) = (pai.lerp(q, s), c.a.lerp(c.b, t)); let d = na_folha(p - y, x.vao);
    if d.length() >= c.raio { x.lado = Vec3::ZERO; return q }
    if s < 0.15 { return q }
    let n = d.try_normalize().or(na_folha(alvo - y, x.vao).try_normalize()).unwrap_or(Vec3::Y);
    // o lado acompanha o braco girando, mas nao vira de uma vez
    let para = if let Some(f) = x.fora { if n.dot(f) < 0.0 { -n } else { n } } else if x.lado == Vec3::ZERO || n.dot(x.lado) > 0.0 { n } else { x.lado };
    x.lado = para; q + para * ((c.raio - d.dot(para)) / s.max(0.5)).clamp(0.0, max * ((s - 0.15) / 0.35).min(1.0)) // perto da raiz empurra pouco
}
/// Uma corrente, um quadro. O primeiro ponto fica preso; os outros balancam.
/// `forca`: 0 = duro, 1 = normal, 2 = balanca o dobro. Muda o tamanho do balanco, nao a rapidez.
pub fn anda(c: &mut [Ponto], alvos: &[Vec3], dt: f32, aj: Ajuste, cols: &[Capsula], bracos: &mut [Vec<Braco>], forca: f32) {
    let n = (dt / PASSO).ceil().clamp(1.0, 12.0) as usize; let h = dt.min(n as f32 * PASSO) / n as f32;
    if h <= 0.0 { return }
    let antes: Vec<Vec3> = c.iter().map(|p| p.alvo).collect(); let w = std::f32::consts::TAU * aj.freq;
    let cone = if forca > 1.0 { (aj.cone * forca).min(80.0) } else { aj.cone };
    for k in 1..=n {
        let f = k as f32 / n as f32;
        // o quanto o ponto e levado junto com o corpo: tudo (forca 0), nada (1) ou para o lado contrario (2)
        for j in 0..c.len() { let novo = antes[j].lerp(alvos[j], f); let leva = (novo - c[j].alvo) * (1.0 - forca); c[j].pos += leva; c[j].alvo = novo }
        c[0].pos = c[0].alvo; c[0].vel = Vec3::ZERO;
        let mut sobe = vec![Vec3::ZERO; c.len()];
        for j in (1..c.len().saturating_sub(1)).rev() { sobe[j] = (c[j + 1].emp + sobe[j + 1]) * SOBE }
        for j in 1..c.len() {
            let (pai, p) = (c[j - 1], c[j]);
            let mut v = p.vel + (p.alvo - p.pos) * (w * w * h); v /= 1.0 + 2.0 * aj.amortece * w * h;
            let mut q = p.pos + v * h + sobe[j]; let livre = q;
            if let Some(b) = bracos.get_mut(j) { for x in b { q = braco(x, pai.pos, q, p.alvo, if x.fora.is_some() { TRANCO_PERNA } else { TRANCO } * h) } }
            c[j].emp = q - livre;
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

/// O arquivo do corpo carregou: liga os ossos de mola aos ossos do corpo. `txt` e o <corpo>.json. `fora`: pecas que tem arquivo proprio.
pub fn liga(txt: &str, por_nome: &HashMap<String, Entity>, parado: impl Fn(Entity) -> Mat4, fora: impl Fn(&str, &str) -> bool) -> Panos {
    let j: serde_json::Value = serde_json::from_str(txt).expect("json do corpo");
    let acha = |v: &serde_json::Value| por_nome[v.as_str().unwrap()]; let num = |v: &serde_json::Value| v.as_f64().unwrap() as f32;
    let colisores: Vec<Colisor> = j["colisores"].as_array().unwrap().iter().map(|c| Colisor { de: acha(&c["de"]), ate: acha(&c["ate"]), escala: acha(&c["escala"]), raio: num(&c["raio"]), braco: c["braco"].as_bool().unwrap_or(false), perna: c["perna"].as_bool().unwrap_or(false) }).collect();
    let tecidos = j["molas"].as_object().unwrap().iter().filter_map(|(nome, m)| {
        let (b, v) = nome.split('#').next().unwrap().split_once("__").unwrap();
        (!fora(b, v)).then(|| tecido(m, b, v, None, por_nome, &parado, &colisores))
    }).collect();
    Panos { tecidos, colisores }
}
impl Panos {
    /// Uma peca em arquivo proprio chegou: `por_nome` tem os ossos do corpo e os de mola dela.
    pub fn poe(&mut self, peca: Entity, base: &str, variante: &str, molas: &[serde_json::Value], por_nome: &HashMap<String, Entity>, parado: impl Fn(Entity) -> Mat4) {
        for m in molas { let t = tecido(m, base, variante, Some(peca), por_nome, &parado, &self.colisores); self.tecidos.push(t) }
    }
    pub fn tira(&mut self, peca: Entity) { self.tecidos.retain(|t| t.avulsa != Some(peca)) }
}
fn tecido(m: &serde_json::Value, b: &str, v: &str, avulsa: Option<Entity>, por_nome: &HashMap<String, Entity>, parado: &impl Fn(Entity) -> Mat4, colisores: &[Colisor]) -> Tecido {
    let acha = |v: &serde_json::Value| por_nome[v.as_str().unwrap()]; let num = |v: &serde_json::Value| v.as_f64().unwrap() as f32; let onde = |e: Entity| parado(e).w_axis.truncate();
        let pernas = m["pernas"].as_bool().unwrap_or(false);
        let mut elos: Vec<Vec<Elo>> = m["correntes"].as_array().unwrap().iter().map(|c| c.as_array().unwrap().iter().map(|e| {
            let osso = acha(&e["osso"]); let casa = parado(osso);
            let segue = e["segue"].as_object().unwrap().iter().filter(|x| num(x.1) > 0.0).map(|(n, w)| { let s = por_nome[n]; (s, num(w), parado(s).inverse() * casa) }).collect();
            Elo { osso, segue, raio: num(&e["raio"]), longe: vec![], lado: vec![] }
        }).collect()).collect();
        let folha: Vec<Option<(usize, f32)>> = (0..elos.len()).map(|k| { let x = m["folha"].get(k)?.as_array()?; Some((x[0].as_u64()? as usize, num(&x[1]))) }).collect();
        let casa: Vec<Vec<Vec3>> = elos.iter().map(|c| c.iter().map(|e| onde(e.osso)).collect()).collect();
        for (k, c) in elos.iter_mut().enumerate() { for j in 1..c.len() {
            let vao = folha[k].map_or(Vec3::ZERO, |(v, m)| (casa[v][j] - casa[k][j]).normalize_or_zero() * m);
            let (p, q) = (casa[k][j - 1], casa[k][j]); let gira = c[j].segue.first().map_or(Quat::IDENTITY, |x| parado(x.0).to_scale_rotation_translation().1);
            c[j].longe = colisores.iter().filter(|x| x.braco && (pernas || !x.perna)).map(|x| { let (a, b) = (onde(x.de), onde(x.ate)); let (s, t) = perto2(p, q, a, b); let d = na_folha(p.lerp(q, s) - a.lerp(b, t), vao); (d.length(), gira.inverse() * d.normalize_or_zero()) }).collect();
        } }
        let pontos = elos.iter().map(|c| vec![Ponto::default(); c.len()]).collect();
        Tecido { avulsa, base: b.into(), variante: v.into(), ajuste: Ajuste { freq: num(&m["freq"]), amortece: num(&m["amortece"]), cone: num(&m["cone"]) }, elos, pontos, solto: false, pernas, folha }
}
/// Roda depois que o corpo ja esta na pose do quadro.
pub fn balanca(time: Res<Time>, est: Res<Estado>, med: Res<crate::Medidas>, mut q: Query<(&Boneco, &mut Panos)>, mut g: Query<&mut GlobalTransform>) {
    for (b, mut panos) in &mut q {
        let Panos { tecidos, colisores } = &mut *panos;
        let medidos = colisores.iter().map(|c| {
            let e = g.get(c.escala).map(|x| x.to_matrix().x_axis.truncate().length()).unwrap_or(1.0); let p = |x| g.get(x).map(|x| x.translation()).unwrap_or_default();
            (c.braco, c.perna, e, Capsula { a: p(c.de), b: p(c.ate), raio: c.raio })
        });
        let (bracos, corpo): (Vec<_>, Vec<_>) = medidos.partition(|x: &(bool, bool, f32, Capsula)| x.0);
        let cols: Vec<Capsula> = corpo.iter().map(|(_, _, e, c)| Capsula { raio: c.raio * e, ..*c }).collect();
        for t in tecidos {
            if b.0 != est.corpo || t.avulsa.is_none() && est.partes.get(&t.base).is_none_or(|x| x.peca != t.variante) { t.solto = false; continue }
            let forca = med.cat.movimento(&est.partes, &t.base);
            // no teste de fotos o tempo e parado: sem balanco, a nao ser que a foto peca (passo)
            let dt = match (est.tempo_fixo, est.passo) { (_, Some(p)) => Some(p), (Some(_), None) => None, _ => Some(time.delta_secs()) };
            // para que lado fica o pano de cada junta, como estava no quadro anterior
            let vaos: Vec<Vec<Vec3>> = t.pontos.iter().enumerate().map(|(k, c)| match t.folha[k] { Some((v, m)) => c.iter().zip(&t.pontos[v]).map(|(a, b)| (b.pos - a.pos).normalize_or_zero() * m).collect(), None => vec![Vec3::ZERO; c.len()] }).collect();
            for ((elos, pontos), vaos) in t.elos.iter_mut().zip(&mut t.pontos).zip(&vaos) {
                let casas: Vec<Mat4> = elos.iter().map(|e| e.segue.iter().fold(Mat4::ZERO, |m, (s, w, rel)| m + g.get(*s).map(|x| x.to_matrix()).unwrap_or(Mat4::IDENTITY) * *rel * *w)).collect();
                let alvos: Vec<Vec3> = casas.iter().map(|m| m.w_axis.truncate()).collect();
                let pulou = (alvos[0] - pontos[0].alvo).length() > SUMIU;
                match dt.filter(|_| t.solto && est.mola && !pulou) {
                    Some(dt) => {
                        let alt = med.valor.get("altura").copied().unwrap_or(1.0);
                        let giros: Vec<Quat> = elos.iter().map(|x| x.segue.first().and_then(|y| g.get(y.0).ok()).map_or(Quat::IDENTITY, |y| y.rotation())).collect();
                        let mut bs: Vec<Vec<Braco>> = elos.iter().zip(&casas).zip(vaos).zip(&giros).map(|(((x, casa), vao), gira)| {
                            let em = casa.x_axis.truncate().length();
                            bracos.iter().filter(|y| t.pernas || !y.1).zip(&x.longe).enumerate().map(|(k, ((_, perna, e, c), l))| Braco { fora: perna.then(|| *gira * l.1), vao: *vao, lado: x.lado.get(k).copied().unwrap_or_default(), c: Capsula { raio: (c.raio * e + x.raio * em).min(l.0 * alt) * forca.min(1.0), ..*c } }).collect()
                        }).collect();
                        anda(pontos, &alvos, dt, t.ajuste, &cols, &mut bs, forca);
                        for (x, b) in elos.iter_mut().zip(&bs) { x.lado = b.iter().map(|y| y.lado).collect() }
                    }
                    None => { elos.iter_mut().for_each(|x| x.lado.clear()); for (p, a) in pontos.iter_mut().zip(&alvos) { *p = Ponto { pos: *a, vel: Vec3::ZERO, alvo: *a, emp: Vec3::ZERO } } }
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
    fn corrente() -> (Vec<Ponto>, Vec<Vec3>) { let a: Vec<Vec3> = (0..3).map(|i| Vec3::new(0.0, -0.1 * i as f32, 0.0)).collect(); (a.iter().map(|x| Ponto { pos: *x, vel: Vec3::ZERO, alvo: *x, emp: Vec3::ZERO }).collect(), a) }
    fn confere(c: &[Ponto]) {
        for j in 1..c.len() {
            assert!(c[j].pos.is_finite()); let d = c[j].pos - c[j - 1].pos; assert!((d.length() - (c[j].alvo - c[j - 1].alvo).length()).abs() < 1e-3);
            assert!((c[j].alvo - c[j - 1].alvo).angle_between(d) < 28.5f32.to_radians());
        }
    }
    #[test] fn parada_nao_mexe() { let (mut c, a) = corrente(); for _ in 0..300 { anda(&mut c, &a, 1.0 / 60.0, AJ, &[], &mut [], 1.0) } for (p, x) in c.iter().zip(&a) { assert!((p.pos - x).length() < 1e-4) } }
    #[test] fn atrasa_e_volta() {
        let (mut c, a) = corrente(); let b: Vec<Vec3> = a.iter().map(|x| *x + Vec3::X * 0.05).collect();
        anda(&mut c, &b, 1.0 / 60.0, AJ, &[], &mut [], 1.0); assert!(c[2].pos.x < 0.045, "nao atrasou: {}", c[2].pos.x); confere(&c);
        let (mut passou, mut viradas, mut lado) = (0.0f32, 0, -1.0f32);
        for _ in 0..240 { anda(&mut c, &b, 1.0 / 60.0, AJ, &[], &mut [], 1.0); confere(&c); let d = c[2].pos.x - 0.05; passou = passou.max(d); if d * lado < -1e-5 { viradas += 1; lado = -lado } }
        assert!(passou > 0.0005 && viradas < 12, "passou {passou} viradas {viradas}"); assert!((c[2].pos - b[2]).length() < 1e-3);
    }
    #[test] fn solavancos_nao_explodem() {
        let (mut c, a) = corrente(); let mut s = 7u32; let mut rnd = || { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s >> 16) as f32 / 65535.0 - 0.5 };
        for _ in 0..2000 { let d = Vec3::new(rnd(), rnd(), rnd()) * 0.5; let b: Vec<Vec3> = a.iter().map(|x| *x + d).collect(); anda(&mut c, &b, (rnd() + 0.5) * 0.4, AJ, &[], &mut [], 1.0); confere(&c) }
        let antes = c.clone(); let b: Vec<Vec3> = c.iter().map(|p| p.alvo).collect(); anda(&mut c, &b, 0.0, AJ, &[], &mut [], 1.0); assert!(c[2].pos == antes[2].pos);
    }
    #[test] fn taxa_de_quadros_nao_muda() {
        let fim = |fps: usize| { let (mut c, a) = corrente(); for i in 1..=fps { let x = (i as f32 / fps as f32 * 6.0).sin() * 0.08; let b: Vec<Vec3> = a.iter().map(|y| *y + Vec3::X * x).collect(); anda(&mut c, &b, 1.0 / fps as f32, AJ, &[], &mut [], 1.0) } c[2].pos };
        let (x, y) = (fim(30), fim(120)); assert!((x - y).length() < 0.012, "{x} {y}");
    }
    #[test] fn forca_muda_o_tamanho() {
        let maior = |forca: f32| { let (mut c, a) = corrente(); let mut m = 0.0f32; for i in 1..=240 { let x = (i as f32 / 60.0 * 5.0).sin() * 0.02; let b: Vec<Vec3> = a.iter().map(|y| *y + Vec3::X * x).collect(); anda(&mut c, &b, 1.0 / 60.0, AJ, &[], &mut [], forca); m = m.max((c[2].pos - c[2].alvo).length()) } m };
        let (z, u, d) = (maior(0.0), maior(1.0), maior(2.0)); assert!(z < 1e-4 && u > 0.005 && (d / u - 2.0).abs() < 0.25, "{z} {u} {d}");
    }
    #[test] fn forca_maxima_nao_explode() {
        let (mut c, a) = corrente(); let mut s = 3u32; let mut rnd = || { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s >> 16) as f32 / 65535.0 - 0.5 };
        for _ in 0..2000 { let d = Vec3::new(rnd(), rnd(), rnd()) * 0.5; let b: Vec<Vec3> = a.iter().map(|x| *x + d).collect(); anda(&mut c, &b, (rnd() + 0.5) * 0.4, AJ, &[], &mut [], 2.5); for j in 1..3 { let d = c[j].pos - c[j - 1].pos; assert!(c[j].pos.is_finite() && (d.length() - 0.1).abs() < 1e-3) } }
        let b: Vec<Vec3> = c.iter().map(|p| p.alvo).collect(); for _ in 0..600 { anda(&mut c, &b, 1.0 / 60.0, AJ, &[], &mut [], 2.5) } assert!((c[2].pos - b[2]).length() < 1e-3);
    }
    #[test] fn coxa_empurra() { let k = Capsula { a: Vec3::ZERO, b: Vec3::NEG_Y, raio: 0.06 }; let p = k.empurra(Vec3::new(0.01, -0.5, 0.0), Vec3::new(0.1, -0.5, 0.0)); assert!((p.x - 0.06).abs() < 1e-5); assert_eq!(k.empurra(Vec3::new(0.2, -0.5, 0.0), Vec3::X), Vec3::new(0.2, -0.5, 0.0)); }
    #[test] fn braco_empurra_e_solta() {
        let (mut c, a) = corrente(); let k = Capsula { a: Vec3::new(-0.3, -0.15, -0.01), b: Vec3::new(0.3, -0.15, -0.01), raio: 0.03 }; let b = Braco { c: k, lado: Vec3::ZERO, vao: Vec3::ZERO, fora: None }; let mut bs = vec![vec![], vec![b], vec![b]];
        for _ in 0..120 { anda(&mut c, &a, 1.0 / 60.0, AJ, &[], &mut bs, 1.0); confere(&c) }
        let (s, t) = perto2(c[1].pos, c[2].pos, k.a, k.b); let d = (c[1].pos.lerp(c[2].pos, s) - k.a.lerp(k.b, t)).length(); assert!(d > 0.027, "entrou {d}");
        let antes = c[2].pos; for _ in 0..60 { anda(&mut c, &a, 1.0 / 60.0, AJ, &[], &mut bs, 1.0) } assert!((c[2].pos - antes).length() < 2e-3, "treme {}", (c[2].pos - antes).length());
        for _ in 0..240 { anda(&mut c, &a, 1.0 / 60.0, AJ, &[], &mut [], 1.0) } assert!((c[2].pos - a[2]).length() < 1e-3);
    }
    #[test] fn perna_nao_passa_entre_duas_correntes() {
        // pano de duas correntes, 7 cm uma da outra; a perna vem bem no meio, por tras
        let mut cs: Vec<(Vec<Ponto>, Vec<Vec3>)> = [-0.035f32, 0.035].iter().map(|x| { let (mut c, a) = corrente(); for p in &mut c { p.pos.x = *x; p.alvo.x = *x } (c, a.iter().map(|y| *y + Vec3::X * *x).collect()) }).collect();
        for i in 0..120 { let z = -0.06 + 0.06 * (i as f32 / 60.0).min(1.0); let k = Capsula { a: Vec3::new(0.0, -0.05, z), b: Vec3::new(0.0, -0.4, z), raio: 0.03 };
            for (n, (c, a)) in cs.iter_mut().enumerate() { let b = Braco { c: k, lado: Vec3::ZERO, vao: Vec3::X * if n == 0 { 0.035 } else { -0.035 }, fora: Some(Vec3::Z) }; anda(c, a, 1.0 / 60.0, AJ, &[], &mut [vec![], vec![b], vec![b]], 1.0); confere(c) } }
        for (c, _) in &cs { assert!(c[2].pos.z > 0.02, "passou {}", c[2].pos); assert!((c[2].pos.x.abs() - 0.035).abs() < 0.01, "abriu {}", c[2].pos) }
    }
    #[test] fn braco_passando_nao_explode() {
        let (mut c, a) = corrente(); let b = Braco { c: Capsula { a: Vec3::ZERO, b: Vec3::ZERO, raio: 0.0 }, lado: Vec3::ZERO, vao: Vec3::ZERO, fora: None }; let mut bs = vec![vec![], vec![b], vec![b]];
        for i in 0..1200 { let z = (i as f32 / 60.0 * 7.0).sin() * 0.2; let k = Capsula { a: Vec3::new(-0.3, -0.12, z), b: Vec3::new(0.3, -0.18, z), raio: 0.05 }; for b in bs.iter_mut().flatten() { b.c = k } let antes = c[2].pos; anda(&mut c, &a, 1.0 / 60.0, AJ, &[], &mut bs, 1.0); confere(&c); assert!((c[2].pos - antes).length() < 0.06) }
    }
}
