//! Teste do personagem modular do frand2 no Bevy.
//!   cargo run --offline                  janela com painel
//!   cargo run --offline -- --peca X     abre mostrando so uma peca (mao/padrao, chapeu/palha, corpo...). Com |feminino no fim, nesse corpo
//!   cargo run --offline -- --juntas      ignora as pecas em arquivo proprio: tudo vem do .glb do corpo (para comparar; vale junto com as outras opcoes)
//!   cargo run --offline -- --teste DIR   sem janela: tira as fotos de conferencia em DIR e sai
mod avulsas; mod camera;
mod cel; mod corpo;
mod expressao;
mod ficha; mod fundo; mod importa; mod pacote; mod visual;
mod medidas; mod mola; mod painel; mod partes; mod recorte; mod ver;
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
use partes::{Pinta, Valor};
use recorte::Parte;
use avulsas::{Avulsa, Avulsas, Completo, Ossos};
use std::{collections::BTreeMap, path::PathBuf, time::Duration};

/// Corpos que existem: nome e tabela de controles. A malha e <nome>.glb; tudo sai do Blender (exportar_glb.py).
const CORPOS: [(&str, &str); 2] = [("masculino", include_str!("../assets/masculino.json")), ("feminino", include_str!("../assets/feminino.json"))];
const PELE: [f32; 3] = [0.90, 0.50, 0.32];

#[derive(Clone, PartialEq)]
struct Cel { liga: bool, contorno: f32, corte: f32, maciez: f32, tres: bool, borda: f32, propria: bool, forca: f32, sombra: [f32; 3], linha_propria: bool, linha_clara: f32, linha: [f32; 3] } // propria: a sombra sai da cor de cada peca; sombra: a cor unica, quando nao
impl Default for Cel { fn default() -> Self { Self { liga: true, contorno: 2.5, corte: 0.52, maciez: 0.01, tres: false, borda: 0.35, propria: true, forca: 1.0, sombra: [0.72, 0.42, 0.45], linha_propria: true, linha_clara: 0.22, linha: [0.020, 0.006, 0.008] } } }

#[derive(Resource)]
struct Estado {
    partes: partes::Usos, // o que cada encaixe usa: peca, cores e numeros
    anda: bool, piscar: bool, falar: bool, por_parte: bool,
    corpo: String, // qual corpo aparece
    pele: [f32; 3],
    cel: Cel, fundo: fundo::Fundo,
    rosto: expressao::Cara, // o que a pessoa escolheu; piscar e falar entram por cima (expressao.rs)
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
            partes: default(),
            anda: false, piscar: true, falar: false, por_parte: false, corpo: CORPOS[0].0.into(), pele: PELE, cel: Cel::default(), fundo: default(),
            rosto: default(),
            vista: Vista::default(), nome: String::new(), recado: String::new(), tempo_fixo: None, passo: None, corta: true, mola: true, gira: false,
        }
    }
}
#[derive(Component)] struct Boneco(&'static str);
#[derive(Component)] struct Peca { slot: String, variante: String }
/// Pedaco que so aparece quando tem cor (unha, por exemplo).
#[derive(Component)] struct Opcional(String);
#[derive(Component)] struct PosParada(Transform);
#[derive(Component)] struct Toca(AnimationNodeIndex);
#[derive(Resource, Default)] struct Cores(BTreeMap<String, Tintas>, u32); // o numero sobe a cada arquivo carregado
/// O que pinta um material do arquivo: normal, cel, contorno, cor de origem e textura propria.
struct Tintas { normal: Handle<StandardMaterial>, cel: Handle<Toon>, linha: Handle<Contorno>, cor: Color, textura: Option<Handle<Image>> }
/// Os dois jeitos de pintar o mesmo pedaco.
#[derive(Component)] struct Dois(Handle<StandardMaterial>, Handle<Toon>);
#[derive(Component)] struct Linha;
/// Quantas pecas vem do .glb de cada corpo.
#[derive(Resource)] struct Juntas(usize);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let teste = args.iter().position(|a| a == "--teste").map(|i| PathBuf::from(args.get(i + 1).unwrap_or_else(|| { eprintln!("uso: --teste <pasta>"); std::process::exit(1) })));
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
            .add_plugins(EguiPlugin::default()).init_resource::<painel::Tela>().init_resource::<importa::Importa>().init_resource::<ver::Ver>().init_gizmo_group::<ver::Fios>().init_gizmo_group::<ver::Marcas>()
            .add_systems(Startup, (abre_janela, painel::abre, visual::abre, ver::prepara)).add_systems(Last, visual::guarda).add_systems(EguiPrimaryContextPass, painel::painel).add_systems(Update, (camera::mexe.before(camera), painel::fotografa, importa::acompanha, importa::escolhe, importa::ensaio, ver::ensaio.before(ver::modo), ver::modo.before(avulsas::veste).before(camera::mexe), ver::separa.after(avulsas::veste).after(recorte::recorta)))
            .add_systems(PostUpdate, ver::desenha.after(TransformSystems::Propagate));
    }
    app.add_plugins((MaterialPlugin::<Toon>::default(), MaterialPlugin::<Contorno>::default(), MaterialPlugin::<fundo::Pintura>::default()));
    let av = if args.iter().any(|a| a == "--juntas") { Avulsas::default() } else { Avulsas::ler() };
    let mut med = Medidas::ler(&CORPOS); let juntas = av.juntas(&med.cat); av.completa(&mut med.cat);
    if let Some(i) = args.iter().position(|a| a == "--peca") {
        let sai = |e: String| -> ! { eprintln!("--peca: {e}"); std::process::exit(1) }; let quem = args.get(i + 1).map_or("", |x| x); let (quem, pedido) = quem.split_once('|').map_or((quem, None), |(a, b)| (a, Some(b)));
        let mut v = ver::Ver::default(); if let Err(e) = v.abre(&med.cat, quem) { sai(e) }
        // sem dizer o corpo: o primeiro em que ela serve
        let vai = |c: &str| v.parte == ver::CORPO || av.vai(c, &v.parte, &v.peca); let nomes: Vec<&str> = CORPOS.iter().map(|c| c.0).filter(|c| vai(c)).collect();
        let Some(corpo) = (match pedido { Some(p) => nomes.iter().find(|c| **c == p), None => nomes.first() }) else { sai(format!("'{quem}' não serve no corpo '{}'. Serve em: {}", pedido.unwrap_or(""), nomes.join(", "))) };
        app.insert_resource(Estado { corpo: corpo.to_string(), ..default() });
        let mut t = painel::Tela::default(); t.aba = ver::ABA.into(); app.insert_resource(v).insert_resource(t);
    }
    app.insert_resource(Juntas(juntas)).insert_resource(av).insert_resource(med);
    app.insert_resource(ClearColor(Color::srgb(0.82, 0.84, 0.88)))
        .insert_resource(GlobalAmbientLight { brightness: 180.0, ..default() })
        .init_resource::<Estado>().init_resource::<Cores>().init_resource::<recorte::Copias>()
        .add_systems(Startup, (luz, veste_padrao, fundo::abre))
        .add_systems(Update, (avulsas::veste, recorte::recorta.after(avulsas::veste).before(aplica_pecas).before(liga_cel), aplica_pecas.after(avulsas::veste), troca_corpo, mostra_corpo.after(troca_corpo), (anima_corpo, medidas::aplica).chain(), expressao::rosto, cores, liga_cel, acorda_chaves, camera, gira_boneco, partes::clarao, fundo::pinta))
        .add_systems(PostUpdate, mola::balanca.after(TransformSystems::Propagate))
        .run();
}

fn luz(mut c: Commands) {
    // principal, de enchimento e de tras: nenhum lado fica chapado
    for (lux, de) in [(3800.0, Vec3::new(-1.5, 2.5, 3.0)), (1300.0, Vec3::new(3.0, 1.0, 1.5)), (2200.0, Vec3::new(0.8, 2.0, -3.0))] {
        c.spawn((DirectionalLight { illuminance: lux, shadow_maps_enabled: false, ..default() }, Transform::from_translation(de).looking_at(Vec3::ZERO, Vec3::Y)));
    }
}
fn veste_padrao(mut est: ResMut<Estado>, med: Res<Medidas>) { est.partes = med.cat.de_fabrica() }
fn por_boneco(c: &mut Commands, srv: &AssetServer, graphs: &mut Assets<AnimationGraph>, arq: &'static str) {
    let (g, i) = AnimationGraph::from_clip(srv.load(GltfAssetLabel::Animation(0).from_asset(format!("{arq}.glb"))));
    let g = graphs.add(g);
    c.spawn((Boneco(arq), WorldAssetRoot(srv.load(GltfAssetLabel::Scene(0).from_asset(format!("{arq}.glb")))), AnimationGraphHandle(g), Toca(i))).observe(pronto);
}
fn abre_janela(mut c: Commands) {
    c.spawn((Camera3d::default(), Projection::Perspective(PerspectiveProjection { near: 0.02, ..default() }), Tonemapping::None, Olhar, Transform::default())); // perto: para ver peca pequena
}

/// O arquivo carregou: anota pecas, posicao parada dos ossos e materiais.
fn pronto(
    ev: On<WorldInstanceReady>, mut c: Commands, filhos: Query<&Children>, nomes: Query<&Name>, tr: Query<&Transform>,
    raiz: Query<(&AnimationGraphHandle, &Toca, &Boneco)>, tocadores: Query<Entity, With<AnimationPlayer>>,
    mats: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>, mut std: ResMut<Assets<StandardMaterial>>, mut imgs: ResMut<Assets<Image>>,
    malhas: Query<(&Mesh3d, &ChildOf, Option<&SkinnedMesh>, Option<&MeshMorphWeights>)>, mut toons: ResMut<Assets<Toon>>, mut linhas: ResMut<Assets<Contorno>>,
    mut cores: ResMut<Cores>, med: Res<Medidas>, pais: Query<&ChildOf>, (av, mut soltas, ossos, mut panos): (Res<Avulsas>, Query<&mut Avulsa>, Query<&Ossos>, Query<&mut mola::Panos>),
) {
    // uma peca em arquivo proprio passa a usar os ossos do corpo; os que vieram com ela saem no fim
    let mut solta = soltas.get_mut(ev.entity).ok(); let mut sobra = vec![];
    let Ok((g, t, b)) = raiz.get(solta.as_ref().map_or(ev.entity, |a| a.dono)) else { return };
    let troca = |x: &SkinnedMesh| -> SkinnedMesh {
        let Some(o) = solta.as_ref().and_then(|a| ossos.get(a.dono).ok()) else { return x.clone() };
        SkinnedMesh { joints: x.joints.iter().map(|j| { let n = nomes.get(*j).map(|n| n.as_str()).unwrap_or(""); if n.starts_with("mola_") { return *j } o.nome.get(n).copied().unwrap_or_else(|| { eprintln!("PECA pede o osso '{n}', que o corpo nao tem"); *j }) }).collect(), ..x.clone() }
    };
    let (mut np, mut no, mut nm) = (0, 0, 0);
    for e in filhos.iter_descendants(ev.entity) {
        if tocadores.contains(e) { c.entity(e).insert((AnimationGraphHandle(g.0.clone()), Toca(t.0))); }
        if solta.is_some() && let Ok((_, _, Some(x), _)) = malhas.get(e) { c.entity(e).insert(troca(x)); }
        if let Ok((n, m)) = mats.get(e) {
            nm += 1;
            let cor = std.get(&m.0).map(|x| x.base_color).unwrap_or(Color::WHITE);
            let parte = n.0.starts_with("parte_") || n.0.starts_with("tecido_");
            let do_corpo = malhas.get(e).ok().and_then(|x| nomes.get(x.1.0).ok()).is_some_and(|x| x.as_str() == "Corpo");
            let pedaco = n.0.strip_prefix("parte_").filter(|_| do_corpo).map(str::to_string);
            if let Some(p) = &pedaco && let Ok(x) = malhas.get(e) { c.entity(e).insert(Parte::nova(p, ev.entity, &x.0.0)); }
            let chave = format!("{}|{}", b.0, n.0);
            // textura que a peca trouxe: ganha versoes menores, para nao cintilar de longe
            if parte && !cores.0.contains_key(&chave) && let Some(x) = std.get(&m.0).and_then(|s| s.base_color_texture.clone()).and_then(|t| imgs.get(&t).and_then(partes::com_menores)) && let Some(mut s) = std.get_mut(&m.0) { s.base_color_texture = Some(imgs.add(x)) }
            // peca carregada outra vez: usa a textura que ja esta pronta
            if let Some(x) = cores.0.get(&chave).filter(|x| x.normal != m.0).and_then(|x| x.textura.clone()) && let Some(mut s) = std.get_mut(&m.0) { s.base_color_texture = Some(x) }
            let textura = std.get(&m.0).and_then(|s| s.base_color_texture.clone()).filter(|_| parte);
            let toon = cores.0.entry(chave).or_insert_with(|| {
                let t = Toon { cor: cor.into(), sombra: cor.into(), luz: if parte { Vec4::new(-1.5, 2.5, 3.0, 0.0) } else { Vec4::W }, ajuste: Vec4::ZERO, brilho: Vec4::new(textura.is_some() as u8 as f32, 0.0, 0.0, 0.0), paleta: textura.clone(), sombras: None };
                let l = Contorno { cor: LinearRgba::BLACK, medida: Vec4::new(2.5, 0.006, textura.is_some() as u8 as f32, 0.0), textura: textura.clone() };
                Tintas { normal: m.0.clone(), cel: toons.add(t), linha: linhas.add(l), cor, textura: textura.clone() }
            });
            if toon.normal != m.0 { toon.normal = m.0.clone() } // corpo carregado de novo: o material do arquivo e outro
            let (toon, linha) = (toon.cel.clone(), toon.linha.clone());
            c.entity(e).insert(Dois(m.0.clone(), toon));
            let solto = n.0.contains('+').then(|| n.0.clone());
            if let Some(x) = &solto { c.entity(e).insert(Opcional(x.clone())); }
            // contorno: gemeo da pele, no mesmo no, com os mesmos ossos e shape keys
            if parte && let Ok((malha, pai, pele, chaves)) = malhas.get(e) {
                let mut g = c.spawn((Linha, malha.clone(), MeshMaterial3d(linha.clone()), NoFrustumCulling, ChildOf(pai.0), Visibility::Hidden));
                if let Some(p) = &pedaco { g.insert(Parte::nova(p, ev.entity, &malha.0)); }
                if let Some(x) = solto { g.insert(Opcional(x)); }
                if let Some(x) = pele { g.insert(troca(x)); }
                if let Some(x) = chaves { g.insert(x.clone()); }
            }
        }
        let Ok(n) = nomes.get(e) else { continue };
        if solta.is_some() { if n.as_str() == "raiz" || n.split_once("__").is_some_and(|x| solta.as_ref().is_some_and(|a| a.slot != x.0)) { sobra.push(e) } continue }
        if let Some(o) = tr.get(e).ok().and_then(|t| med.osso(if b.0 == "colado" { CORPOS[0].0 } else { b.0 }, n, t)) { c.entity(e).insert(o); }
        if n.starts_with("mixamorig") { no += 1; if let Ok(x) = tr.get(e) { c.entity(e).insert(PosParada(*x)); } }
        else if let Some((slot, var)) = n.split_once("__") {
            if mats.contains(e) || var.contains('.') { continue } // primitivas filhas
            np += 1;
            if av.tem(partes::base(slot), var) { sobra.push(e) } // esta no arquivo proprio
            c.entity(e).insert(Peca { slot: slot.to_string(), variante: var.to_string() });
        }
    }
    for e in sobra { c.entity(e).try_despawn(); } // as primitivas ja saem junto com a malha
    cores.1 += 1;
    let parado = |e: Entity, ate: Entity| std::iter::once(e).chain(pais.iter_ancestors(e).take_while(|a| *a != ate)).filter_map(|x| tr.get(x).ok()).fold(Mat4::IDENTITY, |m, t| t.to_matrix() * m);
    if let Some(a) = &mut solta {
        if let (Ok(o), Ok(mut p)) = (ossos.get(a.dono), panos.get_mut(a.dono)) {
            let mut por_nome = o.nome.clone(); por_nome.extend(filhos.iter_descendants(ev.entity).filter_map(|e| Some((nomes.get(e).ok()?.to_string(), e))).filter(|x| x.0.starts_with("mola_")));
            p.poe(ev.entity, &a.slot, &a.peca, &a.molas, &por_nome, |e| o.parado.get(&e).copied().unwrap_or_else(|| parado(e, ev.entity)));
        }
        a.passo = 1; println!("PECA {} {}/{} pedacos={nm}", b.0, a.slot, a.peca); return
    }
    // roupas que balancam
    if let Some((_, txt)) = CORPOS.iter().find(|x| x.0 == b.0) {
        let por_nome: bevy::platform::collections::HashMap<String, Entity> = filhos.iter_descendants(ev.entity).filter_map(|e| Some((nomes.get(e).ok()?.to_string(), e))).collect();
        let guardado = por_nome.values().map(|e| (*e, parado(*e, ev.entity))).collect();
        c.entity(ev.entity).insert((mola::liga(txt, &por_nome, |e| parado(e, ev.entity), |b, v| av.tem(b, v)), Ossos { nome: por_nome, parado: guardado }));
    }
    println!("PRONTO {} pecas={np} ossos={no} pedacos={nm}", b.0);
}
/// Deixa carregado so o corpo escolhido. O antigo sai quando o novo fica pronto, para a tela nao piscar.
fn troca_corpo(mut c: Commands, est: Res<Estado>, srv: Res<AssetServer>, mut graphs: ResMut<Assets<AnimationGraph>>, teste: Option<Res<Roteiro>>, q: Query<(Entity, &Boneco, Has<Completo>)>, mut cores: ResMut<Cores>, mut copias: ResMut<recorte::Copias>) {
    if teste.is_some() { return } // o teste de fotos usa todos ao mesmo tempo
    let Some((nome, _)) = CORPOS.iter().find(|x| x.0 == est.corpo) else { return };
    if !q.iter().any(|x| x.1.0 == *nome) { por_boneco(&mut c, &srv, &mut graphs, nome); return }
    if q.iter().any(|x| x.1.0 == *nome && !x.2) { return }
    for (e, b, _) in &q { if b.0 != *nome {
        c.entity(e).despawn(); recorte::limpa(&mut copias); let antigo = format!("{}|", b.0); cores.0.retain(|k, _| !k.starts_with(&antigo));
    } }
}
fn mostra_corpo(est: Res<Estado>, mut q: Query<(&Boneco, &mut Visibility, Has<Completo>)>) {
    let chegou = q.iter().any(|x| x.0.0 == est.corpo && x.2) || est.corpo == "colado";
    for (b, mut v, _) in &mut q {
        let novo = if b.0 == est.corpo || !chegou { Visibility::Inherited } else { Visibility::Hidden };
        if *v != novo { *v = novo }
    }
}
fn aplica_pecas(est: Res<Estado>, med: Res<Medidas>, av: Res<Avulsas>, mut q: Query<(&Peca, &mut Visibility)>, mut pele: Query<(&Parte, &mut Visibility), (Without<Peca>, Without<Linha>)>, mut soltos: Query<(&Opcional, &mut Visibility), (Without<Peca>, Without<Parte>, Without<Linha>)>) {
    if av.espera { return }
    let (some, fora) = (med.cat.coberto(&est.partes), med.cat.desligados(&est.partes));
    for (p, mut v) in &mut q {
        let novo = if est.partes.get(&p.slot).is_some_and(|x| x.peca == p.variante) && !some.iter().any(|x| x == partes::base(&p.slot)) { Visibility::Inherited } else { Visibility::Hidden };
        if *v != novo { *v = novo }
    }
    for (o, mut v) in &mut soltos {
        let novo = if fora.contains(&o.0) { Visibility::Hidden } else { Visibility::Inherited };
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
type Pintado = (bool, [f32; 3], usize, Cel, partes::Usos);
/// Imagens de cada paleta (cor e brilho) e o que esta pintado nelas.
type Paletas = BTreeMap<String, (Handle<Image>, Handle<Image>, Pinta)>;
fn cores(est: Res<Estado>, cs: Res<Cores>, mut mats: ResMut<Assets<StandardMaterial>>, mut toons: ResMut<Assets<Toon>>, mut linhas: ResMut<Assets<Contorno>>, med: Res<Medidas>, mut imgs: ResMut<Assets<Image>>, mut pals: Local<Paletas>, mut tab: Local<Option<(Cel, Handle<Image>)>>, mut antes: Local<Option<Pintado>>) {
    let agora = (est.por_parte, est.pele, cs.1 as usize, est.cel.clone(), est.partes.clone());
    if antes.as_ref() == Some(&agora) { return }
    *antes = Some(agora);
    let k = &est.cel;
    // a tabela de sombras so e refeita quando a regra da sombra muda, e so se ha peca com textura
    if cs.0.values().any(|x| x.textura.is_some()) && !tab.as_ref().is_some_and(|x| (x.0.propria, x.0.forca, x.0.sombra) == (k.propria, k.forca, k.sombra)) { *tab = Some((k.clone(), imgs.add(cel::tabela(k)))) }
    let pinturas = med.cat.pinturas(&est.partes, est.pele);
    for (m, p) in &pinturas { if let Pinta::Paleta(lado, c) = p {
        if pals.get(m).is_some_and(|x| x.2 == *p) { continue }
        let (a, b) = partes::paleta(*lado, c);
        pals.insert(m.clone(), (imgs.add(a), imgs.add(b), p.clone())); // imagem nova: trocar os pontos de uma que ja existe so atualiza o tamanho maior, e de longe fica a cor velha
    } }
    for (n, Tintas { normal: h, cel: t, linha, cor: orig, textura }) in &cs.0 {
        let (corpo, n) = n.split_once('|').unwrap();
        if let Some((a, b, c)) = pals.get(n).filter(|_| pinturas.contains_key(n)) {
            let brilha = c.brilha();
            if let Some(mut m) = mats.get_mut(h) { m.base_color = Color::WHITE; m.base_color_texture = Some(a.clone()); m.emissive_texture = Some(b.clone()); m.emissive = if brilha { LinearRgba::WHITE * 4.0 } else { LinearRgba::BLACK }; m.alpha_mode = AlphaMode::Opaque; }
            if let Some(mut m) = toons.get_mut(t) { m.cor = LinearRgba::WHITE; m.brilho = Vec4::new(0.0, 1.0, 0.0, 0.0); m.paleta = Some(a.clone()); }
            continue;
        }
        let cor = if let Some(x) = n.split_once('+').filter(|_| est.por_parte && pinturas.get(n) == Some(&Pinta::Cor(est.pele))).and_then(|x| cs.0.get(&format!("{corpo}|parte_{}", partes::base(x.0.trim_start_matches("tecido_"))))) { x.cor } // segue a pele
            else if let Some(Pinta::Cor(c)) = pinturas.get(n) { Color::linear_rgb(c[0], c[1], c[2]) }
            else if !n.starts_with("parte_") { continue }
            else if est.por_parte { *orig } else { Color::linear_rgb(est.pele[0], est.pele[1], est.pele[2]) };
        if let Some(mut m) = mats.get_mut(h) { m.base_color = cor; }
        if let Some(mut m) = toons.get_mut(t) {
            m.cor = cor.into(); m.sombra = cel::sombra(m.cor, k); m.sombras = tab.as_ref().filter(|_| textura.is_some()).map(|x| x.1.clone());
            m.ajuste = Vec4::new(k.corte, k.maciez, if k.tres { 3.0 } else { 2.0 }, k.borda);
        }
        if let Some(mut m) = linhas.get_mut(linha) { m.medida.x = k.contorno; let c = LinearRgba::from(cor); m.cor = if textura.is_some() && k.linha_propria { LinearRgba::rgb(c.red, c.green, c.blue) * (0.10 + k.linha_clara).powi(3) } else { cel::linha(c, k) }; m.medida.z = (textura.is_some() && k.linha_propria) as u8 as f32; }
    }
}
/// Troca o material de cada pedaco e mostra/esconde o contorno.
fn liga_cel(est: Res<Estado>, mut c: Commands, q: Query<(Entity, &Dois, Has<MeshMaterial3d<Toon>>)>, mut linhas: Query<(&mut Visibility, Option<&Parte>, Option<&Opcional>), With<Linha>>, med: Res<Medidas>) {
    for (e, d, ja) in &q {
        if est.cel.liga && !ja { c.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(d.1.clone())); }
        if !est.cel.liga && ja { c.entity(e).remove::<MeshMaterial3d<Toon>>().insert(MeshMaterial3d(d.0.clone())); }
    }
    let (some, fora, liga) = (med.cat.coberto(&est.partes), med.cat.desligados(&est.partes), est.cel.liga && est.cel.contorno > 0.05);
    for (mut v, p, o) in &mut linhas {
        let novo = if liga && !p.is_some_and(|p| p.vazio || some.contains(&p.nome)) && !o.is_some_and(|o| fora.contains(&o.0)) { Visibility::Inherited } else { Visibility::Hidden };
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
const IRIS: [(&str, &str); 8] = [("pronta", r##"{"olho": {"peca": "anime", "iris": {"imagem": "anime_azul"}}}"##), ("pronta_rosa", r##"{"olho": {"peca": "amendoado", "iris": {"imagem": "anime_azul", "tinta": "#FF9AD0"}}}"##),
    ("raios", r##"{"olho": {"peca": "anime", "iris": {"desenho": "raios", "cor_desenho": "#BFFFE8"}}}"##),
    ("gato", r##"{"olho": {"peca": "bravo", "iris": {"desenho": "raios", "cor_desenho": "#7A3A00", "cima": "#B06A10", "baixo": "#FFD040", "luz": "#FFF0A0", "aro": "#4A2000"}, "pupila": {"forma": "gato", "tamanho": 1.6}}}"##),
    ("coracao", r##"{"olho": {"peca": "redondo", "iris": {"cima": "#7A1050", "baixo": "#FF70B0", "luz": "#FFD0E8", "desenho": "brilhos"}, "pupila": {"forma": "coracao", "cor": "#D01050", "tamanho": 1.3}}}"##),
    ("estrela", r##"{"olho": {"peca": "amendoado", "iris": {"cima": "#102070", "baixo": "#4090FF", "luz": "#C0E0FF", "desenho": "aneis"}, "pupila": {"forma": "estrela", "cor": "#FFE040", "tamanho": 1.3}}}"##),
    ("espiral", r##"{"olho_E": {"peca": "anime", "iris": {"desenho": "espiral", "incandescencia": 0.5}, "pupila": {"forma": "nenhum"}}, "olho_D": {"peca": "anime", "iris": {"desenho": "petalas", "cor_desenho": "#FFB0E0"}, "pupila": {"forma": "losango"}}}"##),
    ("cruz", r##"{"olho_E": {"peca": "anime", "iris": {"desenho": "coracao", "cor_desenho": "#FF5080"}, "pupila": {"tamanho": 0.5}}, "olho_D": {"peca": "anime", "iris": {"desenho": "estrela", "cor_desenho": "#FFF0A0"}, "pupila": {"forma": "fenda"}}}"##)];
const PARES: [(&str, &str); 4] = [("olhos", r##"{"olho_E": {"peca": "bravo", "iris": {"cima": "#7A0A05", "baixo": "#FF5A10", "incandescencia": 1}}, "olho_D": {"peca": "redondo", "iris": {"cima": "#0B2E7A", "baixo": "#40C8FF"}}, "sobrancelha_E": {"peca": "grossa", "cor": "#E03020"}, "sobrancelha_D": {"peca": "fina", "cor": null}, "orelha_E": {"peca": "elfo"}, "orelha_D": {"peca": "robo", "pintura": "#9AA3AD"}}"##),
    ("maos", r##"{"mao_E": {"peca": "gancho", "pintura": "#9AA3AD"}, "mao_D": {"peca": "padrao", "unha": "#D8405F"}, "pe_E": {"peca": "casco", "pintura": "#3A2A20"}, "pe_D": {"peca": "bloco", "pintura": "#4060C0"}, "nariz": {"peca": "bola", "pintura": "#D83A2E"}, "calcado": {"peca": "nenhuma"}}"##),
    ("unhas", r##"{"mao_E": {"peca": "padrao", "unha": "#2050D0"}, "mao_D": {"peca": "grande", "unha": "#D8405F"}}"##),
    ("cabelos", r##"{"cabelo-base": {"cor": "#202028"}, "cabelo-frente": {"peca": "reta", "cor": "#E03060"}, "cabelo-lados": {"peca": "longo", "cor": "#40A0E0", "movimento": 0.5}, "cabelo-tras": {"peca": "twintails", "movimento": 2, "elastico": {"cor": "#FFE040"}}, "calca": {"peca": "saia", "movimento": 1.5}}"##)];
const SOMBRAS: [(&str, &str, &str); 6] = [("castanho", "#F3BC97", r##"{}"##),
    ("loiro", "#FFE0C8", r##"{"cabelo-base": {"cor": "#F2D06B"}, "cabelo-frente": {"cor": "#F2D06B"}, "cabelo-lados": {"cor": "#F2D06B"}, "cabelo-tras": {"cor": "#F2D06B"}, "camisa": {"cor": "#FFFFFF"}, "calca": {"cor": "#3A4A7A"}}"##),
    ("preto", "#8A5A3C", r##"{"cabelo-base": {"cor": "#202028"}, "cabelo-frente": {"cor": "#202028"}, "cabelo-lados": {"cor": "#202028"}, "cabelo-tras": {"cor": "#202028"}, "camisa": {"cor": "#FFD83A"}, "calca": {"cor": "#202020"}}"##),
    ("verde", "#7CB85A", r##"{"cabelo-base": {"cor": "#E7508F"}, "cabelo-frente": {"cor": "#E7508F"}, "cabelo-lados": {"cor": "#E7508F"}, "cabelo-tras": {"cor": "#E7508F"}, "camisa": {"cor": "#8E5BD0"}, "calca": {"cor": "#C9CDD2"}}"##),
    ("azul", "#8FB8F0", r##"{"cabelo-base": {"cor": "#FFFFFF"}, "cabelo-frente": {"cor": "#FFFFFF"}, "cabelo-lados": {"cor": "#FFFFFF"}, "cabelo-tras": {"cor": "#FFFFFF"}, "camisa": {"cor": "#FF0000"}, "calca": {"cor": "#FFFF00"}}"##),
    ("escura", "#4A2A1C", r##"{"cabelo-base": {"cor": "#7A2A18"}, "cabelo-frente": {"cor": "#7A2A18"}, "cabelo-lados": {"cor": "#7A2A18"}, "cabelo-tras": {"cor": "#7A2A18"}, "camisa": {"cor": "#2FA86A"}, "calca": {"cor": "#805030"}}"##)];
#[derive(Resource)]
struct Roteiro { dir: PathBuf, fotos: Vec<Foto>, i: usize, espera: u32, pedida: bool, alvo: Option<Handle<Image>> }
impl Roteiro {
    fn novo(dir: PathBuf) -> Self {
        std::fs::create_dir_all(&dir).unwrap();
        let mut f = vec![];
        // 1. emenda: pecas separadas x colado, mesma pose, mesma camera
        for (ti, t) in [0.0f32, 0.3, 0.625, 1.3, 1.875].into_iter().enumerate() {
            for (ci, cam) in [(0.35, 1.25, 0.5), (1.9, 1.25, 0.5), (std::f32::consts::PI, 1.25, 0.5), (0.2, 0.55, 0.8)].into_iter().enumerate() {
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
        for (n, cam) in [("frente", (0.2, 1.25, 0.5)), ("lado", (1.57, 1.25, 0.5)), ("costas", (std::f32::consts::PI, 1.25, 0.5)), ("rosto", (0.25, 0.55, 0.78)), ("mao", (0.5, 0.4, 0.4)), ("longe", (0.3, 2.5, 0.5))] {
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
        // 17. bracos empurrando o cabelo: os momentos em que ele mais atravessava
        for (b, arq) in [("m", "masculino"), ("f", "feminino")] { for (v, n, t) in [("twintails", "anda", 0.65f32), ("twintails", "gira", 0.78), ("twintails", "gira", 0.9), ("longo", "anda", 0.68), ("longo", "gira", 0.68), ("longo", "gira", 0.75)] {
            for (k, giro) in [0.4f32, 1.6, 3.1, 4.7].into_iter().enumerate() {
                f.push(Foto { nome: format!("cabelo_{v}_{b}_braco{k}_mola_{n}_{}", (t * 1000.0) as u32), arq, escolha: vec![], tempo: t, rosto: vec![], cam: (giro, 1.2, 0.45), por_parte: false, cel: 1, corpo: &[] });
            }
        } }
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
            for s in std::env::var("SOBR_FOTO").unwrap_or("normal,fina,grossa,reta,arqueada,curtinha".into()).split(',') { for n in ["neutro", "bravo", "triste", "susto"] { tira(format!("expr_{n}-{s}-{b}-sobr"), 0.2, 0.55, "anime", "neutra", 1) } }
        }
        // 14. olhos: cores, incandescencia, olhar
        for (b, arq, z) in [("m", "masculino", 0.80f32), ("f", "feminino", 0.815)] { for r in ["normal", "ambar", "fogo", "gelo", "rosa", "demonio"] {
            for (n, giro, zoom, o, cel) in [("anime", 0.2f32, 0.42f32, "anime", 1u8), ("redondo", 0.2, 0.42, "redondo", 1), ("amendoado", 0.2, 0.42, "amendoado", 1), ("bravo", 0.2, 0.42, "bravo", 1), ("lado", 1.0, 0.42, "anime", 1), ("sem_cel", 0.2, 0.42, "anime", 0), ("longe", 0.35, 1.5, "anime", 1), ("esq", 0.0, 0.42, "anime", 1), ("dir", 0.0, 0.42, "bravo", 1), ("cima", 0.0, 0.42, "redondo", 1), ("baixo", 0.0, 0.42, "amendoado", 1)] {
                f.push(Foto { nome: format!("olho_{r}-{b}-{n}"), arq, escolha: vec![("olho", o)], tempo: 0.0, rosto: vec![], cam: (giro, zoom, if n == "longe" { 0.5 } else { z }), por_parte: false, cel, corpo: &[] });
            }
        } }
        // 16. lados diferentes e cores de cada peca: par_<receita>-<corpo>-<camera>
        for (b, arq, z) in [("m", "masculino", 0.80f32), ("f", "feminino", 0.815)] { for r in PARES.map(|x| x.0) { for (n, giro, zoom, alt, t, cel) in [("rosto", 0.15f32, 0.5f32, z, 0.0f32, 1u8), ("corpo", 0.35, 1.6, 0.5, 0.0, 1), ("lado", 1.3, 1.6, 0.5, 0.0, 1), ("anda", 0.35, 1.6, 0.5, 0.625, 1), ("maoE", 1.0, 0.45, 0.34, 0.0, 1), ("maoD", -1.0, 0.45, 0.34, 0.0, 1), ("sem_cel", 0.35, 1.6, 0.5, 0.0, 0)] {
            f.push(Foto { nome: format!("par_{r}-{b}-{n}"), arq, escolha: vec![], tempo: t, rosto: vec![], cam: (giro, zoom, alt), por_parte: false, cel, corpo: &[] });
        } } }
        // 17. desenho na iris e forma da pupila: iris_<receita>-<corpo>-<camera>
        for (b, arq, z) in [("m", "masculino", 0.80f32), ("f", "feminino", 0.815)] { for r in IRIS.map(|x| x.0) { for (n, giro, zoom, cel) in [("perto", 0.05f32, 0.40f32, 1u8), ("lado", 0.9, 0.35, 1), ("longe", 0.35, 1.6, 1), ("sem_cel", 0.05, 0.40, 0)] {
            f.push(Foto { nome: format!("iris_{r}-{b}-{n}"), arq, escolha: vec![], tempo: 0.0, rosto: vec![], cam: (giro, zoom, if n == "longe" { 0.5 } else { z }), por_parte: false, cel, corpo: &[] });
        } } }
        // 18. sombra da cor da peca e fundos
        for n in SOMBRAS { for k in [1u8, 3] { f.push(Foto { nome: format!("sombra_{}_{k}", n.0), arq: eu, escolha: vec![], tempo: 0.0, rosto: vec![], cam: (0.6, 1.25, 0.5), por_parte: false, cel: k, corpo: &[] }); } }
        for i in 0..fundo::prontos().len() + fundo::imagens().len() { f.push(Foto { nome: format!("fundo_{i}"), arq: eu, escolha: vec![], tempo: 0.0, rosto: vec![], cam: (0.35, 1.25, 0.5), por_parte: false, cel: 1, corpo: &[] }); }
        // 19. pecas importadas (as de exemplo): nos dois corpos, paradas, andando e com outras medidas
        for (arq, b) in [(eu, "m"), ("feminino", "f")] {
            for (n, cam) in [("frente", (0.35, 1.45, 0.52)), ("lado", (1.5, 1.45, 0.52)), ("costas", (2.7, 1.45, 0.52)), ("rosto", (0.45, 0.6, 0.85))] { for k in [0u8, 1] { f.push(Foto { nome: format!("import_{b}_{n}_{k}"), arq, escolha: vec![], tempo: 0.0, rosto: vec![], cam, por_parte: false, cel: k, corpo: &[] }); } }
            for (n, cam) in [("frente", (0.35, 1.45, 0.52)), ("costas", (2.7, 1.45, 0.52))] { f.push(Foto { nome: format!("import_{b}_anda_{n}"), arq, escolha: vec![], tempo: 0.625, rosto: vec![], cam, por_parte: false, cel: 1, corpo: &[] }); }
            for (n, t) in [("anda", 0.8f32), ("gira_1", 1.2), ("gira_2", 1.5)] { for (l, cam) in [("frente", (0.35f32, 1.45f32, 0.52f32)), ("costas", (2.6, 1.45, 0.52))] { f.push(Foto { nome: format!("import_{b}_mola_{n}_{l}"), arq, escolha: vec![], tempo: t, rosto: vec![], cam, por_parte: false, cel: 1, corpo: &[] }); } }
            for (n, c) in TIPOS { if arq == eu || n != "crianca" { f.push(Foto { nome: format!("import_{b}_tipo_{n}"), arq, escolha: vec![], tempo: 0.0, rosto: vec![], cam: (0.6, 1.7, 0.52), por_parte: false, cel: 1, corpo: c }); } }
        }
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
fn roda_teste(mut c: Commands, mut r: ResMut<Roteiro>, mut est: ResMut<Estado>, mut med: ResMut<Medidas>, ossos: Query<(Entity, &Name, &GlobalTransform)>, pais: Query<&ChildOf>, bonecos: Query<&Boneco>, pecas: Query<&Peca>, shots: Query<&Screenshot>, mut sair: MessageWriter<AppExit>, mut t0: Local<u32>, (av, soltas, juntas): (Res<Avulsas>, Query<&Avulsa>, Res<Juntas>)) {
    *t0 += 1;
    if *t0 > 30000 { println!("TESTE ESTOUROU O TEMPO na foto {}", r.i); sair.write(AppExit::error()); return }
    if pecas.iter().count() < 2 * juntas.0 { return }
    if r.i >= r.fotos.len() {
        if shots.iter().count() == 0 { println!("TESTE FIM {} fotos", r.fotos.len()); sair.write(AppExit::Success); }
        return;
    }
    let (i, nome) = (r.i, r.dir.join(format!("{}.png", r.fotos[r.i].nome)));
    let f = &r.fotos[i];
    est.tempo_fixo = Some(f.tempo); est.por_parte = f.por_parte; est.cel = Cel { liga: f.cel > 0, contorno: if f.cel == 2 { 0.0 } else { 2.5 }, tres: f.cel == 3, ..default() }; let (giro, zoom, altura) = f.cam; est.vista = Vista { giro, zoom: zoom * 1.0064f32.sqrt(), alvo: Vec3::new(0.0, altura, 0.0), ..default() };
    if f.nome.starts_with("buraco_") { est.vista.inclina = if f.nome.contains("_cima") { 1.0 } else { -0.9 } }
    est.corta = std::env::var("SEM_CORTE").is_err();
    // fotos mola_: a animacao anda de verdade ate o instante pedido
    let mola = f.nome.starts_with("mola_") || f.nome.contains("_mola"); est.passo = mola.then_some(1.0 / 60.0); est.gira = f.nome.contains("_gira");
    if mola { est.tempo_fixo = Some((f.tempo - (70.0 - r.espera as f32).max(0.0) / 60.0).max(0.0)) }
    med.medir(f.corpo); est.pele = PELE; let cat = med.cat.clone(); est.partes = cat.de_fabrica(); let est = &mut *est;
    for p in &cat.partes { if p.roupa { cat.veste(&mut est.partes, &p.base, "nenhuma") } }
    for (b, v) in &f.escolha { cat.veste(&mut est.partes, b, v) }
    let look: &[&str] = f.nome.strip_prefix("roupa_").or(f.nome.strip_prefix("mola_")).or(f.nome.strip_prefix("buraco_")).map(|x| LOOKS[x[..1].parse::<usize>().unwrap()]).unwrap_or(&[]);
    for y in look { let (b, v) = y.split_once('/').unwrap(); cat.veste(&mut est.partes, b, v) }
    if let Some(x) = f.nome.strip_prefix("cabelo_") {
        for y in LOOKS[0] { let (b, v) = y.split_once('/').unwrap(); cat.veste(&mut est.partes, b, v) }
        let n = x.split('_').next().unwrap();
        let mistura = MISTURAS.iter().find(|m| m.0 == n).map(|m| ["base", "frente", "lados", "tras"].iter().zip(m.1).map(|(p, v)| (format!("cabelo-{p}"), v.to_string())).collect());
        for (b, v) in mistura.unwrap_or_else(|| med.penteados[n].clone()) { cat.veste(&mut est.partes, &b, &v) }
    }
    let da_ficha = f.nome.strip_prefix("ficha_").map(str::to_string);
    est.rosto = f.rosto.iter().map(|x| (x.0.to_string(), x.1)).collect();
    if let Some(x) = f.nome.strip_prefix("expr_") { let p: Vec<&str> = x.split('-').collect(); est.rosto = med.expressoes.prontas[p[0]].clone(); cat.veste(&mut est.partes, "sobrancelha", p[1]); if let Ok(i) = std::env::var("IRIS_FOTO") { for s in ["olho_E", "olho_D"] { let d = cat.campos(&est.partes, s).into_iter().find(|d| d.id == "iris.imagem").cloned().unwrap(); let v = Valor::Opcao(d.opcoes.iter().position(|o| *o == i).unwrap()); est.partes.get_mut(s).unwrap().por(&d, v) } } if x.ends_with("fala") { est.rosto.insert("boca_A".into(), 1.0); } if x.ends_with("pisca") { for k in ["piscar_E", "piscar_D"] { est.rosto.insert(k.into(), 0.6); } } }
    if let Some((_, x)) = f.nome.rsplit_once("_f") && let Ok(n) = x.parse::<f32>() { for (s, u) in est.partes.iter_mut() { if s.starts_with("cabelo-") { u.valores.insert("movimento".into(), Valor::Numero(n / 100.0)); } } }
    if let Some(x) = f.nome.strip_prefix("olho_") { // olho_<receita>-...: propriedades e olhar
        let j: serde_json::Value = match x.split('-').next().unwrap() {
            "ambar" => serde_json::json!({"olho": {"iris": {"cima": "#5A2106", "baixo": "#FFB020", "luz": "#FFF0A0", "aro": "#2A0E04"}, "pupila": {"cor": "#200A04"}}}),
            "fogo" => serde_json::json!({"olho": {"iris": {"cima": "#7A0A05", "baixo": "#FF5A10", "luz": "#FFC850", "incandescencia": 1.0}}}),
            "gelo" => serde_json::json!({"olho": {"iris": {"cima": "#0B2E7A", "baixo": "#40C8FF", "luz": "#C8F6FF", "incandescencia": 0.5}}}),
            "rosa" => serde_json::json!({"olho": {"iris": {"cima": "#5A1A7A", "baixo": "#E77BEF", "luz": "#FFD0FF"}}, "sobrancelha": {"borda": "#000000"}}),
            "demonio" => serde_json::json!({"olho": {"iris": {"cima": "#8A0000", "baixo": "#FF2020", "luz": "#FF9060", "incandescencia": 0.8}, "branco": {"cor": "#181018", "sombra": "#0A060A"}}}), _ => serde_json::json!({}) };
        let mut j = j; if !j["olho"].is_object() { j["olho"] = serde_json::json!({}) } j["olho"]["peca"] = f.escolha[0].1.into();
        if j["sobrancelha"].is_object() { j["sobrancelha"]["peca"] = "grossa".into(); j["sobrancelha"]["cor"] = "#E77BEF".into() } else { j["sobrancelha"] = serde_json::json!({"peca": "normal"}) }
        for p in &cat.partes { if p.roupa && p.base != "sobrancelha" { j[&p.base] = serde_json::json!({"peca": "nenhuma"}) } }
        let mut a = vec![]; est.partes = partes::le(&cat, Some(&j), &mut a); assert!(a.is_empty(), "{a:?}");
        if x.starts_with("rosa") { for s in ["sobrancelha_E", "sobrancelha_D"] { est.partes.get_mut(s).unwrap().valores.insert("cor".into(), Valor::Cor([0.80, 0.20, 0.86])); } }
        for k in ["esq", "dir", "cima", "baixo"] { if x.ends_with(k) { est.rosto.insert(format!("olhar_{k}"), 1.0); } }
    }
    if let Some(x) = f.nome.strip_prefix("par_").or(f.nome.strip_prefix("iris_")) { let r = x.split('-').next().unwrap(); let mut a = vec![]; est.partes = partes::le(&cat, Some(&serde_json::from_str(PARES.iter().chain(&IRIS).find(|p| p.0 == r).unwrap().1).unwrap()), &mut a); assert!(a.is_empty(), "{a:?}") }
    est.cel.propria = std::env::var("SOMBRA_UNICA").is_err(); est.cel.linha_propria = std::env::var("LINHA_UNICA").is_err(); est.fundo = default();
    if f.nome.starts_with("import_") { est.partes = cat.de_fabrica(); let l = std::env::var("PECAS_FOTO").unwrap_or("chapeu/palha,oculos/redondo,costas/mochila,camisa/listrada,nariz/porco,orelha/gato".into()); for (b, v) in l.split(',').filter_map(|x| x.split_once('/')) { assert!(cat.parte(b).is_some_and(|p| p.tem(v)), "{b}/{v}"); cat.veste(&mut est.partes, b, v) } }
    if let Some(x) = f.nome.strip_prefix("sombra_") { let s = SOMBRAS.iter().find(|s| x.starts_with(s.0)).unwrap(); let c = LinearRgba::from(Srgba::hex(s.1).unwrap()); est.pele = [c.red, c.green, c.blue]; let mut a = vec![]; est.partes = partes::le(&cat, Some(&serde_json::from_str(s.2).unwrap()), &mut a); assert!(a.is_empty(), "{a:?}") }
    if let Some(i) = f.nome.strip_prefix("fundo_").and_then(|x| x.parse::<usize>().ok()) { let p = fundo::prontos(); est.partes = cat.de_fabrica(); est.fundo = if i < p.len() { p[i].1.clone() } else { fundo::Fundo { imagem: Some(fundo::imagens()[i - p.len()].clone()), ..default() } } }
    est.corpo = f.arq.into();
    if let Some(n) = da_ficha {
        let recado = ficha::carrega(&n, est, &mut med);
        let igual = ficha::escreve(est, &med) == std::fs::read_to_string(ficha::pasta().join(format!("{n}.json"))).unwrap_or_default();
        if r.espera == 0 { println!("FICHA {n} {recado:?} bevy escreve igual ao arquivo: {igual}"); }
    }
    if av.falta(&est.partes, &soltas) { r.espera = 0; return }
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
    for (b, x) in est.partes.iter_mut() { if let Some(v) = look.split(',').find_map(|y| y.split_once('/').filter(|z| z.0 == b)) { x.peca = v.1.into() } }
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
fn roda_trocas(mut n: Local<(usize, usize)>, mut est: ResMut<Estado>, med: Res<Medidas>, q: Query<(&Boneco, Has<Completo>)>, ent: Query<Entity>, meshes: Res<Assets<Mesh>>, mats: Res<Assets<StandardMaterial>>, toons: Res<Assets<Toon>>, cs: Res<Cores>, vis: Query<&ViewVisibility, With<Mesh3d>>, mut sair: MessageWriter<AppExit>) {
    let ok = q.iter().count() == 1 && q.iter().all(|x| x.1 && x.0.0 == est.corpo);
    if !ok { n.1 = 0; return }
    n.1 += 1; if n.1 < 60 { return }
    n.1 = 0;
    let cor = cs.0.iter().filter(|(k, _)| k.ends_with("|parte_torso")).filter_map(|(_, x)| mats.get(&x.normal)).map(|m| m.base_color.to_linear().red).collect::<Vec<_>>();
    println!("TROCA {} {} entidades={} malhas={} materiais={} toons={} visiveis={} cor={cor:?}", n.0, est.corpo, ent.iter().count(), meshes.len(), mats.len(), toons.len(), vis.iter().filter(|v| v.get()).count());
    n.0 += 1; if n.0 == 12 { sair.write(AppExit::Success); return }
    est.partes = med.cat.de_fabrica(); if n.0 % 3 == 1 { est.partes.get_mut("calca").unwrap().peca = "saia".into() } if n.0 % 4 > 1 { for (b, v) in [("chapeu", "palha"), ("costas", "capa"), ("camisa", "camiseta")] { est.partes.get_mut(b).unwrap().peca = v.into() } } else if n.0 % 2 == 1 { est.partes.get_mut("camisa").unwrap().peca = "regata".into() }
    est.pele = [0.1 + 0.05 * n.0 as f32, 0.4, 0.3]; est.corpo = if est.corpo == "masculino" { "feminino".into() } else { "masculino".into() };
}
