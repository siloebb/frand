//! Teste do personagem modular do frand2 no Bevy.
//!   cargo run --offline                  janela com painel
//!   cargo run --offline -- --teste DIR   sem janela: tira as fotos de conferencia em DIR e sai
mod camera;
mod cel;
mod expressao;
mod ficha;
mod medidas; mod mola; mod painel; mod propriedade; mod recorte;
use bevy::{
    app::{AppExit, ScheduleRunnerPlugin}, camera::{visibility::NoFrustumCulling, RenderTarget}, core_pipeline::tonemapping::Tonemapping,
    gltf::GltfMaterialName, mesh::{morph::MeshMorphWeights, skinning::SkinnedMesh}, prelude::*,
    render::{render_resource::{TextureFormat, TextureUsages}, view::screenshot::{save_to_disk, Screenshot}},
    window::ExitCondition, winit::WinitPlugin, world_serialization::WorldInstanceReady,
};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use camera::{Olhar, Vista};
use cel::{Contorno, Toon};
use medidas::Medidas;
use recorte::Parte;
use std::{collections::BTreeMap, path::PathBuf, time::Duration};

const ORDEM: [&str; 6] = ["nariz", "olho", "boca", "orelha", "mao", "pe"];
/// Corpos que existem: nome e tabela de controles. A malha e <nome>.glb; tudo sai do Blender (exportar_glb.py).
const CORPOS: [(&str, &str); 2] = [("masculino", include_str!("../assets/masculino.json")), ("feminino", include_str!("../assets/feminino.json"))];
const PELE: [f32; 3] = [0.90, 0.50, 0.32];
const INICIO: [&str; 6] = ["anime", "anime", "neutra", "padrao", "padrao", "padrao"];

#[derive(Clone, PartialEq)]
struct Cel { liga: bool, contorno: f32, corte: f32, maciez: f32, tres: bool, borda: f32, sombra: [f32; 3] }
impl Default for Cel { fn default() -> Self { Self { liga: true, contorno: 2.5, corte: 0.52, maciez: 0.01, tres: false, borda: 0.35, sombra: [0.72, 0.42, 0.45] } } }

#[derive(Resource)]
struct Estado {
    variantes: BTreeMap<String, Vec<String>>,
    escolha: BTreeMap<String, String>,
    anda: bool, piscar: bool, falar: bool, por_parte: bool,
    corpo: String, // qual corpo aparece
    roupa: BTreeMap<String, (String, [f32; 3])>, // o que veste e a cor
    pele: [f32; 3],
    cel: Cel,
    rosto: expressao::Cara, // o que a pessoa escolheu; piscar e falar entram por cima (expressao.rs)
    props: propriedade::Props, // cores e numeros das partes
    vista: Vista,
    nome: String, recado: String, // ficha do personagem
    tempo_fixo: Option<f32>, // so no teste: instante parado da animacao
    passo: Option<f32>, // so no teste: balanca a roupa, um passo fixo por quadro
    corta: bool, // esconde a pele sob a roupa; so o teste desliga, para comparar
    mola: bool, gira: bool, // roupa balanca; boneco vira de um lado para o outro
}
impl Default for Estado {
    fn default() -> Self {
        Self {
            variantes: BTreeMap::new(),
            escolha: ORDEM.iter().zip(INICIO).map(|(a, b)| (a.to_string(), b.to_string())).collect(),
            anda: false, piscar: true, falar: false, por_parte: false, corpo: CORPOS[0].0.into(), roupa: BTreeMap::new(), pele: PELE, cel: Cel::default(),
            rosto: default(), props: default(),
            vista: Vista::default(), nome: String::new(), recado: String::new(), tempo_fixo: None, passo: None, corta: true, mola: true, gira: false,
        }
    }
}
#[derive(Component)] struct Boneco(&'static str);
#[derive(Component)] struct Peca { base: String, variante: String }
#[derive(Component)] struct PosParada(Transform);
#[derive(Component)] struct Toca(AnimationNodeIndex);
#[derive(Resource, Default)] struct Cores(BTreeMap<String, (Handle<StandardMaterial>, Handle<Toon>, Color)>, u32); // o numero sobe a cada arquivo carregado
/// Os dois jeitos de pintar o mesmo pedaco.
#[derive(Component)] struct Dois(Handle<StandardMaterial>, Handle<Toon>);
#[derive(Component)] struct Linha;
#[derive(Resource)] struct Tinta(Handle<Contorno>);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let teste = args.iter().position(|a| a == "--teste").map(|i| PathBuf::from(&args[i + 1]));
    let mut app = App::new();
    let assets = AssetPlugin { file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(), ..default() };
    let troca = args.iter().any(|a| a == "--trocas");
    let mede = args.iter().position(|a| a == "--mede").map(|i| args.get(i + 1).and_then(|x| x.parse().ok()).unwrap_or(40usize));
    if let Some(n) = mede {
        app.add_plugins(DefaultPlugins.set(assets).set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() }).disable::<WinitPlugin>())
            .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
            .insert_resource(Mede { n, quadros: 0, tempos: vec![], antes: std::time::Instant::now() })
            .add_systems(Startup, abre_mede).add_systems(Update, roda_mede);
        if troca { panic!("use --mede ou --trocas") }
    } else if troca {
        app.add_plugins(DefaultPlugins.set(assets).set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() }).disable::<WinitPlugin>())
            .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_millis(4)))
            .add_systems(Startup, abre_janela_sem_tela).add_systems(Update, roda_trocas);
    } else if let Some(dir) = teste {
        app.add_plugins(DefaultPlugins.set(assets).set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() }).disable::<WinitPlugin>())
            .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_millis(8)))
            .insert_resource(Roteiro::novo(dir))
            .add_systems(Startup, abre_teste).add_systems(Update, roda_teste.before(aplica_pecas).before(mostra_corpo).before(anima_corpo).before(gira_boneco));
    } else {
        app.add_plugins(DefaultPlugins.set(assets).set(WindowPlugin { primary_window: Some(Window { title: "frand2: teste no Bevy".into(), resolution: (1280, 800).into(), ..default() }), ..default() }))
            .add_plugins(EguiPlugin::default()).init_resource::<painel::Tela>()
            .add_systems(Startup, (abre_janela, painel::abre)).add_systems(EguiPrimaryContextPass, painel::painel).add_systems(Update, (camera::mexe.before(camera), painel::fotografa));
    }
    app.add_plugins((MaterialPlugin::<Toon>::default(), MaterialPlugin::<Contorno>::default()));
    app.insert_resource(Medidas::ler(&CORPOS));
    app.insert_resource(ClearColor(Color::srgb(0.82, 0.84, 0.88)))
        .insert_resource(GlobalAmbientLight { brightness: 180.0, ..default() })
        .init_resource::<Estado>().init_resource::<Cores>().init_resource::<recorte::Copias>()
        .add_systems(Startup, (luz, veste_padrao))
        .add_systems(Update, (recorte::recorta.before(aplica_pecas).before(liga_cel), aplica_pecas, troca_corpo, mostra_corpo.after(troca_corpo), (anima_corpo, medidas::aplica).chain(), expressao::rosto, cores, liga_cel, acorda_chaves, camera, gira_boneco, propriedade::clarao))
        .add_systems(PostUpdate, mola::balanca.after(TransformSystems::Propagate))
        .run();
}

fn luz(mut c: Commands, mut tintas: ResMut<Assets<Contorno>>) {
    c.insert_resource(Tinta(tintas.add(Contorno { cor: LinearRgba::rgb(0.020, 0.006, 0.008), medida: Vec4::new(2.5, 0.006, 0.0, 0.0) })));
    // principal, de enchimento e de tras: nenhum lado fica chapado
    for (lux, de) in [(3800.0, Vec3::new(-1.5, 2.5, 3.0)), (1300.0, Vec3::new(3.0, 1.0, 1.5)), (2200.0, Vec3::new(0.8, 2.0, -3.0))] {
        c.spawn((DirectionalLight { illuminance: lux, shadow_maps_enabled: false, ..default() }, Transform::from_translation(de).looking_at(Vec3::ZERO, Vec3::Y)));
    }
}
fn veste_padrao(mut est: ResMut<Estado>, med: Res<Medidas>) { est.roupa = med.roupa_padrao() }
fn por_boneco(c: &mut Commands, srv: &AssetServer, graphs: &mut Assets<AnimationGraph>, arq: &'static str) {
    let (g, i) = AnimationGraph::from_clip(srv.load(GltfAssetLabel::Animation(0).from_asset(format!("{arq}.glb"))));
    let g = graphs.add(g);
    c.spawn((Boneco(arq), WorldAssetRoot(srv.load(GltfAssetLabel::Scene(0).from_asset(format!("{arq}.glb")))), AnimationGraphHandle(g), Toca(i))).observe(pronto);
}
fn abre_janela(mut c: Commands) {
    c.spawn((Camera3d::default(), Tonemapping::None, Olhar, Transform::default()));
}

/// O arquivo carregou: anota pecas, posicao parada dos ossos e materiais.
fn pronto(
    ev: On<WorldInstanceReady>, mut c: Commands, filhos: Query<&Children>, nomes: Query<&Name>, tr: Query<&Transform>,
    raiz: Query<(&AnimationGraphHandle, &Toca, &Boneco)>, tocadores: Query<Entity, With<AnimationPlayer>>,
    mats: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>, std: Res<Assets<StandardMaterial>>,
    malhas: Query<(&Mesh3d, &ChildOf, Option<&SkinnedMesh>, Option<&MeshMorphWeights>)>, mut toons: ResMut<Assets<Toon>>, tinta: Res<Tinta>,
    mut est: ResMut<Estado>, mut cores: ResMut<Cores>, med: Res<Medidas>, pais: Query<&ChildOf>,
) {
    let Ok((g, t, b)) = raiz.get(ev.entity) else { return };
    let (mut np, mut no, mut nm) = (0, 0, 0);
    for e in filhos.iter_descendants(ev.entity) {
        if tocadores.contains(e) { c.entity(e).insert((AnimationGraphHandle(g.0.clone()), Toca(t.0))); }
        if let Ok((n, m)) = mats.get(e) {
            nm += 1;
            let cor = std.get(&m.0).map(|x| x.base_color).unwrap_or(Color::WHITE);
            let parte = n.0.starts_with("parte_") || n.0.starts_with("tecido_");
            let do_corpo = malhas.get(e).ok().and_then(|x| nomes.get(x.1.0).ok()).is_some_and(|x| x.as_str() == "Corpo");
            let pedaco = n.0.strip_prefix("parte_").filter(|_| do_corpo).map(str::to_string);
            if let Some(p) = &pedaco && let Ok(x) = malhas.get(e) { c.entity(e).insert(Parte::nova(p, &x.0.0)); }
            let toon = cores.0.entry(format!("{}|{}", b.0, n.0)).or_insert_with(|| {
                let t = Toon { cor: cor.into(), sombra: LinearRgba::WHITE, luz: if parte { Vec4::new(-1.5, 2.5, 3.0, 0.0) } else { Vec4::W }, ajuste: Vec4::ZERO, brilho: Vec4::ZERO, rampa: None };
                (m.0.clone(), toons.add(t), cor)
            });
            if toon.0 != m.0 { toon.0 = m.0.clone() } // corpo carregado de novo: o material do arquivo e outro
            let toon = toon.1.clone();
            c.entity(e).insert(Dois(m.0.clone(), toon));
            // contorno: gemeo da pele, no mesmo no, com os mesmos ossos e shape keys
            if parte && let Ok((malha, pai, pele, chaves)) = malhas.get(e) {
                let mut g = c.spawn((Linha, malha.clone(), MeshMaterial3d(tinta.0.clone()), NoFrustumCulling, ChildOf(pai.0), Visibility::Hidden));
                if let Some(p) = &pedaco { g.insert(Parte::nova(p, &malha.0)); }
                if let Some(x) = pele { g.insert(x.clone()); }
                if let Some(x) = chaves { g.insert(x.clone()); }
            }
        }
        let Ok(n) = nomes.get(e) else { continue };
        if let Some(o) = tr.get(e).ok().and_then(|t| med.osso(if b.0 == "colado" { CORPOS[0].0 } else { b.0 }, n, t)) { c.entity(e).insert(o); }
        if n.starts_with("mixamorig") { no += 1; if let Ok(x) = tr.get(e) { c.entity(e).insert(PosParada(*x)); } }
        else if let Some((slot, var)) = n.split_once("__") {
            if mats.contains(e) || var.contains('.') { continue } // primitivas filhas
            np += 1;
            let base = slot.split('_').next().unwrap().to_string();
            let v = est.variantes.entry(base.clone()).or_default();
            if !v.iter().any(|x| x == var) { v.push(var.to_string()); v.sort(); }
            c.entity(e).insert(Peca { base, variante: var.to_string() });
        }
    }
    // roupas que balancam
    if let Some((_, txt)) = CORPOS.iter().find(|x| x.0 == b.0) {
        let por_nome = filhos.iter_descendants(ev.entity).filter_map(|e| Some((nomes.get(e).ok()?.to_string(), e))).collect();
        let parado = |e: Entity| std::iter::once(e).chain(pais.iter_ancestors(e).take_while(|a| *a != ev.entity)).filter_map(|x| tr.get(x).ok()).fold(Mat4::IDENTITY, |m, t| t.to_matrix() * m);
        c.entity(ev.entity).insert(mola::liga(txt, &por_nome, parado));
    }
    cores.1 += 1;
    println!("PRONTO {} pecas={np} ossos={no} pedacos={nm}", b.0);
}
/// Deixa carregado so o corpo escolhido. O antigo sai quando o novo fica pronto, para a tela nao piscar.
fn troca_corpo(mut c: Commands, est: Res<Estado>, srv: Res<AssetServer>, mut graphs: ResMut<Assets<AnimationGraph>>, teste: Option<Res<Roteiro>>, q: Query<(Entity, &Boneco, Has<mola::Panos>)>, mut cores: ResMut<Cores>, mut copias: ResMut<recorte::Copias>) {
    if teste.is_some() { return } // o teste de fotos usa todos ao mesmo tempo
    let Some((nome, _)) = CORPOS.iter().find(|x| x.0 == est.corpo) else { return };
    if !q.iter().any(|x| x.1.0 == *nome) { por_boneco(&mut c, &srv, &mut graphs, nome); return }
    if q.iter().any(|x| x.1.0 == *nome && !x.2) { return }
    for (e, b, _) in &q { if b.0 != *nome {
        c.entity(e).despawn(); recorte::limpa(&mut copias); let antigo = format!("{}|", b.0); cores.0.retain(|k, _| !k.starts_with(&antigo));
    } }
}
fn mostra_corpo(est: Res<Estado>, mut q: Query<(&Boneco, &mut Visibility, Has<mola::Panos>)>) {
    let chegou = q.iter().any(|x| x.0.0 == est.corpo && x.2) || est.corpo == "colado";
    for (b, mut v, _) in &mut q {
        let novo = if b.0 == est.corpo || !chegou { Visibility::Inherited } else { Visibility::Hidden };
        if *v != novo { *v = novo }
    }
}
fn aplica_pecas(est: Res<Estado>, med: Res<Medidas>, mut q: Query<(&Peca, &mut Visibility)>, mut pele: Query<(&Parte, &mut Visibility), (Without<Peca>, Without<Linha>)>) {
    let some = med.coberto(&est.roupa);
    for (p, mut v) in &mut q {
        let quer = est.roupa.get(&p.base).map(|x| &x.0).or(est.escolha.get(&p.base));
        let novo = if quer == Some(&p.variante) && !some.contains(&p.base) { Visibility::Inherited } else { Visibility::Hidden };
        if *v != novo { *v = novo }
    }
    for (p, mut v) in &mut pele {
        let novo = if p.vazio || some.contains(&p.nome) { Visibility::Hidden } else { Visibility::Inherited };
        if *v != novo { *v = novo }
    }
}
fn gira_boneco(time: Res<Time>, est: Res<Estado>, mut q: Query<&mut Transform, With<Boneco>>) {
    let a = if est.gira { (est.tempo_fixo.unwrap_or(time.elapsed_secs()) * 3.0).sin() * 1.3 } else { 0.0 };
    for mut t in &mut q { let r = Quat::from_rotation_y(a); if t.rotation != r { t.rotation = r } }
}
fn anima_corpo(est: Res<Estado>, mut q: Query<(&mut AnimationPlayer, &Toca)>, mut ossos: Query<(&PosParada, &mut Transform)>) {
    for (mut p, t) in &mut q {
        if let Some(s) = est.tempo_fixo {
            let a = p.play(t.0); a.seek_to(s); a.pause();
        } else if est.anda {
            if !p.is_playing_animation(t.0) { p.play(t.0).repeat(); }
        } else if p.is_playing_animation(t.0) {
            p.stop_all();
            for (r, mut x) in &mut ossos { *x = r.0 }
        }
    }
}
fn cores(est: Res<Estado>, cs: Res<Cores>, mut mats: ResMut<Assets<StandardMaterial>>, mut toons: ResMut<Assets<Toon>>, mut tintas: ResMut<Assets<Contorno>>, tinta: Res<Tinta>, med: Res<Medidas>, mut imgs: ResMut<Assets<Image>>, mut rampas: Local<BTreeMap<String, Handle<Image>>>, mut antes: Local<Option<(bool, [f32; 3], usize, Cel, BTreeMap<String, (String, [f32; 3])>, propriedade::Props)>>) {
    let agora = (est.por_parte, est.pele, cs.1 as usize, est.cel.clone(), est.roupa.clone(), est.props.clone());
    if antes.as_ref() == Some(&agora) { return }
    *antes = Some(agora);
    let k = &est.cel;
    let pinturas = propriedade::pinturas(&med.props, &est.props, |s| s.strip_prefix("tecido_").and_then(|b| est.roupa.get(b)).map(|x| x.1));
    for (m, p) in &pinturas { if let Some((a, z)) = p.rampa {
        let h = rampas.entry(m.clone()).or_insert_with(|| imgs.add(propriedade::rampa(a, z)));
        if let Some(mut im) = imgs.get_mut(&*h) { *im = propriedade::rampa(a, z) }
    } }
    for (n, (h, t, orig)) in &cs.0 {
        let n = n.split('|').nth(1).unwrap();
        if let Some(p) = pinturas.get(n) {
            let r = p.rampa.and_then(|_| rampas.get(n).cloned());
            let c = if r.is_some() { Color::WHITE } else { p.cor.map_or(*orig, |c| Color::linear_rgb(c[0], c[1], c[2])) };
            if let Some(mut m) = mats.get_mut(h) { m.base_color = c; m.base_color_texture = r.clone(); m.emissive_texture = r.clone(); m.emissive = if p.brilho > 0.0 { c.to_linear() * (p.brilho * 4.0) } else { LinearRgba::BLACK }; }
            if let Some(mut m) = toons.get_mut(t) { m.cor = c.into(); m.brilho = Vec4::new(p.brilho, if r.is_some() { 1.0 } else { 0.0 }, 0.0, 0.0); m.rampa = r; }
            continue;
        }
        let cor = if let Some(x) = n.strip_prefix("tecido_").and_then(|b| est.roupa.get(b)) { Color::linear_rgb(x.1[0], x.1[1], x.1[2]) }
            else if !n.starts_with("parte_") { continue }
            else if est.por_parte { *orig } else { Color::linear_rgb(est.pele[0], est.pele[1], est.pele[2]) };
        if let Some(mut m) = mats.get_mut(h) { m.base_color = cor; }
        if let Some(mut m) = toons.get_mut(t) {
            m.cor = cor.into(); m.sombra = LinearRgba::rgb(k.sombra[0], k.sombra[1], k.sombra[2]);
            m.ajuste = Vec4::new(k.corte, k.maciez, if k.tres { 3.0 } else { 2.0 }, k.borda);
        }
    }
    if let Some(mut m) = tintas.get_mut(&tinta.0) { m.medida.x = k.contorno; }
}
/// Troca o material de cada pedaco e mostra/esconde o contorno.
fn liga_cel(est: Res<Estado>, mut c: Commands, q: Query<(Entity, &Dois, Has<MeshMaterial3d<Toon>>)>, mut linhas: Query<(&mut Visibility, Option<&Parte>), With<Linha>>, med: Res<Medidas>) {
    for (e, d, ja) in &q {
        if est.cel.liga && !ja { c.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(d.1.clone())); }
        if !est.cel.liga && ja { c.entity(e).remove::<MeshMaterial3d<Toon>>().insert(MeshMaterial3d(d.0.clone())); }
    }
    let (some, liga) = (med.coberto(&est.roupa), est.cel.liga && est.cel.contorno > 0.05);
    for (mut v, p) in &mut linhas {
        let novo = if liga && !p.is_some_and(|p| p.vazio || some.contains(&p.nome)) { Visibility::Inherited } else { Visibility::Hidden };
        if *v != novo { *v = novo }
    }
}
/// Malha com shape key criada por codigo (o contorno) fica parada no Bevy 0.20 se nada nela mudar depois do
/// primeiro quadro visivel. O toque resolve. As pecas do arquivo nao precisam (medido), mas sao poucas.
fn acorda_chaves(mut q: Query<(&mut Mesh3d, &ViewVisibility), With<MeshMorphWeights>>) {
    for (mut m, v) in &mut q { if v.get() { m.set_changed(); } }
}
fn camera(est: Res<Estado>, mut q: Query<&mut Transform, With<Olhar>>) { for mut t in &mut q { *t = est.vista.lugar() } }

// ---------------------------------------------------------------- teste sem janela
struct Foto { nome: String, arq: &'static str, escolha: Vec<(&'static str, &'static str)>, tempo: f32, rosto: Vec<(&'static str, f32)>, cam: (f32, f32, f32), por_parte: bool, cel: u8, corpo: &'static [(&'static str, f32)] } // cel: 0 normal, 1 cel, 2 cel sem contorno, 3 cel 3 tons
const TIPOS: [(&str, &[(&str, f32)]); 6] = [("normal", &[]), ("crianca", &[("altura", 0.75), ("cabeca", 1.3), ("perna_comp", 0.8), ("braco_comp", 0.85)]),
    ("alto", &[("altura", 1.1), ("cabeca", 0.8), ("perna_comp", 1.4), ("braco_comp", 1.25), ("tronco", 1.15)]),
    ("forte", &[("ombro", 1.3), ("braco_gross", 1.4), ("perna_gross", 1.3), ("barriga", 1.15), ("mao", 1.3), ("pe", 1.2)]),
    ("gordo", &[("barriga", 1.4), ("quadril", 1.25), ("perna_gross", 1.3), ("braco_gross", 1.25), ("perna_comp", 0.85)]),
    ("magro", &[("barriga", 0.75), ("quadril", 0.85), ("perna_gross", 0.75), ("braco_gross", 0.7), ("ombro", 0.85)])];
const MISTURAS: [(&str, [&str; 4]); 4] = [("mistA", ["normal", "reta", "fino", "rabo"]), ("mistB", ["repicada", "repicada", "longo", "longo"]), ("mistC", ["rente", "nenhuma", "nenhuma", "nenhuma"]), ("mistD", ["normal", "lado", "chanel", "rabo"])];
const LOOKS: [&[&str]; 4] = [&["camisa/camiseta", "calca/calca", "calcado/sapato"], &["camisa/manga_longa", "calca/saia", "calcado/bota"], &["camisa/regata", "calca/bermuda", "calcado/bota", "luva/luva"], &["camisa/manga_longa", "calca/calca", "calcado/bota", "luva/luva"]];
#[derive(Resource)]
struct Roteiro { dir: PathBuf, fotos: Vec<Foto>, i: usize, espera: u32, pedida: bool, alvo: Option<Handle<Image>> }
impl Roteiro {
    fn novo(dir: PathBuf) -> Self {
        std::fs::create_dir_all(&dir).unwrap();
        let mut f = vec![];
        // 1. emenda: pecas separadas x colado, mesma pose, mesma camera
        for (ti, t) in [0.0f32, 0.3, 0.625, 1.3, 1.875].into_iter().enumerate() {
            for (ci, cam) in [(0.35, 1.25, 0.5), (1.9, 1.25, 0.5), (3.14, 1.25, 0.5), (0.2, 0.55, 0.8)].into_iter().enumerate() {
                for arq in ["masculino", "colado"] {
                    f.push(Foto { nome: format!("emenda_{ti}_{ci}_{}", if arq == "colado" { "colado" } else { "pecas" }), arq, escolha: vec![], tempo: t, rosto: vec![], cam, por_parte: false, cel: 0, corpo: &[] });
                }
            }
        }
        // 2. rosto
        for (n, r) in [("parado", vec![]), ("meio", vec![("piscar_E", 0.6), ("piscar_D", 0.6)]), ("fechado", vec![("piscar_E", 1.0), ("piscar_D", 1.0)]), ("piscadela", vec![("piscar_E", 1.0)]),
            ("A", vec![("boca_A", 1.0)]), ("E", vec![("boca_E", 1.0)]), ("I", vec![("boca_I", 1.0)]), ("O", vec![("boca_O", 1.0)]), ("U", vec![("boca_U", 1.0)]), ("fechada", vec![("boca_fechada", 1.0)])] {
            for arq in ["masculino", "colado"] {
                f.push(Foto { nome: format!("rosto_{n}_{}", if arq == "colado" { "colado" } else { "pecas" }), arq, escolha: vec![], tempo: 0.0, rosto: r.clone(), cam: (0.2, 0.55, 0.78), por_parte: false, cel: 0, corpo: &[] });
            }
        }
        // de perto: olho fechado e boca aberta, para ver a luz das shape keys
        for (n, r, cam) in [("olho", vec![], (0.5, 0.30, 0.81)), ("olho_fechado", vec![("piscar_E", 1.0), ("piscar_D", 1.0)], (0.5, 0.30, 0.81)), ("boca_A", vec![("boca_A", 1.0)], (0.2, 0.30, 0.70))] {
            f.push(Foto { nome: format!("perto_{n}"), arq: "masculino", escolha: vec![], tempo: 0.0, rosto: r, cam, por_parte: false, cel: 0, corpo: &[] });
        }
        // 3. trocas
        for (n, e) in [("A", vec![("olho", "redondo"), ("boca", "sorriso")]), ("B", vec![("nariz", "bola"), ("olho", "bravo"), ("mao", "gancho"), ("pe", "casco")]),
            ("C", vec![("nariz", "longo_retangular"), ("olho", "amendoado"), ("boca", "aberta_O"), ("orelha", "robo"), ("mao", "bola"), ("pe", "bloco")]),
            ("D", vec![("olho", "amendoado"), ("boca", "sorriso"), ("orelha", "elfo"), ("mao", "grande"), ("pe", "grande")])] {
            for pp in [false, true] { f.push(Foto { nome: format!("troca_{n}_{}", if pp { "cor" } else { "pele" }), arq: "masculino", escolha: e.clone(), tempo: 0.625, rosto: vec![], cam: (0.35, 1.3, 0.5), por_parte: pp, cel: 0, corpo: &[] }); }
        }
        // 4. cel shading
        let eu = "masculino";
        for (n, cam) in [("frente", (0.2, 1.25, 0.5)), ("lado", (1.57, 1.25, 0.5)), ("costas", (3.14, 1.25, 0.5)), ("rosto", (0.25, 0.55, 0.78)), ("mao", (0.5, 0.4, 0.4)), ("longe", (0.3, 2.5, 0.5))] {
            for k in 0..4u8 { f.push(Foto { nome: format!("cel_{n}_{k}"), arq: eu, escolha: vec![], tempo: 0.0, rosto: vec![], cam, por_parte: false, cel: k, corpo: &[] }); }
        }
        for (ti, t) in [0.3f32, 0.625, 1.3].into_iter().enumerate() { for arq in [eu, "colado"] {
            f.push(Foto { nome: format!("celpose_{ti}_{}", if arq == eu { "pecas" } else { "colado" }), arq, escolha: vec![], tempo: t, rosto: vec![], cam: (0.35, 1.25, 0.5), por_parte: false, cel: 1, corpo: &[] });
        } }
        for (n, r) in [("meio", vec![("piscar_E", 0.6), ("piscar_D", 0.6)]), ("fechado", vec![("piscar_E", 1.0), ("piscar_D", 1.0)]), ("A", vec![("boca_A", 1.0)]), ("O", vec![("boca_O", 1.0)])] {
            f.push(Foto { nome: format!("celrosto_{n}"), arq: eu, escolha: vec![], tempo: 0.0, rosto: r, cam: (0.25, 0.55, 0.78), por_parte: false, cel: 1, corpo: &[] });
        }
        for (n, e) in [("A", vec![("olho", "redondo"), ("boca", "sorriso")]), ("B", vec![("nariz", "bola"), ("olho", "bravo"), ("mao", "gancho"), ("pe", "casco")]),
            ("C", vec![("nariz", "longo_retangular"), ("olho", "amendoado"), ("boca", "aberta_O"), ("orelha", "robo"), ("mao", "bola"), ("pe", "bloco")]),
            ("D", vec![("olho", "amendoado"), ("boca", "sorriso"), ("orelha", "elfo"), ("mao", "grande"), ("pe", "grande")])] {
            for pp in [false, true] { f.push(Foto { nome: format!("celtroca_{n}_{}", if pp { "cor" } else { "pele" }), arq: eu, escolha: e.clone(), tempo: 0.625, rosto: vec![], cam: (0.35, 1.3, 0.5), por_parte: pp, cel: 1, corpo: &[] }); }
        }
        // 6. controles de corpo (os mesmos tipos do fotos.py)
        for (n, v) in TIPOS { for (t, cam) in [(0.0f32, (0.35, 1.75, 0.55)), (0.625, (0.35, 1.75, 0.55)), (1.875, (1.3, 1.75, 0.55))] { for arq in [eu, "colado"] {
            f.push(Foto { nome: format!("corpo_{n}_{}_{}", (t * 1000.0) as u32, if arq == eu { "pecas" } else { "colado" }), arq, escolha: vec![], tempo: t, rosto: vec![], cam, por_parte: false, cel: 1, corpo: v });
        } } }
        // 9. roupas
        for (b, arq) in [("m", "masculino"), ("f", "feminino")] { for l in 0..LOOKS.len() {
            for (n, t, cam, v) in [("frente", 0.0f32, (0.35, 1.5, 0.48), &[][..]), ("costas", 0.0, (2.8, 1.5, 0.48), &[]), ("anda1", 0.625, (0.35, 1.5, 0.48), &[]), ("anda2", 1.875, (1.0, 1.5, 0.48), &[]), ("forte", 0.625, (0.35, 1.6, 0.5), TIPOS[3].1), ("gordo", 1.875, (0.35, 1.6, 0.5), TIPOS[4].1)] {
                f.push(Foto { nome: format!("roupa_{l}_{b}_{n}"), arq, escolha: vec![], tempo: t, rosto: vec![], cam, por_parte: false, cel: 1, corpo: v });
            }
        } }
        // 11. buracos na pele cortada: de cima e de baixo
        for (b, arq) in [("m", "masculino"), ("f", "feminino")] { for l in 0..LOOKS.len() { for (tp, v) in [("normal", &[][..]), ("gordo", TIPOS[4].1), ("magro", TIPOS[5].1)] {
            for (n, t, cam) in [("cima", 0.625f32, (0.35f32, 1.2f32, 0.5f32)), ("baixo", 1.875, (0.35, 1.3, 0.4)), ("cimac", 1.875, (2.8, 1.2, 0.5)), ("baixoc", 0.625, (2.8, 1.3, 0.4))] {
                f.push(Foto { nome: format!("buraco_{l}_{b}_{tp}_{n}"), arq, escolha: vec![], tempo: t, rosto: vec![], cam, por_parte: false, cel: 1, corpo: v });
            }
        } } }
        // 12. cabelos, parados e balancando
        for (b, arq) in [("m", "masculino"), ("f", "feminino")] { for v in ["curto", "repicado", "chanel", "longo", "rabo", "mistA", "mistB", "mistC", "mistD"] {
            for (n, t, cam) in [("frente", 0.0f32, (0.35f32, 1.5f32, 0.55f32)), ("costas", 0.0, (2.8, 1.5, 0.55)), ("mola_anda", 0.8, (2.4, 1.5, 0.55)), ("mola_gira_1", 1.2, (2.2, 1.5, 0.55)), ("mola_gira_2", 1.7, (2.2, 1.5, 0.55))] {
                f.push(Foto { nome: format!("cabelo_{v}_{b}_{n}"), arq, escolha: vec![], tempo: t, rosto: vec![], cam, por_parte: false, cel: 1, corpo: &[] });
            }
            f.push(Foto { nome: format!("cabelo_{v}_{b}_elfo"), arq, escolha: vec![("orelha", "elfo"), ("olho", "bravo")], tempo: 0.0, rosto: vec![], cam: (0.7, 0.75, 0.82), por_parte: false, cel: 1, corpo: &[] });
            f.push(Foto { nome: format!("cabelo_{v}_{b}_cabecao"), arq, escolha: vec![], tempo: 0.625, rosto: vec![], cam: (2.5, 1.5, 0.55), por_parte: false, cel: 1, corpo: TIPOS[4].1 });
        } }
        // 15. twintails e forca do movimento: cabelo_twintails_<corpo>_mola_<o que>_<forca>
        for (b, arq) in [("m", "masculino"), ("f", "feminino")] {
            for (n, t, cam, v) in [("frente", 0.0f32, (0.35f32, 1.7f32, 0.5f32), &[][..]), ("lado", 0.0, (1.57, 1.7, 0.5), &[]), ("costas", 0.0, (2.8, 1.7, 0.5), &[]), ("gordo", 0.625, (2.5, 1.8, 0.5), TIPOS[4].1), ("alto", 0.625, (0.35, 2.0, 0.6), TIPOS[2].1), ("perto", 0.0, (2.2, 0.8, 0.75), &[]), ("perto2", 0.0, (0.7, 0.8, 0.8), &[]), ("forte", 1.875, (0.6, 1.8, 0.5), TIPOS[3].1)] {
                f.push(Foto { nome: format!("cabelo_twintails_{b}_{n}"), arq, escolha: vec![], tempo: t, rosto: vec![], cam, por_parte: false, cel: 1, corpo: v });
            }
            for forca in [0, 50, 100, 200, 250] { for (n, t) in [("anda", 0.8f32), ("anda", 1.9), ("gira", 1.2), ("gira", 1.7)] {
                f.push(Foto { nome: format!("cabelo_twintails_{b}_mola_{n}_{}_f{forca}", (t * 1000.0) as u32), arq, escolha: vec![], tempo: t, rosto: vec![], cam: (0.5, 1.8, 0.5), por_parte: false, cel: 1, corpo: &[] });
            } }
        }
        // 10. saia balancando
        for (b, arq) in [("m", "masculino"), ("f", "feminino")] { for (tp, v) in [("normal", &[][..]), ("forte", TIPOS[3].1), ("gordo", TIPOS[4].1)] {
            for (n, t) in [("anda", 0.4f32), ("anda", 0.8), ("anda", 1.1), ("anda", 1.5), ("anda", 1.9), ("anda", 2.3), ("gira", 1.2), ("gira", 1.7), ("gira", 2.2)] {
                f.push(Foto { nome: format!("mola_1_{b}_{tp}_{n}_{}", (t * 1000.0) as u32), arq, escolha: vec![], tempo: t, rosto: vec![], cam: (0.5, 1.4, 0.45), por_parte: false, cel: 1, corpo: v });
            }
        } }
        // 8. corpo feminino
        for (n, v) in TIPOS { if n == "crianca" { continue } for (t, cam) in [(0.0f32, (0.35, 1.75, 0.55)), (0.625, (0.35, 1.75, 0.55)), (1.875, (1.3, 1.75, 0.55))] {
            f.push(Foto { nome: format!("fem_corpo_{n}_{}", (t * 1000.0) as u32), arq: "feminino", escolha: vec![], tempo: t, rosto: vec![], cam, por_parte: false, cel: 1, corpo: v });
        } }
        for (n, r) in [("parado", vec![]), ("fechado", vec![("piscar_E", 1.0), ("piscar_D", 1.0)]), ("A", vec![("boca_A", 1.0)]), ("O", vec![("boca_O", 1.0)])] { for k in [0u8, 1] {
            f.push(Foto { nome: format!("fem_rosto_{n}_{k}"), arq: "feminino", escolha: vec![], tempo: 0.0, rosto: r.clone(), cam: (0.25, 0.55, 0.8), por_parte: false, cel: k, corpo: &[] });
        } }
        for (n, e) in [("B", vec![("nariz", "bola"), ("olho", "bravo"), ("mao", "gancho"), ("pe", "casco")]), ("C", vec![("nariz", "longo_retangular"), ("olho", "amendoado"), ("boca", "aberta_O"), ("orelha", "robo"), ("mao", "bola"), ("pe", "bloco")]), ("D", vec![("olho", "amendoado"), ("boca", "sorriso"), ("orelha", "elfo"), ("mao", "grande"), ("pe", "grande")])] {
            for pp in [false, true] { f.push(Foto { nome: format!("fem_troca_{n}_{}", pp as u8), arq: "feminino", escolha: e.clone(), tempo: 0.625, rosto: vec![], cam: (0.35, 1.3, 0.5), por_parte: pp, cel: 1, corpo: &[] }); }
        }
        // 7. fichas de personagem
        for n in ficha::lista() { f.push(Foto { nome: format!("ficha_{n}"), arq: eu, escolha: vec![], tempo: 0.0, rosto: vec![], cam: (0.35, 1.75, 0.55), por_parte: false, cel: 1, corpo: &[] }); }
        // 13. expressoes e sobrancelhas: expr_<expressao>-<sobrancelha>-<corpo>-<olho>
        for (b, arq, z) in [("m", "masculino", 0.79f32), ("f", "feminino", 0.805)] {
            let mut tira = |nome: String, giro: f32, zoom: f32, o: &'static str, bo: &'static str, cel: u8| f.push(Foto { nome, arq, escolha: vec![("olho", o), ("boca", bo)], tempo: 0.0, rosto: vec![], cam: (giro, zoom, z), por_parte: false, cel, corpo: &[] });
            for n in ["neutro", "feliz", "rindo", "triste", "bravo", "furioso", "susto", "sono", "piscadela", "duvida"] {
                for (o, bo) in [("anime", "neutra"), ("redondo", "sorriso"), ("amendoado", "aberta_O"), ("bravo", "neutra")] { tira(format!("expr_{n}-normal-{b}-{o}"), 0.2, 0.55, o, bo, 1) }
                tira(format!("expr_{n}-normal-{b}-lado"), 1.0, 0.5, "anime", "neutra", 1); tira(format!("expr_{n}-grossa-{b}-sem_cel"), 0.2, 0.55, "anime", "neutra", 0);
                for x in ["fala", "pisca"] { tira(format!("expr_{n}-normal-{b}-{x}"), 0.2, 0.55, "anime", "neutra", 1) }
            }
            for s in ["normal", "fina", "grossa", "reta", "arqueada", "curtinha"] { for n in ["neutro", "bravo", "triste", "susto"] { tira(format!("expr_{n}-{s}-{b}-sobr"), 0.2, 0.55, "anime", "neutra", 1) } }
        }
        // 14. olhos: cores, incandescencia, olhar
        for (b, arq, z) in [("m", "masculino", 0.80f32), ("f", "feminino", 0.815)] { for r in ["normal", "ambar", "fogo", "gelo", "rosa", "demonio"] {
            for (n, giro, zoom, o, cel) in [("anime", 0.2f32, 0.42f32, "anime", 1u8), ("redondo", 0.2, 0.42, "redondo", 1), ("amendoado", 0.2, 0.42, "amendoado", 1), ("bravo", 0.2, 0.42, "bravo", 1), ("lado", 1.0, 0.42, "anime", 1), ("sem_cel", 0.2, 0.42, "anime", 0), ("longe", 0.35, 1.5, "anime", 1), ("esq", 0.0, 0.42, "anime", 1), ("dir", 0.0, 0.42, "bravo", 1), ("cima", 0.0, 0.42, "redondo", 1), ("baixo", 0.0, 0.42, "amendoado", 1)] {
                f.push(Foto { nome: format!("olho_{r}-{b}-{n}"), arq, escolha: vec![("olho", o)], tempo: 0.0, rosto: vec![], cam: (giro, zoom, if n == "longe" { 0.5 } else { z }), por_parte: false, cel, corpo: &[] });
            }
        } }
        // 5. shape key depois de trocar de peca
        for k in [0u8, 1] { for (o, b) in [("bravo", "sorriso"), ("redondo", "aberta_O"), ("anime", "neutra")] { for v in [0.0f32, 1.0] {
            f.push(Foto { nome: format!("troca_rosto_{k}_{o}_{}", v as u8), arq: eu, escolha: vec![("olho", o), ("boca", b)], tempo: 0.0, rosto: vec![("piscar_E", v), ("piscar_D", v), ("boca_I", v)], cam: (0.25, 0.55, 0.78), por_parte: false, cel: k, corpo: &[] });
        } } }
        if let Ok(p) = std::env::var("SO") { f.retain(|x| x.nome.starts_with(&p)); } // SO=cel: so um grupo de fotos
        Self { dir, fotos: f, i: 0, espera: 0, pedida: false, alvo: None }
    }
}
fn abre_teste(mut c: Commands, srv: Res<AssetServer>, mut graphs: ResMut<Assets<AnimationGraph>>, mut imgs: ResMut<Assets<Image>>, mut r: ResMut<Roteiro>) {
    for a in ["masculino", "feminino", "colado"] { por_boneco(&mut c, &srv, &mut graphs, a); }
    let mut im = Image::new_target_texture(700, 700, TextureFormat::Rgba8UnormSrgb, None);
    im.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let h = imgs.add(im); r.alvo = Some(h.clone());
    c.spawn((Camera3d::default(), RenderTarget::Image(h.into()), Tonemapping::None, Olhar, Transform::default()));
}
fn roda_teste(mut c: Commands, mut r: ResMut<Roteiro>, mut est: ResMut<Estado>, mut med: ResMut<Medidas>, ossos: Query<(Entity, &Name, &GlobalTransform)>, pais: Query<&ChildOf>, bonecos: Query<&Boneco>, pecas: Query<&Peca>, shots: Query<&Screenshot>, mut sair: MessageWriter<AppExit>, mut t0: Local<u32>) {
    *t0 += 1;
    if *t0 > 30000 { println!("TESTE ESTOUROU O TEMPO na foto {}", r.i); sair.write(AppExit::error()); return }
    if pecas.iter().count() < 150 { return }
    if r.i >= r.fotos.len() {
        if shots.iter().count() == 0 { println!("TESTE FIM {} fotos", r.fotos.len()); sair.write(AppExit::Success); }
        return;
    }
    let (i, nome) = (r.i, r.dir.join(format!("{}.png", r.fotos[r.i].nome)));
    let f = &r.fotos[i];
    let novo: BTreeMap<String, String> = ORDEM.iter().zip(INICIO).map(|(a, b)| (a.to_string(), f.escolha.iter().find(|x| x.0 == *a).map(|x| x.1).unwrap_or(b).to_string())).collect();
    est.escolha = novo; est.tempo_fixo = Some(f.tempo); est.por_parte = f.por_parte; est.cel = Cel { liga: f.cel > 0, contorno: if f.cel == 2 { 0.0 } else { 2.5 }, tres: f.cel == 3, ..default() }; let (giro, zoom, altura) = f.cam; est.vista = Vista { giro, zoom: zoom * 1.0064f32.sqrt(), alvo: Vec3::new(0.0, altura, 0.0), ..default() };
    if f.nome.starts_with("buraco_") { est.vista.inclina = if f.nome.contains("_cima") { 1.0 } else { -0.9 } }
    est.corta = std::env::var("SEM_CORTE").is_err();
    // fotos mola_: a animacao anda de verdade ate o instante pedido
    let mola = f.nome.starts_with("mola_") || f.nome.contains("_mola"); est.passo = mola.then_some(1.0 / 60.0); est.gira = f.nome.contains("_gira");
    if mola { est.tempo_fixo = Some((f.tempo - (70.0 - r.espera as f32).max(0.0) / 60.0).max(0.0)) }
    med.medir(f.corpo); est.pele = PELE; est.roupa = med.roupa_padrao(); est.props.clear();
    let look: &[&str] = f.nome.strip_prefix("roupa_").or(f.nome.strip_prefix("mola_")).or(f.nome.strip_prefix("buraco_")).map(|x| LOOKS[x[..1].parse::<usize>().unwrap()]).unwrap_or(&[]);
    for (b, x) in est.roupa.iter_mut() { x.0 = look.iter().find(|y| y.split_once('/').unwrap().0 == b).map(|y| y.split_once('/').unwrap().1).unwrap_or("nenhuma").into() }
    if let Some(x) = f.nome.strip_prefix("cabelo_") {
        for y in LOOKS[0] { let (b, v) = y.split_once('/').unwrap(); est.roupa.get_mut(b).unwrap().0 = v.into() }
        let n = x.split('_').next().unwrap();
        let mistura = MISTURAS.iter().find(|m| m.0 == n).map(|m| ["base", "frente", "lados", "tras"].iter().zip(m.1).map(|(p, v)| (format!("cabelo-{p}"), v.to_string())).collect());
        for (b, v) in mistura.unwrap_or_else(|| med.penteados[n].clone()) { est.roupa.get_mut(&b).unwrap().0 = v }
    }
    let da_ficha = f.nome.strip_prefix("ficha_").map(str::to_string);
    est.rosto = f.rosto.iter().map(|x| (x.0.to_string(), x.1)).collect();
    if let Some(x) = f.nome.strip_prefix("expr_") { let p: Vec<&str> = x.split('-').collect(); est.rosto = med.expressoes.prontas[p[0]].clone(); est.roupa.get_mut("sobrancelha").unwrap().0 = p[1].into(); if x.ends_with("fala") { est.rosto.insert("boca_A".into(), 1.0); } if x.ends_with("pisca") { for k in ["piscar_E", "piscar_D"] { est.rosto.insert(k.into(), 0.6); } } }
    if let Some((_, x)) = f.nome.rsplit_once("_f") && let Ok(n) = x.parse::<f32>() { est.props.insert(("cabelo".into(), "movimento".into()), propriedade::Valor::Numero(n / 100.0)); }
    if let Some(x) = f.nome.strip_prefix("olho_") { // olho_<receita>-...: propriedades e olhar
        let j: serde_json::Value = match x.split('-').next().unwrap() {
            "ambar" => serde_json::json!({"olho": {"iris_cima": "#5A2106", "iris_baixo": "#FFB020", "luz": "#FFF0A0", "aro": "#2A0E04", "pupila": "#200A04"}}),
            "fogo" => serde_json::json!({"olho": {"iris_cima": "#7A0A05", "iris_baixo": "#FF5A10", "luz": "#FFC850", "incandescencia": 1.0}}),
            "gelo" => serde_json::json!({"olho": {"iris_cima": "#0B2E7A", "iris_baixo": "#40C8FF", "luz": "#C8F6FF", "incandescencia": 0.5}}),
            "rosa" => serde_json::json!({"olho": {"iris_cima": "#5A1A7A", "iris_baixo": "#E77BEF", "luz": "#FFD0FF"}, "sobrancelha": {"borda": "#000000"}}),
            "demonio" => serde_json::json!({"olho": {"iris_cima": "#8A0000", "iris_baixo": "#FF2020", "luz": "#FF9060", "branco": "#181018", "sombra": "#0A060A", "incandescencia": 0.8}}), _ => serde_json::json!({}) };
        let mut a = vec![]; est.props = propriedade::le(&med.props, Some(&j), &mut a); assert!(a.is_empty(), "{a:?}");
        est.roupa.get_mut("sobrancelha").unwrap().0 = "normal".into(); if x.starts_with("rosa") { est.roupa.insert("sobrancelha".into(), ("grossa".into(), [0.80, 0.20, 0.86])); }
        for k in ["esq", "dir", "cima", "baixo"] { if x.ends_with(k) { est.rosto.insert(format!("olhar_{k}"), 1.0); } }
    }
    est.corpo = f.arq.into();
    if let Some(n) = da_ficha {
        let recado = ficha::carrega(&n, &mut est, &mut med);
        let igual = ficha::escreve(&est, &med) == std::fs::read_to_string(ficha::pasta().join(format!("{n}.json"))).unwrap_or_default();
        if r.espera == 0 { println!("FICHA {n} {recado:?} bevy escreve igual ao arquivo: {igual}"); }
    }
    r.espera += 1;
    let min = if i == 0 { 150 } else if est.passo.is_some() { 72 } else { 8 };
    if !r.pedida && r.espera > min && (r.fotos[i].nome.starts_with("corpo_") && r.fotos[i].arq == "masculino" || ["fem_corpo_", "mola_", "roupa_1", "cabelo_"].iter().any(|x| r.fotos[i].nome.starts_with(x))) {
        // matriz de cada osso, para comparar com o Blender
        for (e, n, g) in &ossos {
            if !(n.starts_with("mixamorig") || n.starts_with("mola_")) || !pais.iter_ancestors(e).any(|a| bonecos.get(a).is_ok_and(|b| b.0 == r.fotos[i].arq)) { continue }
            let m: Vec<String> = g.to_matrix().to_cols_array().iter().map(|x| format!("{x:.6}")).collect();
            println!("OSSO {} {n} {}", r.fotos[i].nome, m.join(" "));
        }
    }
    if !r.pedida && r.espera > min {
        c.spawn(Screenshot::image(r.alvo.clone().unwrap())).observe(save_to_disk(nome)); r.pedida = true;
    } else if r.pedida && shots.iter().count() == 0 { r.i += 1; r.espera = 0; r.pedida = false; }
}

// ---------- medir desempenho: --mede [quantos bonecos] ----------
#[derive(Resource)] struct Mede { n: usize, quadros: usize, tempos: Vec<f32>, antes: std::time::Instant }
fn abre_mede(mut c: Commands, srv: Res<AssetServer>, mut graphs: ResMut<Assets<AnimationGraph>>, mut imgs: ResMut<Assets<Image>>, m: Res<Mede>, mut est: ResMut<Estado>) {
    for _ in 0..m.n { por_boneco(&mut c, &srv, &mut graphs, CORPOS[0].0); }
    est.anda = true; est.vista.zoom = 3.0;
    let mut im = Image::new_target_texture(1280, 720, TextureFormat::Rgba8UnormSrgb, None); im.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    c.spawn((Camera3d::default(), RenderTarget::Image(imgs.add(im).into()), Tonemapping::None, Olhar, Transform::default()));
}
fn roda_mede(mut m: ResMut<Mede>, mut est: ResMut<Estado>, mut q: Query<(&Boneco, &mut Transform)>, prontos: Query<(), With<mola::Panos>>, meshes: Res<Assets<Mesh>>, ent: Query<Entity>, vis: Query<(&Mesh3d, &ViewVisibility)>, mut sair: MessageWriter<AppExit>) {
    if prontos.iter().count() < q.iter().count() || q.is_empty() { m.antes = std::time::Instant::now(); return }
    let n = m.n; let mut i = 0;
    for (b, mut t) in &mut q { if b.0 == est.corpo { t.translation = Vec3::new((i % 10) as f32 * 0.5 - 2.25, 0.0, -((i / 10) as f32) * 0.6); i += 1 } }
    let look = std::env::var("ROUPA").unwrap_or_default();
    for (b, x) in est.roupa.iter_mut() { if let Some(v) = look.split(',').find_map(|y| y.split_once('/').filter(|z| z.0 == b)) { x.0 = v.1.into() } }
    let dt = m.antes.elapsed().as_secs_f32() * 1000.0; m.antes = std::time::Instant::now(); m.quadros += 1;
    if m.quadros > 200 { m.tempos.push(dt) }
    if m.tempos.len() >= 600 {
        let mut t = m.tempos.clone(); t.sort_by(f32::total_cmp);
        let (mut tri, mut des) = (0usize, 0usize);
        for (h, v) in &vis { if v.get() { des += 1; tri += meshes.get(&h.0).and_then(|x| x.indices()).map_or(0, |x| x.len() / 3) } }
        println!("MEDE bonecos={n} quadro_ms mediana={:.2} p95={:.2} | desenhos={des} triangulos={tri} entidades={} malhas={}", t[t.len() / 2], t[t.len() * 95 / 100], ent.iter().count(), meshes.len());
        sair.write(AppExit::Success);
    }
}

// ---------- --trocas: muda de corpo varias vezes e confere se nada fica para tras ----------
fn abre_janela_sem_tela(mut c: Commands, mut imgs: ResMut<Assets<Image>>, mut est: ResMut<Estado>) {
    let im = Image::new_target_texture(400, 400, TextureFormat::Rgba8UnormSrgb, None); est.anda = true;
    c.spawn((Camera3d::default(), RenderTarget::Image(imgs.add(im).into()), Tonemapping::None, Olhar, Transform::default()));
}
fn roda_trocas(mut n: Local<(usize, usize)>, mut est: ResMut<Estado>, med: Res<Medidas>, q: Query<(&Boneco, Has<mola::Panos>)>, ent: Query<Entity>, meshes: Res<Assets<Mesh>>, mats: Res<Assets<StandardMaterial>>, toons: Res<Assets<Toon>>, cs: Res<Cores>, vis: Query<&ViewVisibility, With<Mesh3d>>, mut sair: MessageWriter<AppExit>) {
    let ok = q.iter().count() == 1 && q.iter().all(|x| x.1 && x.0.0 == est.corpo);
    if !ok { n.1 = 0; return }
    n.1 += 1; if n.1 < 60 { return }
    n.1 = 0;
    let cor = cs.0.iter().filter(|(k, _)| k.ends_with("|parte_torso")).filter_map(|(_, x)| mats.get(&x.0)).map(|m| m.base_color.to_linear().red).collect::<Vec<_>>();
    println!("TROCA {} {} entidades={} malhas={} materiais={} toons={} visiveis={} cor={cor:?}", n.0, est.corpo, ent.iter().count(), meshes.len(), mats.len(), toons.len(), vis.iter().filter(|v| v.get()).count());
    n.0 += 1; if n.0 == 12 { sair.write(AppExit::Success); return }
    let r = med.roupa_padrao(); est.roupa = r; if n.0 % 3 == 1 { est.roupa.get_mut("calca").unwrap().0 = "saia".into() }
    est.pele = [0.1 + 0.05 * n.0 as f32, 0.4, 0.3]; est.corpo = if est.corpo == "masculino" { "feminino".into() } else { "masculino".into() };
}
