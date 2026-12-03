//! Aba Importar: traz um modelo 3D de fora e veste no boneco, sem fechar o programa. Quem faz o trabalho e o Blender (blender/importar.sh).
use crate::{avulsas::{self, Avulsas}, medidas::Medidas, pacote::{self, Pacote, Regras}, partes::{Catalogo, Parte}, Estado};
use bevy::{ecs::system::NonSendMarker, prelude::*, tasks::{block_on, poll_once, IoTaskPool, Task}, window::FileDragAndDrop};
use bevy_egui::egui::{self, RichText};
use std::{io::{BufRead, BufReader}, path::{Path, PathBuf}, process::{Command, Stdio}, sync::{mpsc::{channel, Receiver}, Mutex}};

pub const TIPOS: [&str; 5] = ["glb", "gltf", "fbx", "obj", "blend"];
pub const FRAND: &str = "frand";
const COSTURADAS: [&str; 4] = ["nariz", "orelha", "mao", "pe"];
#[derive(Clone, Copy, PartialEq, Debug)] enum Balanco { Sozinho, Nao, Baixo }
#[derive(Debug, PartialEq)] enum Aviso { Passo(String), Nota(String), Erro(String), Pronto }
#[derive(Resource)]
pub struct Importa { pub arquivo: String, pub parte: String, pub titulo: String, tamanho: f32, gira: [f32; 3], move_: [f32; 3], balanco: Balanco, baixo: f32, assenta: bool, escolher: bool, janela: Option<Task<Option<PathBuf>>>, obra: Option<Obra>, pub recado: String, notas: Vec<String>, deu_erro: bool, pub pacote: Option<Pacote>, foto: Option<egui::TextureHandle>, abrir: bool }
struct Obra { slot: String, nome: String, passo: String, ouve: Mutex<Receiver<Aviso>> }
impl Default for Importa { fn default() -> Self { Self { arquivo: String::new(), parte: "chapeu".into(), titulo: String::new(), tamanho: 1.0, gira: [0.0; 3], move_: [0.0; 3], balanco: Balanco::Sozinho, baixo: 0.85, assenta: false, escolher: false, janela: None, obra: None, recado: String::new(), notas: vec![], deu_erro: false, pacote: None, foto: None, abrir: false } } }

/// Codigo da peca, tirado do nome escrito: vira nome de pasta, entao so letras simples, numeros e _.
pub fn codigo(t: &str) -> String {
    let mut r = String::new();
    for c in t.to_lowercase().chars() {
        let c = match c { 'á' | 'à' | 'â' | 'ã' | 'ä' => 'a', 'é' | 'ê' | 'è' => 'e', 'í' => 'i', 'ó' | 'ô' | 'õ' | 'ö' => 'o', 'ú' | 'ü' => 'u', 'ç' => 'c', c => c };
        if c.is_ascii_alphanumeric() { r.push(c) } else if !r.is_empty() && !r.ends_with('_') { r.push('_') }
    }
    r.truncate(30); r.trim_matches('_').to_string()
}
/// Olho e boca precisam das formas de piscar e falar.
pub fn da_para_importar(p: &Parte) -> bool { !["olho", "boca"].contains(&p.base.as_str()) }
fn le_linha(l: &str) -> Option<Aviso> {
    let (a, b) = l.split_once(' ').unwrap_or((l, "")); let b = b.trim().to_string();
    match a { "PASSO" => Some(Aviso::Passo(b.split_once(' ').map_or(b.clone(), |x| x.1.to_string()))), "AVISO" => Some(Aviso::Nota(b)), "ERRO" => Some(Aviso::Erro(b)), "PRONTO" => Some(Aviso::Pronto), _ => None }
}
impl Importa {
    fn opcoes(&self) -> Vec<String> {
        let n = |x: f32| format!("{x:.4}"); let mut r = vec!["--titulo".to_string(), self.titulo.trim().to_string()];
        if self.tamanho != 1.0 { r.extend(["--escala".into(), n(self.tamanho)]) }
        for (k, v) in [("--gira", self.gira), ("--move", self.move_)] { if v != [0.0; 3] { r.push(k.into()); r.extend(v.map(n)) } }
        if self.assenta && COSTURADAS.contains(&self.parte.as_str()) { r.push("--assenta".into()) }
        match self.balanco { _ if self.parte == "sobrancelha" => {} Balanco::Sozinho => {} Balanco::Nao => r.extend(["--balanca".into(), "nao".into()]), Balanco::Baixo => r.extend(["--balanca".into(), format!("{:.2}", self.baixo)]) }
        r
    }
    /// O que falta para poder importar.
    fn falta(&self, cat: &Catalogo) -> Option<String> {
        let p = Path::new(self.arquivo.trim()); let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        if self.arquivo.trim().is_empty() { return Some("Escolha um arquivo".into()) }
        if !TIPOS.contains(&ext.as_str()) { return Some(format!("Use um arquivo {}", TIPOS.map(|x| format!(".{x}")).join(", "))) }
        if !p.is_file() { return Some("Esse arquivo não existe".into()) }
        let c = codigo(&self.titulo); if c.is_empty() { return Some("Escreva um nome para a peça".into()) }
        if cat.parte(&self.parte).is_none_or(|p| p.tem(&c)) { return Some("Já existe uma peça com esse nome".into()) }
        None
    }
    pub fn comeca(&mut self, corpo: &str, cat: &Catalogo) {
        if self.obra.is_some() { return }
        if self.pacote.is_some() { self.abrir = true; return }
        self.notas.clear(); self.deu_erro = false; self.recado.clear();
        if let Some(x) = self.falta(cat) { self.recado = x; self.deu_erro = true; return }
        let (manda, ouve) = channel(); let nome = codigo(&self.titulo);
        let mut cmd = Command::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../blender/importar.sh"));
        cmd.args([corpo, self.arquivo.trim(), &self.parte, &nome]).args(self.opcoes()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        self.obra = Some(Obra { slot: self.parte.clone(), nome, passo: "abrindo o Blender".into(), ouve: Mutex::new(ouve) });
        std::thread::spawn(move || {
            let mut filho = match cmd.spawn() { Ok(f) => f, Err(e) => { let _ = manda.send(Aviso::Erro(format!("não consegui chamar o Blender: {e}"))); return } };
            let mut fim = false;
            for l in BufReader::new(filho.stdout.take().unwrap()).lines().map_while(Result::ok) { if let Some(a) = le_linha(&l) { fim |= matches!(a, Aviso::Erro(_) | Aviso::Pronto); let _ = manda.send(a); } }
            let _ = filho.wait(); if !fim { let _ = manda.send(Aviso::Erro("o Blender parou no meio".into())); }
        });
    }
    /// Um .frand ja diz tudo: e aberto e conferido na hora. Os outros formatos pedem que a pessoa preencha.
    fn recebe(&mut self, p: PathBuf, cat: &Catalogo, av: &Avulsas) {
        self.recado.clear(); self.notas.clear(); self.pacote = None; self.foto = None; self.deu_erro = false;
        if p.extension().is_some_and(|x| x.eq_ignore_ascii_case(FRAND)) {
            self.arquivo.clear(); self.titulo.clear();
            match std::fs::File::open(&p).map_err(|e| e.to_string()).and_then(|f| pacote::abre(f, &Regras { cat, av, ossos: &|c| pacote::ossos_de(av, c) })) { Ok(x) => { self.pacote = Some(x); self.arquivo = p.to_string_lossy().into() } Err(e) => { self.recado = format!("Não deu para abrir: {e}"); self.deu_erro = true } }
            return
        }
        if self.titulo.trim().is_empty() && let Some(n) = p.file_stem() { let mut n: Vec<char> = n.to_string_lossy().replace(['_', '-'], " ").chars().collect(); if let Some(c) = n.first_mut() { *c = c.to_ascii_uppercase() } self.titulo = n.into_iter().collect() }
        self.arquivo = p.to_string_lossy().into();
    }
    pub fn ocupado(&self) -> bool { self.obra.is_some() }
}
/// Ouve o Blender. Quando a peca fica pronta, ela entra no catalogo e ja e vestida.
pub fn acompanha(mut im: ResMut<Importa>, mut av: ResMut<Avulsas>, mut med: ResMut<Medidas>, mut est: ResMut<Estado>, mut solta: MessageReader<FileDragAndDrop>) {
    for x in solta.read() { if let FileDragAndDrop::DroppedFile { path_buf, .. } = x && im.obra.is_none() { im.recebe(path_buf.clone(), &med.cat, &av) } }
    if im.janela.is_none() && im.obra.is_none() && !im.abrir { return }
    let im = &mut *im;
    if let Some(t) = &mut im.janela && let Some(r) = block_on(poll_once(t)) { im.janela = None; if let Some(p) = r { im.recebe(p, &med.cat, &av) } }
    if std::mem::take(&mut im.abrir) && let Some(p) = im.pacote.take() {
        im.foto = None; im.arquivo.clear();
        match p.instala(&avulsas::assets().join("pecas")) { Ok(()) => chegou(im, &mut av, &mut med, &mut est, &p.slot, &p.id, &p.nome), Err(e) => { im.recado = e; im.deu_erro = true } }
    }
    let Some(o) = &mut im.obra else { return }; let novas: Vec<Aviso> = o.ouve.lock().unwrap().try_iter().collect();
    for a in novas { match a {
        Aviso::Passo(t) => if let Some(o) = &mut im.obra { o.passo = t },
        Aviso::Nota(t) => im.notas.push(t),
        Aviso::Erro(t) => { im.recado = t; im.deu_erro = true; im.obra = None }
        Aviso::Pronto => { let Some(o) = im.obra.take() else { continue };
            let t = im.titulo.trim().to_string(); chegou(im, &mut av, &mut med, &mut est, &o.slot, &o.nome, &t);
        }
    } }
}
/// Peca nova na pasta: entra no catalogo e ja e vestida.
fn chegou(im: &mut Importa, av: &mut Avulsas, med: &mut Medidas, est: &mut Estado, slot: &str, id: &str, titulo: &str) {
    *av = Avulsas::ler(); av.completa(&mut med.cat);
    if med.cat.parte(slot).is_some_and(|p| p.tem(id)) { med.cat.veste(&mut est.partes, slot, id); im.recado = format!("Pronto: {titulo}"); im.deu_erro = false; im.arquivo.clear(); im.titulo.clear() }
    else { im.recado = "a peça foi feita, mas o programa não conseguiu ler".into(); im.deu_erro = true }
}
/// A janela de escolher arquivo precisa nascer na linha principal do programa.
pub fn escolhe(_aqui: NonSendMarker, mut im: ResMut<Importa>) {
    if !im.escolher { return } im.escolher = false; if im.janela.is_some() { return }
    let j = rfd::AsyncFileDialog::new().set_title("Modelo 3D da peça").add_filter("Peça ou modelo 3D", &[&[FRAND], &TIPOS[..]].concat()).pick_file();
    im.janela = Some(IoTaskPool::get().spawn(async move { j.await.map(|f| f.path().to_path_buf()) }));
}
pub fn aba(ui: &mut egui::Ui, im: &mut Importa, est: &Estado, med: &Medidas) {
    let cinza = egui::Color32::from_gray(160); let titulo = |ui: &mut egui::Ui, t: &str| { ui.add_space(10.0); ui.label(RichText::new(t).strong().size(15.0)); ui.add_space(2.0); };
    ui.add_enabled_ui(!im.ocupado(), |ui| {
        titulo(ui, "Arquivo");
        ui.horizontal(|ui| { if ui.add_sized([130.0, 28.0], egui::Button::new("Escolher arquivo")).clicked() { im.escolher = true } ui.label(RichText::new("ou arraste para a janela").color(cinza)); });
        if !im.arquivo.is_empty() { let n = Path::new(&im.arquivo).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(); ui.label(n).on_hover_text(&im.arquivo); }
        if let Some(p) = &im.pacote { // .frand: ja vem tudo preenchido
            let foto = &mut im.foto;
            if foto.is_none() && let Some(i) = p.foto.as_ref().and_then(|d| Image::from_buffer(d, bevy::image::ImageType::Extension("png"), bevy::image::CompressedImageFormats::NONE, true, default(), bevy::asset::RenderAssetUsages::default()).ok()).and_then(|i| i.convert(bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb)) && let (t, Some(d)) = (i.size(), &i.data) { *foto = Some(ui.ctx().load_texture("foto_frand", egui::ColorImage::from_rgba_unmultiplied([t.x as usize, t.y as usize], d), default())) }
            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| { ui.horizontal(|ui| {
                if let Some(t) = foto { ui.add(egui::Image::new(&*t).fit_to_exact_size(egui::vec2(96.0, 96.0))); }
                ui.vertical(|ui| { ui.label(RichText::new(&p.nome).strong().size(16.0)); ui.label(med.cat.parte(&p.slot).map(|x| x.nome.clone()).unwrap_or_default()); ui.label(RichText::new(p.campos.join(", ")).color(cinza)); });
            }); });
            ui.add_space(12.0);
            if ui.add_sized([ui.available_width(), 32.0], egui::Button::new(RichText::new("Importar").strong())).clicked() { im.abrir = true }
            return
        }
        ui.label(RichText::new("Um .frand já vem pronto. Os outros formatos pedem o Blender instalado.").color(cinza));
        titulo(ui, "Nome");
        ui.add(egui::TextEdit::singleline(&mut im.titulo).desired_width(f32::INFINITY).char_limit(30).hint_text("Chapéu de festa"));
        titulo(ui, "Onde vai");
        let nome = |b: &str| med.cat.parte(b).map(|p| if p.aba == "Cabelo" { format!("Cabelo: {}", p.nome.to_lowercase()) } else { p.nome.clone() }).unwrap_or_default();
        egui::ComboBox::from_id_salt("importa_parte").width(ui.available_width()).selected_text(nome(&im.parte)).show_ui(ui, |ui| for p in med.cat.partes.iter().filter(|p| da_para_importar(p)) { ui.selectable_value(&mut im.parte, p.base.clone(), nome(&p.base)); });
        ui.label(RichText::new(format!("O modelo deve estar no lugar certo do corpo {}. No outro corpo ele se ajusta sozinho.", est.corpo)).color(cinza));
        if COSTURADAS.contains(&im.parte.as_str()) { ui.label(RichText::new(if im.parte == "nariz" { "A malha precisa de um buraco virado para o corpo." } else { "A malha precisa de um buraco virado para o corpo. Faça só o lado esquerdo dele." }).color(cinza)); ui.checkbox(&mut im.assenta, "Assentar a borda na pele"); ui.label(RichText::new("Ligue se a borda do modelo foi feita para outro rosto ou corpo.").color(cinza)); }
        if im.parte == "sobrancelha" { ui.label(RichText::new("Faça só o lado esquerdo dele, encostado na testa. As expressões que o modelo não tiver são feitas sozinhas.").color(cinza)); } else {
        titulo(ui, "Balanço");
        ui.horizontal(|ui| for (b, t) in [(Balanco::Sozinho, "Decide sozinho"), (Balanco::Nao, "Não balança"), (Balanco::Baixo, "Parte de baixo")] { if ui.add(egui::Button::new(t).selected(im.balanco == b)).clicked() { im.balanco = b } });
        ui.label(RichText::new(match im.balanco { Balanco::Sozinho => "Cabelo que cai e saia balançam. O resto fica duro.", Balanco::Nao => "A peça fica dura.", Balanco::Baixo => "Bom para capa: a parte de baixo fica solta." }).color(cinza));
        if im.balanco == Balanco::Baixo { ui.add(egui::Slider::new(&mut im.baixo, 0.05..=1.0).text("quanto da altura")); }
        }
        ui.add_space(8.0);
        egui::CollapsingHeader::new("Arrumar tamanho e lugar").show(ui, |ui| {
            ui.horizontal(|ui| { ui.label("Tamanho"); ui.add(egui::DragValue::new(&mut im.tamanho).speed(0.01).range(0.0001..=1000.0)); });
            let linha = |ui: &mut egui::Ui, t: &str, v: &mut [f32; 3], s: f32, f: &str| { ui.horizontal(|ui| { ui.label(t); for (x, n) in v.iter_mut().zip(["x ", "y ", "z "]) { ui.add(egui::DragValue::new(x).speed(s).prefix(n).suffix(f)); } }); };
            linha(ui, "Girar", &mut im.gira, 1.0, "°"); linha(ui, "Mover", &mut im.move_, 0.005, "");
            ui.label(RichText::new("Eixos do Blender: x = lado, y = fundo, z = altura. O boneco tem 1 de altura.").color(cinza));
            if ui.button("Voltar ao normal").clicked() { im.tamanho = 1.0; im.gira = [0.0; 3]; im.move_ = [0.0; 3] }
        });
        ui.add_space(12.0);
        if ui.add_sized([ui.available_width(), 32.0], egui::Button::new(RichText::new("Importar").strong())).clicked() { im.comeca(&est.corpo, &med.cat) }
    });
    ui.add_space(6.0);
    if let Some(o) = &im.obra { ui.horizontal(|ui| { ui.spinner(); ui.label(format!("{}...", o.passo)); }); ui.ctx().request_repaint(); }
    if !im.recado.is_empty() { ui.label(RichText::new(&im.recado).color(if im.deu_erro { egui::Color32::from_rgb(255, 130, 120) } else { egui::Color32::from_rgb(130, 220, 140) })); }
    for n in &im.notas { ui.label(RichText::new(format!("Aviso: {n}")).color(egui::Color32::from_rgb(235, 200, 110))); }
}

/// FOTO_IMPORTA="pasta|arquivo|parte|nome[|quanto balanca]": faz uma importacao de verdade pela janela, fotografa e fecha. So para conferir.
pub fn ensaio(mut n: Local<usize>, mut fim: Local<usize>, mut im: ResMut<Importa>, mut tela: ResMut<crate::painel::Tela>, est: Res<Estado>, (med, av): (Res<Medidas>, Res<Avulsas>), mut c: Commands, mut sair: MessageWriter<AppExit>) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let Ok(t) = std::env::var("FOTO_IMPORTA") else { return }; let t: Vec<&str> = t.split('|').collect(); *n += 1;
    let mut foto = |x: &str| { c.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{}/{x}.png", t[0]))); };
    if *n == 60 { tela.aba = "Importar".into(); im.recebe(PathBuf::from(t[1]), &med.cat, &av); im.parte = t[2].into(); if im.pacote.is_none() { im.titulo = t[3].into() } if let Some(x) = t.get(4).and_then(|x| x.parse().ok()) { im.balanco = Balanco::Baixo; im.baixo = x } }
    if *n == 100 { foto("1_preenchido") }
    if *n == 130 { im.comeca(&est.corpo, &med.cat) }
    if *n == 200 { foto("2_importando") }
    if *n > 131 && im.obra.is_none() && !im.abrir { *fim += 1 }
    if *fim == 90 { println!("IMPORTA {} erro={} notas={:?}", im.recado, im.deu_erro, im.notas); foto("3_pronto") }
    if *fim == 120 { tela.aba = med.cat.parte(t[2]).map(|p| p.aba.clone()).unwrap_or_default() }
    if *fim == 160 { foto("4_aba") }
    if *fim == 200 { sair.write(AppExit::Success); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn nome_vira_codigo() { for (a, b) in [("Chapéu de Festa!", "chapeu_de_festa"), ("../../x", "x"), ("  ", ""), ("Ação 2", "acao_2"), ("__a__", "a")] { assert_eq!(codigo(a), b) } assert!(codigo(&"a b".repeat(40)).len() <= 30); }
    #[test] fn linhas_do_script() { assert_eq!(le_linha("PASSO 2 ajustando aos dois corpos"), Some(Aviso::Passo("ajustando aos dois corpos".into()))); assert_eq!(le_linha("ERRO a: b"), Some(Aviso::Erro("a: b".into()))); assert_eq!(le_linha("AVISO x"), Some(Aviso::Nota("x".into()))); assert_eq!(le_linha("PRONTO chapeu/x"), Some(Aviso::Pronto)); assert_eq!(le_linha("Blender 5"), None); }
    #[test] fn confere_antes() {
        let cat = Medidas::ler(&crate::CORPOS).cat; let mut i = Importa::default(); let f = |i: &Importa| i.falta(&cat).unwrap_or_default();
        assert_eq!(f(&i), "Escolha um arquivo"); i.arquivo = "/x/a.png".into(); assert!(f(&i).starts_with("Use")); i.arquivo = "/x/a.glb".into(); assert!(f(&i).contains("não existe"));
        i.arquivo = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/masculino.glb").into(); assert!(f(&i).contains("nome")); i.titulo = "Palha".into(); assert!(f(&i).contains("Já existe")); i.titulo = "Nova".into(); assert_eq!(f(&i), "");
        assert_eq!(i.opcoes(), ["--titulo", "Nova"]); i.tamanho = 0.5; i.move_ = [0.0, -0.1, 0.0]; i.balanco = Balanco::Nao; assert_eq!(i.opcoes(), ["--titulo", "Nova", "--escala", "0.5000", "--move", "0.0000", "-0.1000", "0.0000", "--balanca", "nao"]);
    }
}
