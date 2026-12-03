//! Aba Peça: mostra uma peca sozinha, com as informacoes dela e os pontos de encaixe pintados.
//!   cargo run --offline -- --peca mao/padrao     ja abre nela (ou --peca corpo)
//! Nada do boneco muda: ao sair da aba ele volta como estava.
use crate::{avulsas::{Avulsa, Avulsas}, camera::{Olhar, Vista}, medidas::Medidas, painel::{self, Tela, CINZA}, partes::{self, Campo, Catalogo, Parte, Usos, Valor}, recorte, Boneco, Estado, Linha, Peca, CORPOS};
use bevy::{camera::visibility::RenderLayers, gltf::GltfMaterialName, mesh::{skinning::{SkinnedMesh, SkinnedMeshInverseBindposes}, VertexAttributeValues}, prelude::*};
use bevy_egui::egui::{self, RichText};
use std::{collections::{BTreeMap, BTreeSet, HashMap}, fs};

pub const ABA: &str = "Peça";
pub const CORPO: &str = "corpo";
const ENTRA: [u8; 3] = [60, 230, 90]; const SAI: [u8; 3] = [255, 150, 30]; const SOLTO: [u8; 3] = [70, 170, 255]; const ABERTA: [u8; 3] = [255, 235, 60]; const MALHA: [u8; 3] = [40, 40, 48];
fn cor(c: [u8; 3]) -> Color { Color::srgb_u8(c[0], c[1], c[2]) }
fn tinta(c: [u8; 3]) -> egui::Color32 { egui::Color32::from_rgb(c[0], c[1], c[2]) }
/// Uma cor para cada osso.
fn cor_do_osso(i: usize) -> Color { Color::hsl((i as f32 * 137.5) % 360.0, 0.85, 0.55) }
/// As linhas da malha: somem atras da peca. As marcas aparecem sempre.
#[derive(Default, Reflect, GizmoConfigGroup)] pub struct Fios;
#[derive(Default, Reflect, GizmoConfigGroup)] pub struct Marcas;
pub fn prepara(mut g: ResMut<GizmoConfigStore>) {
    let (f, _) = g.config_mut::<Fios>(); f.line.width = 1.2; f.depth_bias = -0.0008;
    let (m, _) = g.config_mut::<Marcas>(); m.line.width = 3.0; m.depth_bias = -1.0;
}
/// Como o boneco estava antes de abrir a aba.
struct Guardado { partes: Usos, vista: Vista, rosto: crate::expressao::Cara, piscar: bool, falar: bool, gira: bool }
#[derive(Resource)]
pub struct Ver { pub parte: String, pub peca: String, lado: usize, malha: bool, encaixe: bool, ossos: bool, junto: bool, guardado: Option<Guardado>, mostra: Option<(String, String, usize)>, enquadra: bool, dados: Option<Dados>, rotulos: Vec<(Vec2, String, [u8; 3])>, cor: Option<[f32; 3]>, encaixes: BTreeMap<String, BTreeMap<String, Vec<Vec3>>> }
impl Default for Ver {
    fn default() -> Self {
        let encaixes = CORPOS.iter().map(|(c, _)| (c.to_string(), le_encaixes(c))).collect();
        Self { parte: String::new(), peca: String::new(), lado: 0, malha: true, encaixe: true, ossos: false, junto: false, guardado: None, mostra: None, enquadra: false, dados: None, rotulos: vec![], cor: None, encaixes }
    }
}
fn le_encaixes(corpo: &str) -> BTreeMap<String, Vec<Vec3>> {
    let Some(j) = fs::read_to_string(crate::avulsas::assets().join(format!("encaixes/{corpo}.json"))).ok().and_then(|t| serde_json::from_str::<BTreeMap<String, Vec<[f32; 3]>>>(&t).map_err(|e| eprintln!("ENCAIXES {corpo}: {e}")).ok()) else { return default() };
    j.into_iter().map(|(k, v)| (k, v.into_iter().map(Vec3::from).collect())).collect()
}

/// A malha da peca, com os pontos repetidos do arquivo juntados.
#[derive(Default)]
struct Dados { chave: Vec<(Entity, AssetId<Mesh>)>, pontos: Vec<Ponto>, fios: Vec<[u32; 2]>, abertas: Vec<[u32; 2]>, triangulos: usize, no_arquivo: usize, materiais: BTreeSet<String>, formas: BTreeSet<String>, ossos: Vec<(String, Entity, f32)>, juntas: Vec<(Entity, Mat4)>, aneis: Vec<Anel> }
#[derive(Clone, Default)] struct Ponto { lugar: Vec3, pesos: Vec<(usize, f32)>, osso: usize, solto: bool } // pesos: numero em `juntas`
/// Um encaixe: os pontos da peca que batem com os do corpo, e quantos deviam bater.
struct Anel { nome: String, pontos: Vec<u32>, fios: Vec<[u32; 2]>, quer: usize }
/// Pontos no mesmo lugar viram um so.
fn junta(p: Vec3) -> [i32; 3] { (p * 100_000.0).round().as_ivec3().to_array() }
/// Arestas da malha; as abertas so tem um triangulo.
fn arestas(tri: &[[u32; 3]]) -> (Vec<[u32; 2]>, Vec<[u32; 2]>) {
    let mut n: BTreeMap<[u32; 2], u32> = default();
    for t in tri { if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] { continue } for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] { *n.entry([a.min(b), a.max(b)]).or_default() += 1 } }
    (n.keys().copied().collect(), n.iter().filter(|x| *x.1 == 1).map(|x| *x.0).collect())
}
fn anel(nome: &str, quer: &[Vec3], pontos: &[Ponto], abertas: &[[u32; 2]]) -> Anel {
    let ids: BTreeSet<u32> = quer.iter().filter_map(|q| pontos.iter().enumerate().map(|(i, p)| (p.lugar.distance_squared(*q), i as u32)).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| x.0 < 2e-5f32.powi(2)).map(|x| x.1)).collect();
    Anel { nome: nome.into(), fios: abertas.iter().filter(|a| a.iter().all(|x| ids.contains(x))).copied().collect(), pontos: ids.into_iter().collect(), quer: quer.len() }
}
/// mixamorig:LeftArm_forma -> LeftArm
fn osso(n: &str) -> String { n.rsplit(':').next().unwrap().trim_end_matches("_forma").to_string() }
fn da_parte<'a>(cat: &'a Catalogo, v: &Ver) -> Option<&'a Parte> { cat.parte(&v.parte) }
/// Os slots que aparecem: de uma mao, mao_E, mao_D ou os dois.
fn slots(cat: &Catalogo, v: &Ver) -> Vec<String> { let mut s = da_parte(cat, v).map(Parte::slots).unwrap_or_default(); if s.len() > 1 && v.lado < 2 { s = vec![s.swap_remove(v.lado)] } s }
/// Veste so a peca, com as cores que ela tem no boneco.
fn so_ela(cat: &Catalogo, v: &Ver, antes: &Usos) -> Usos {
    let mut u = antes.clone();
    for p in &cat.partes { if p.roupa { cat.veste(&mut u, &p.base, "nenhuma") } }
    cat.veste(&mut u, &v.parte, &v.peca); u
}
impl Ver {
    pub fn abre(&mut self, cat: &Catalogo, quem: &str) -> Result<(), String> {
        if quem == CORPO { self.parte = CORPO.into(); self.peca.clear(); return Ok(()) }
        let (b, v) = quem.split_once('/').ok_or("use parte/peça, como mao/padrao, ou corpo")?; let p = cat.parte(b).ok_or(format!("não existe a parte '{b}'. As que existem: corpo, {}", cat.partes.iter().map(|p| p.base.as_str()).collect::<Vec<_>>().join(", ")))?;
        if v == "nenhuma" || !p.tem(v) { return Err(format!("'{b}' não tem a peça '{v}'. As que tem: {}", p.variantes.iter().map(|v| v.id.as_str()).collect::<Vec<_>>().join(", "))) }
        self.parte = b.into(); self.peca = v.into(); Ok(())
    }
}
/// Entra e sai do modo de ver uma peca so.
pub fn modo(mut v: ResMut<Ver>, tela: Res<Tela>, mut est: ResMut<Estado>, med: Res<Medidas>) {
    let v = &mut *v;
    if tela.aba != ABA {
        if let Some(g) = v.guardado.take() { (est.partes, est.vista, est.rosto, est.piscar, est.falar, est.gira) = (g.partes, g.vista, g.rosto, g.piscar, g.falar, g.gira); v.mostra = None; v.dados = None; v.rotulos.clear() }
        return
    }
    if v.parte.is_empty() && let Some(p) = med.cat.partes.iter().find(|p| !p.roupa) { (v.parte, v.peca) = (p.base.clone(), p.padrao.clone()) }
    if v.guardado.is_none() { v.guardado = Some(Guardado { partes: est.partes.clone(), vista: est.vista, rosto: std::mem::take(&mut est.rosto), piscar: est.piscar, falar: est.falar, gira: est.gira }); (est.piscar, est.falar, est.gira) = (false, false, false) }
    let quer = (v.parte.clone(), v.peca.clone(), v.lado);
    if v.mostra.as_ref().is_some_and(|m| (&m.0, &m.1) == (&quer.0, &quer.1) && m.2 != quer.2) { v.mostra = Some(quer); v.enquadra = true; v.dados = None } // so trocou o lado: as cores ficam
    else if v.mostra.as_ref() != Some(&quer) { est.partes = so_ela(&med.cat, v, &v.guardado.as_ref().unwrap().partes); v.mostra = Some(quer); v.enquadra = true; v.dados = None }
}
type Malhas<'w, 's> = Query<'w, 's, (Entity, &'static Mesh3d, Option<&'static SkinnedMesh>, Has<recorte::Parte>, Has<Linha>, Option<&'static GltfMaterialName>, Option<&'static RenderLayers>, Option<&'static Visibility>)>;
/// Acha as malhas da peca, esconde o resto e guarda a malha para desenhar.
pub fn separa(mut c: Commands, mut v: ResMut<Ver>, est: Res<Estado>, med: Res<Medidas>, av: Res<Avulsas>, q: Malhas, pais: Query<&ChildOf>, (bonecos, pecas, soltas, nomes): (Query<&Boneco>, Query<&Peca>, Query<&Avulsa>, Query<&Name>), malhas: Res<Assets<Mesh>>, poses: Res<Assets<SkinnedMeshInverseBindposes>>) {
    let ligado = v.guardado.is_some(); let ss = slots(&med.cat, &v); let mut minhas = vec![];
    for (e, m, pele, do_corpo, linha, mat, camada, vis) in &q {
        let cima: Vec<Entity> = std::iter::once(e).chain(pais.iter_ancestors(e)).collect();
        let Some(b) = cima.iter().find_map(|x| bonecos.get(*x).ok()) else { continue };
        let dela = if v.parte == CORPO { do_corpo } else if let Some(a) = cima.iter().find_map(|x| soltas.get(*x).ok()) { ss.contains(&a.slot) && a.peca == v.peca && a.passo >= 3 } else { cima.iter().find_map(|x| pecas.get(*x).ok()).is_some_and(|p| ss.contains(&p.slot) && p.variante == v.peca) };
        let mostra = !ligado || v.junto || dela;
        if mostra && camada.is_some() { c.entity(e).remove::<RenderLayers>(); }
        if !mostra && camada.is_none() { c.entity(e).insert(RenderLayers::none()); }
        let desligada = v.parte != CORPO && vis == Some(&Visibility::Hidden); // unha sem cor, por exemplo
        if ligado && dela && !linha && !desligada && b.0 == est.corpo { minhas.push((e, m, pele, mat)) }
    }
    if !ligado || av.espera { return }
    minhas.sort_by_key(|x| x.0); let chave: Vec<_> = minhas.iter().map(|x| (x.0, x.1.0.id())).collect();
    if chave.is_empty() { v.dados = None; return }
    if v.dados.as_ref().is_some_and(|d| d.chave == chave) { return }
    let mut d = Dados { chave, ..default() }; let mut de: HashMap<[i32; 3], u32> = default(); let mut tri = vec![]; let mut por_nome: BTreeMap<String, usize> = default();
    for (_, m, pele, mat) in minhas {
        let Some(m) = malhas.get(&m.0) else { v.dados = None; return }; let Some(VertexAttributeValues::Float32x3(ps)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { continue };
        if let Some(n) = mat { d.materiais.insert(n.0.clone()); }
        if let Some(n) = m.morph_target_names() { d.formas.extend(n.iter().cloned()) }
        let base = d.juntas.len(); let mut nome_de = vec![];
        if let Some(s) = pele { let Some(ib) = poses.get(&s.inverse_bindposes) else { v.dados = None; return };
            for (j, b) in s.joints.iter().zip(ib.iter()) { d.juntas.push((*j, *b)); let n = nomes.get(*j).map(|n| n.as_str()).unwrap_or("?"); let n = if n.starts_with("mola_") { n.to_string() } else { osso(n) }; let k = *por_nome.entry(n.clone()).or_insert_with(|| { d.ossos.push((n, *j, 0.0)); d.ossos.len() - 1 }); nome_de.push(k); } }
        let (js, ws) = (m.attribute(Mesh::ATTRIBUTE_JOINT_INDEX), m.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)); let mut novo = vec![];
        for (i, p) in ps.iter().enumerate() {
            let p = Vec3::from(*p); d.no_arquivo += 1;
            novo.push(*de.entry(junta(p)).or_insert_with(|| {
                let mut x = Ponto { lugar: p, ..default() };
                if let (Some(VertexAttributeValues::Uint16x4(j)), Some(VertexAttributeValues::Float32x4(w))) = (js, ws) {
                    let mut soltura = 0.0; let mut maior = 0.0;
                    for k in 0..4 { let (o, w) = (j[i][k] as usize, w[i][k]); if w <= 0.0 || o >= nome_de.len() { continue } x.pesos.push((base + o, w)); let y = &mut d.ossos[nome_de[o]]; y.2 += w; if y.0.starts_with("mola_") { soltura += w } if w > maior { maior = w; x.osso = nome_de[o] } }
                    x.solto = soltura > 0.5;
                }
                d.pontos.push(x); d.pontos.len() as u32 - 1
            }));
        }
        let ix: Vec<u32> = m.indices().map(|x| x.iter().map(|i| novo[i]).collect()).unwrap_or_else(|| novo.clone());
        tri.extend(ix.as_chunks::<3>().0);
    }
    d.triangulos = tri.len(); (d.fios, d.abertas) = arestas(&tri);
    for (n, quer) in v.encaixes.get(&est.corpo).into_iter().flatten() { if v.parte == CORPO || ss.contains(n) { d.aneis.push(anel(n, quer, &d.pontos, &d.abertas)) } }
    v.dados = Some(d);
}
/// Desenha as linhas e as marcas por cima da peca, no lugar em que ela esta agora.
pub fn desenha(mut v: ResMut<Ver>, mut est: ResMut<Estado>, lugar: Query<&GlobalTransform>, cams: Query<(&Camera, &GlobalTransform), With<Olhar>>, mut fios: Gizmos<Fios>, mut marcas: Gizmos<Marcas>) {
    let v = &mut *v; v.rotulos.clear();
    let Some(d) = v.dados.as_ref().filter(|_| v.guardado.is_some()) else { return };
    let js: Vec<Mat4> = d.juntas.iter().map(|(e, b)| lugar.get(*e).map(|g| g.to_matrix() * *b).unwrap_or(Mat4::IDENTITY)).collect();
    let ps: Vec<Vec3> = d.pontos.iter().map(|p| { if p.pesos.is_empty() { return p.lugar } let t: f32 = p.pesos.iter().map(|x| x.1).sum(); p.pesos.iter().map(|(j, w)| js[*j].transform_point3(p.lugar) * *w).sum::<Vec3>() / t }).collect();
    let (a, z) = ps.iter().fold((Vec3::MAX, Vec3::MIN), |(a, z), p| (a.min(*p), z.max(*p))); let raio = ((z - a).length() / 2.0).max(0.01);
    if v.enquadra { v.enquadra = false; est.vista.alvo = (a + z) / 2.0; est.vista.zoom = (raio * 3.0).clamp(0.12, 6.0); }
    // peca escura: linhas claras
    let escura = v.cor.is_some_and(|c| c.iter().sum::<f32>() < 0.25); let risco = if escura { [150, 150, 165] } else { MALHA };
    if v.malha || v.ossos { for [i, j] in &d.fios { let (i, j) = (*i as usize, *j as usize); let f = |k: usize| if v.ossos { cor_do_osso(d.pontos[k].osso) } else { cor(risco) }; fios.linestrip_gradient([(ps[i], f(i)), (ps[j], f(j))]); } }
    if !v.encaixe { return }
    let eh_corpo = v.parte == CORPO; let bola = (est.vista.zoom * 0.0026).max(0.0003); let mut ditos: Vec<(Vec3, String, [u8; 3])> = vec![];
    let dos_aneis: BTreeSet<[u32; 2]> = d.aneis.iter().flat_map(|a| a.fios.iter().copied()).collect();
    for [i, j] in d.abertas.iter().filter(|x| !dos_aneis.contains(*x)) { marcas.line(ps[*i as usize], ps[*j as usize], cor(ABERTA)) }
    if !v.ossos { for [i, j] in &d.fios { if d.pontos[*i as usize].solto && d.pontos[*j as usize].solto { fios.line(ps[*i as usize], ps[*j as usize], cor(SOLTO)) } } }
    for x in &d.aneis {
        let c = if eh_corpo { SAI } else { ENTRA };
        for [i, j] in &x.fios { marcas.line(ps[*i as usize], ps[*j as usize], cor(c)) }
        for i in &x.pontos { marcas.sphere(Isometry3d::from_translation(ps[*i as usize]), bola, cor(c)).resolution(8); }
        if !x.pontos.is_empty() { ditos.push((x.pontos.iter().map(|i| ps[*i as usize]).sum::<Vec3>() / x.pontos.len() as f32, if eh_corpo { x.nome.clone() } else { format!("encaixa em {}", x.nome) }, c)) }
    }
    // peca que nao e costurada entra pelos ossos: mostra os que mais puxam
    if d.aneis.is_empty() { for (n, e, w) in mais_puxam(d).into_iter().take(6) { if let Ok(g) = lugar.get(e) {
        let p = g.translation(); marcas.sphere(Isometry3d::from_translation(p), bola * 4.0, cor(ENTRA)).resolution(12); ditos.push((p, format!("osso {n} ({:.0}%)", w * 100.0), ENTRA));
    } } }
    if let Ok((cam, g)) = cams.single() { for (p, t, c) in ditos { if let Ok(x) = cam.world_to_viewport(g, p) { v.rotulos.push((x, t, c)) } } }
}
/// Ossos do corpo que seguram a peca, do que mais puxa para o que menos puxa (0 a 1).
fn mais_puxam(d: &Dados) -> Vec<(String, Entity, f32)> {
    let mut l: Vec<_> = d.ossos.iter().filter(|x| x.2 > 0.0 && !x.0.starts_with("mola_")).cloned().collect(); let t: f32 = l.iter().map(|x| x.2).sum::<f32>().max(1e-6);
    for x in &mut l { x.2 /= t } l.sort_by(|a, b| b.2.total_cmp(&a.2)); l
}
/// Nomes dos encaixes em cima do desenho.
pub fn escreve(ctx: &egui::Context, palco: egui::Rect, v: &Ver) {
    let p = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(palco); let mut usados: Vec<egui::Rect> = vec![];
    let mut l: Vec<_> = v.rotulos.iter().collect(); l.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
    let zoom = ctx.zoom_factor();
    for (x, t, c) in l {
        let x = *x / zoom;
        let fora = !palco.contains(egui::pos2(x.x, x.y)); let de = palco.shrink2(egui::vec2(8.0, 14.0)).clamp(egui::pos2(x.x, x.y)); let t = &if fora { format!("{t}, fora da tela") } else { t.clone() }; let g = p.layout_no_wrap(t.clone(), egui::FontId::proportional(13.0), tinta(*c)); let mut r = egui::Rect::from_min_size(de + egui::vec2(14.0, -9.0), g.size()).expand2(egui::vec2(5.0, 2.0));
        r = r.translate(egui::vec2((palco.max.x - 4.0 - r.max.x).min(0.0), (palco.max.y - 4.0 - r.max.y).min(0.0)));
        while let Some(u) = usados.iter().find(|u| u.intersects(r)) { r = r.translate(egui::vec2(0.0, u.max.y - r.min.y + 2.0)) }
        p.line_segment([de, r.left_center()], egui::Stroke::new(1.0, tinta(*c))); p.rect_filled(r, 4.0, egui::Color32::from_black_alpha(235)); p.galley(r.min + egui::vec2(5.0, 2.0), g, tinta(*c)); usados.push(r);
    }
}
fn tamanho(n: u64) -> String { if n < 1024 { format!("{n} bytes") } else if n < 1 << 20 { format!("{:.0} KB", n as f64 / 1024.0) } else { format!("{:.1} MB", n as f64 / (1 << 20) as f64) } }
fn texto(v: Valor, d: &Campo) -> String { match v { Valor::Cor(c) => partes::hexa(c), Valor::Numero(n) => format!("{n:.2}"), Valor::Nada => "desligado".into(), Valor::Opcao(i) => d.opcoes.get(i).cloned().unwrap_or_default() } }
/// De onde a peca vem: (origem, arquivos e tamanhos).
fn origem(av: &Avulsas, parte: &str, peca: &str, corpo: &str) -> (&'static str, Vec<(String, u64)>) {
    let feita = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../blender/pecas")).join(parte).join(format!("{peca}.json")).exists(); let j = av.ficha(parte, peca);
    let o = if j.is_some_and(|j| j["origem"] == "frand") { "arquivo .frand" } else if feita { "modelo importado" } else { "feita no projeto" };
    let pasta = crate::avulsas::assets().join("pecas").join(parte).join(peca);
    let mut l: Vec<(String, u64)> = if j.is_some() { fs::read_dir(&pasta).into_iter().flatten().flatten().filter_map(|f| Some((f.file_name().to_string_lossy().to_string(), f.metadata().ok()?.len()))).filter(|x| !x.0.starts_with('.')).collect() } else { vec![(format!("dentro de {corpo}.glb"), 0)] };
    l.sort(); (o, l)
}
fn linha(ui: &mut egui::Ui, a: &str, b: impl Into<String>) { ui.horizontal_top(|ui| { ui.spacing_mut().interact_size.y = 18.0; let (r, _) = ui.allocate_exact_size(egui::vec2(96.0, 18.0), egui::Sense::hover()); ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, a, egui::FontId::proportional(13.0), CINZA); ui.vertical(|ui| ui.label(b.into())); }); }
pub fn aba(ui: &mut egui::Ui, v: &mut Ver, est: &mut Estado, med: &Medidas, av: &Avulsas, vai: &mut Option<String>) {
    let cat = &med.cat; let nome_da = |b: &str| if b == CORPO { "Corpo".to_string() } else { cat.parte(b).map(|p| if p.aba == "Cabelo" { format!("Cabelo: {}", p.nome.to_lowercase()) } else { p.nome.clone() }).unwrap_or_default() };
    painel::titulo(ui, "Qual peça"); let antes = v.parte.clone();
    egui::ComboBox::from_id_salt("ver_parte").width(ui.available_width()).height(420.0).selected_text(nome_da(&v.parte)).show_ui(ui, |ui| { ui.selectable_value(&mut v.parte, CORPO.into(), "Corpo"); for p in &cat.partes { if !p.variantes.is_empty() { ui.selectable_value(&mut v.parte, p.base.clone(), nome_da(&p.base)); } } });
    if v.parte != antes { v.peca = match cat.parte(&v.parte) { Some(p) => v.guardado.as_ref().and_then(|g| g.partes.get(&p.slots()[0])).map(|u| u.peca.clone()).filter(|x| x != "nenhuma" && p.tem(x)).unwrap_or_else(|| p.variantes[0].id.clone()), None => String::new() } }
    let p = cat.parte(&v.parte);
    if let Some(p) = p && !av.vai(&est.corpo, &p.base, &v.peca) && let Some(x) = p.variantes.iter().find(|x| av.vai(&est.corpo, &p.base, &x.id)) { v.peca = x.id.clone() }      // trocou para um corpo em que ela nao serve
    if let Some(p) = p { let l: Vec<_> = p.variantes.iter().filter(|x| av.vai(&est.corpo, &p.base, &x.id)).map(|x| (x.id.clone(), if x.nome.is_empty() { painel::nome(&x.id) } else { x.nome.clone() })).collect(); if let Some(x) = painel::opcoes(ui, Some(&v.peca), &l) { v.peca = x }
        if p.lados { ui.add_space(2.0); ui.horizontal(|ui| for (i, t) in ["Esquerdo", "Direito", "Os dois"].into_iter().enumerate() { ui.selectable_value(&mut v.lado, i, t); }); } }
    painel::titulo(ui, "Mostrar");
    let caixa = |ui: &mut egui::Ui, c: &mut bool, t: &str| { ui.checkbox(c, t); };
    caixa(ui, &mut v.encaixe, "Entrada e saída"); caixa(ui, &mut v.malha, "Linhas da malha"); caixa(ui, &mut v.ossos, "Uma cor para cada osso"); caixa(ui, &mut v.junto, "O corpo junto");
    if ui.button("Centralizar na peça").clicked() { v.enquadra = true }
    v.cor = p.and_then(|p| { let s = &p.slots()[0]; let u = est.partes.get(s)?; p.campos(&u.peca).into_iter().find(|c| c.id == "cor").and_then(|c| match u.valor(c) { Valor::Cor(x) => Some(x), _ => None }) });
    let Some(d) = &v.dados else { ui.add_space(8.0); ui.label(RichText::new("Carregando...").color(CINZA)); return };
    let eh_corpo = p.is_none(); let costurada = !d.aneis.is_empty() && !eh_corpo; let bate: usize = d.aneis.iter().map(|a| a.pontos.len()).sum(); let quer: usize = d.aneis.iter().map(|a| a.quer).sum();
    let puxa = mais_puxam(d); let soltos = d.pontos.iter().filter(|p| p.solto).count(); let sem = d.abertas.iter().filter(|x| !d.aneis.iter().any(|a| a.fios.contains(x))).count();
    painel::titulo(ui, "Cores das marcas");
    let chave = |ui: &mut egui::Ui, c: [u8; 3], t: String| { ui.horizontal_wrapped(|ui| { let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover()); ui.painter().rect_filled(r, 3.0, tinta(c)); ui.label(t); }); };
    if eh_corpo { chave(ui, SAI, format!("Saída: {} encaixes costurados", d.aneis.len())) }
    else if costurada { chave(ui, ENTRA, format!("Entrada: {bate} de {quer} pontos batem com o corpo")); if bate < quer { ui.label(RichText::new("Os que faltam vão deixar fresta na emenda.").color(egui::Color32::from_rgb(255, 130, 120))); } }
    else { chave(ui, ENTRA, "Entrada: os ossos que seguram a peça".into()) }
    if soltos > 0 { chave(ui, SOLTO, "Parte solta, que balança".into()) }
    if sem > 0 { chave(ui, ABERTA, "Borda aberta da malha".into()) }
    ui.add_space(4.0);
    if !eh_corpo { ui.label(RichText::new("Saída: nenhuma. Hoje só o corpo recebe peças.").color(CINZA)); }
    else if let Some(c) = av.corpo(&est.corpo) {
        ui.label(RichText::new("Presos nos ossos, sem costura:").color(CINZA));
        let mut g: BTreeMap<String, Vec<String>> = default(); for (n, s) in &c.slots { if !d.aneis.iter().any(|a| partes::base(&a.nome) == n) { g.entry(s.caminho.join(" / ")).or_default().push(nome_da(n)) } }
        for (k, l) in g { linha(ui, &k, l.join(", ")) }
    }
    if let Some(p) = p {
        let ss = p.slots(); let uso = est.partes[&ss[0]].clone(); let cs: Vec<(Campo, Valor)> = p.campos(&uso.peca).into_iter().map(|c| (c.clone(), uso.valor(c))).collect(); let mut muda = vec![];
        painel::titulo(ui, &format!("Campos ({})", cs.len()));
        if cs.is_empty() { ui.label(RichText::new("Esta peça não tem campos.").color(CINZA)); }
        painel::grupos(ui, "ver", 0, &cs, &mut muda);
        for (c, x) in muda { for s in &ss { est.partes.get_mut(s).unwrap().por(&c, x) } }
        if !cs.is_empty() { egui::CollapsingHeader::new("Como cada campo é por dentro").show(ui, |ui| for (c, _) in &cs {
            ui.label(RichText::new(&c.id).strong()); linha(ui, "tipo", &c.tipo); linha(ui, "de fábrica", texto(c.padrao, c)); if c.faixa.0 < c.faixa.1 { linha(ui, "faixa", format!("{:.2} a {:.2}", c.faixa.0, c.faixa.1)) }
            if !c.opcoes.is_empty() { linha(ui, "opções", c.opcoes.join(", ")) } if !c.segue.is_empty() { linha(ui, "segue", &c.segue) } if !c.alvos.is_empty() { linha(ui, "pinta", c.alvos.join(", ")) } ui.add_space(4.0);
        }); }
        ui.label(RichText::new("O que mudar aqui só fica se você vestir a peça.").size(12.5).color(CINZA));
        if ui.add_sized([ui.available_width(), 28.0], egui::Button::new("Vestir no boneco")).clicked() { if let Some(g) = &mut v.guardado { for s in &ss { g.partes.insert(s.clone(), est.partes[s].clone()); } } *vai = Some(p.aba.clone()) }
    } else { painel::titulo(ui, "Campos (1)"); let mut c = est.pele; ui.horizontal(|ui| { ui.label("Pele"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if ui.color_edit_button_rgb(&mut c).changed() { est.pele = c }); }); }
    painel::titulo(ui, "Informações");
    if let Some(p) = p {
        let var = p.variantes.iter().find(|x| x.id == v.peca); linha(ui, "código", format!("{}/{}", v.parte, v.peca)); linha(ui, "lugar", if p.lados { format!("{} (dois lados)", p.nome) } else { p.nome.clone() });
        if let Some(c) = av.corpo(&est.corpo).and_then(|c| c.slots.get(&p.base)) { linha(ui, "dentro de", c.caminho.join(" / ")) }
        linha(ui, "como prende", if costurada { "costurada na pele".into() } else { match puxa.first() { Some(x) if x.2 > 0.99 => format!("presa no osso {}", x.0), Some(_) => format!("dobra com {} ossos", puxa.len()), None => "em nada".into() } });
        if let Some(l) = av.ficha(&v.parte, &v.peca).and_then(|j| j["serve_em"].as_array()) { linha(ui, "serve em", l.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")) }
        if let Some(x) = var.filter(|x| !x.cobre.is_empty()) { linha(ui, "esconde", x.cobre.iter().map(|b| nome_da(b)).collect::<Vec<_>>().join(", ")) }
        let (o, l) = origem(av, &v.parte, &v.peca, &est.corpo); linha(ui, "origem", o); for (n, t) in l { linha(ui, "arquivo", if t > 0 { format!("{n} ({})", tamanho(t)) } else { n }) }
    }
    linha(ui, "pontos", if d.no_arquivo == d.pontos.len() { d.pontos.len().to_string() } else { format!("{} ({} no arquivo)", d.pontos.len(), d.no_arquivo) }); linha(ui, "triângulos", d.triangulos.to_string()); linha(ui, "bordas abertas", format!("{} arestas", d.abertas.len()));
    if soltos > 0 { linha(ui, "balança", format!("{:.0}% dos pontos, {} ossos próprios", soltos as f32 * 100.0 / d.pontos.len() as f32, d.ossos.iter().filter(|x| x.0.starts_with("mola_")).count())) }
    linha(ui, "expressões", if d.formas.is_empty() { "nenhuma".into() } else { d.formas.len().to_string() });
    if !d.formas.is_empty() { egui::CollapsingHeader::new("Lista de expressões").show(ui, |ui| { ui.label(d.formas.iter().cloned().collect::<Vec<_>>().join(", ")); }); }
    egui::CollapsingHeader::new(format!("Materiais ({})", d.materiais.len())).show(ui, |ui| for m in &d.materiais { ui.label(m); });
    egui::CollapsingHeader::new(format!("Ossos que seguram ({})", puxa.len())).show(ui, |ui| for (n, e, w) in &puxa { ui.horizontal(|ui| { let i = d.ossos.iter().position(|x| x.1 == *e).unwrap_or(0); let c = cor_do_osso(i).to_srgba(); let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover()); ui.painter().rect_filled(r, 3.0, tinta([c.red, c.green, c.blue].map(|x| (x * 255.0) as u8))); ui.label(format!("{n}  {:.1}%", w * 100.0)); }); });
}
/// FOTO_PECA="pasta|mao/padrao,corpo,...[|corpo do boneco]": fotografa a aba com cada peca e fecha. So para conferir.
pub fn ensaio(mut n: Local<usize>, mut v: ResMut<Ver>, mut tela: ResMut<Tela>, mut est: ResMut<Estado>, med: Res<Medidas>, mut c: Commands, mut sair: MessageWriter<AppExit>, mut janela: Query<&mut Window, With<bevy::window::PrimaryWindow>>) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let Ok(t) = std::env::var("FOTO_PECA") else { return }; let t: Vec<&str> = t.split('|').collect(); let l: Vec<&str> = t[1].split(',').collect(); *n += 1;
    if *n == 1 && let Ok(mut j) = janela.single_mut() { j.resolution.set(1280.0, 1350.0) }
    if *n < 30 { if let Some(b) = t.get(2) { est.corpo = b.to_string() } return }
    let (i, q) = ((*n - 30) / 70, (*n - 30) % 70);
    if i >= l.len() { if q == 0 { tela.aba = "Corpo".into(); v.junto = false } if q == 40 { c.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{}/fim.png", t[0]))); } if q == 60 { sair.write(AppExit::Success); } return }
    if q == 0 { let (x, modo) = l[i].split_once('+').unwrap_or((l[i], "")); tela.aba = ABA.into(); v.abre(&med.cat, x).unwrap(); v.lado = if modo.contains("dois") { 2 } else { 0 }; v.ossos = modo.contains("ossos"); v.junto = modo.contains("junto") }
    if q == 60 { if let Some(d) = &v.dados { println!("VER {} pontos={} triangulos={} abertas={} aneis={:?}", l[i], d.pontos.len(), d.triangulos, d.abertas.len(), d.aneis.iter().map(|a| (a.nome.as_str(), a.pontos.len(), a.quer, a.fios.len())).collect::<Vec<_>>()) } else { println!("VER {} SEM DADOS", l[i]) } c.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{}/{i}_{}.png", t[0], l[i].replace('/', "_")))); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn aresta_aberta_tem_um_triangulo() {
        let (todas, abertas) = arestas(&[[0, 1, 2], [2, 1, 3], [3, 3, 1]]); assert_eq!(todas.len(), 5); assert_eq!(abertas, [[0, 1], [0, 2], [1, 3], [2, 3]]);
    }
    #[test] fn anel_so_com_os_que_batem() {
        let p = |x: f32| Ponto { lugar: Vec3::new(x, 0.0, 0.0), ..default() }; let ps = [p(0.0), p(1.0), p(2.0)];
        let a = anel("mao_E", &[Vec3::ZERO, Vec3::new(1.00001, 0.0, 0.0), Vec3::new(1.5, 0.0, 0.0)], &ps, &[[0, 1], [1, 2]]); assert_eq!((a.pontos, a.fios, a.quer), (vec![0, 1], vec![[0, 1]], 3));
    }
    #[test] fn nome_do_osso() { for (a, b) in [("mixamorig:LeftArm_forma", "LeftArm"), ("mixamorig:Head", "Head"), ("x", "x")] { assert_eq!(osso(a), b) } }
    #[test] fn abre_so_o_que_existe() {
        let cat = Medidas::ler(&CORPOS).cat; let mut v = Ver::default();
        assert!(v.abre(&cat, "mao/padrao").is_ok()); assert_eq!((v.parte.as_str(), v.peca.as_str()), ("mao", "padrao")); for x in ["mao", "mao/xyz", "asa/x", "chapeu/nenhuma", ""] { assert!(v.abre(&cat, x).is_err(), "{x}") } assert_eq!(v.parte, "mao"); assert!(v.abre(&cat, CORPO).is_ok());
    }
    /// Todo slot costurado tem encaixe nos dois corpos, e vice-versa.
    #[test] fn encaixes_batem_com_as_partes() {
        let cat = Medidas::ler(&CORPOS).cat; let quer: BTreeSet<String> = cat.partes.iter().filter(|p| !p.roupa).flat_map(Parte::slots).collect();
        for (c, e) in Ver::default().encaixes { assert_eq!(e.keys().cloned().collect::<BTreeSet<_>>(), quer, "{c}: rode exportar_encaixes.py"); assert!(e.values().all(|v| v.len() > 8)) }
    }
    #[test] fn so_a_peca_fica_vestida() {
        let cat = Medidas::ler(&CORPOS).cat; let mut v = Ver::default(); v.abre(&cat, "chapeu/palha").unwrap(); let u = so_ela(&cat, &v, &cat.de_fabrica());
        assert!(cat.partes.iter().filter(|p| p.roupa).all(|p| p.slots().iter().all(|s| (u[s].peca == "nenhuma") != (p.base == "chapeu")))); assert_eq!(u["chapeu"].peca, "palha");
    }
}
