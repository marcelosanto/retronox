//! Biblioteca: listar ROMs, home, capas e seletor de pasta.

use crate::{RomSaf, RomInfo, Aba, Filtro, chave_rom, App, saf, capas_locais};
use crate::desenho::{ajustar_capa, uv_cover, cores_do_nome, desenhar_logo, desenhar_cartucho, desenhar_lupa, desenhar_estrela, tempo_relativo, gradiente_vertical};
use crate::tema::{TURQUESA, TURQUESA_ESCURO, ROSA_B, pal, texto_que_cabe, largura_texto};
use capixaba_frontend::covers::CoverCandidate;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

pub(crate) struct PastaCache {
    pub(crate) dir: PathBuf,
    pub(crate) qtd_roms: usize,
    pub(crate) entradas: Vec<(String, PathBuf)>,
}

pub(crate) struct ResultadoCapa {
    pub(crate) cand: CoverCandidate,
    pub(crate) bytes: Option<Vec<u8>>,
    pub(crate) textura: Option<egui::TextureHandle>,
}

/// Busca manual de capa (fluxo GBA Forge): automático não
/// achou, a pessoa digita o nome, vê resultados e escolhe.
pub(crate) struct BuscaCapa {
    pub(crate) rom: RomInfo,
    pub(crate) texto: String,
    pub(crate) resultados: Vec<ResultadoCapa>,
    pub(crate) buscando: bool,
    pub(crate) erro: String,
    pub(crate) rx: Option<Receiver<Result<Vec<(CoverCandidate, Option<Vec<u8>>)>, String>>>,
}

pub(crate) fn detectar_sistema_nome(nome: &str) -> &'static str {
    let lower = nome.to_ascii_lowercase();
    let base = lower
        .strip_suffix(".zip")
        .or_else(|| lower.strip_suffix(".7z"))
        .unwrap_or(&lower);
    if base.ends_with(".gba") {
        "GBA"
    } else if base.ends_with(".gbc") {
        "GBC"
    } else if base.ends_with(".gb") {
        "GB"
    } else {
        "ROM"
    }
}

pub(crate) fn listar_roms(dir: &Path) -> Vec<RomInfo> {
    let mut out = Vec::new();
    let mut pilha = vec![dir.to_path_buf()];
    while let Some(d) = pilha.pop() {
        let Ok(itens) = std::fs::read_dir(&d) else { continue };
        let inicio = out.len();
        let mut indice = capas_locais::Indice::default();
        for item in itens.flatten() {
            let path = item.path();
            if path.is_dir() {
                if out.len() < 2000 {
                    pilha.push(path);
                }
                continue;
            }
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "png" && item.file_type().is_ok_and(|t| t.is_file()) {
                indice.incluir(&item.file_name().to_string_lossy(), capas_locais::Fonte::Arquivo(path));
                continue;
            }
            if !matches!(ext.as_str(), "gb" | "gbc" | "gba" | "zip" | "7z") {
                continue;
            }
            let nome = capixaba_frontend::covers::clean_title(
                &path.file_name().unwrap_or_default().to_string_lossy(),
            );
            let sistema = detectar_sistema_nome(&path.file_name().unwrap_or_default().to_string_lossy());
            out.push(RomInfo {
                capa: None,
                nome: if nome.is_empty() {
                    path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
                } else {
                    nome
                },
                path,
                sistema,
                saf: None,
            });
        }
        for rom in &mut out[inicio..] {
            rom.capa = indice.buscar(&rom.path.file_name().unwrap_or_default().to_string_lossy());
        }
    }
    out.sort_by(|a, b| a.nome.to_lowercase().cmp(&b.nome.to_lowercase()));
    out
}

/// ROMs da pasta concedida pelo SAF (recursivo, via
/// ContentResolver). Erro = permissão revogada ou pasta sumiu.
pub(crate) fn listar_roms_saf(tree_uri: &str) -> Result<Vec<RomInfo>, String> {
    let itens = saf::listar(tree_uri)?;
    let capas = capas_locais::indexar_saf(tree_uri, &itens);
    let mut out = Vec::new();
    for item in itens {
        if item.eh_pasta() {
            continue;
        }
        let ext = item
            .nome
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "gb" | "gbc" | "gba" | "zip" | "7z") {
            continue;
        }
        let nome = capixaba_frontend::covers::clean_title(&item.nome);
        let sistema = detectar_sistema_nome(&item.nome);
        out.push(RomInfo {
            nome: if nome.is_empty() {
                item.nome.rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or_else(|| item.nome.clone())
            } else {
                nome
            },
            capa: capas.get(&item.parent_doc_id).and_then(|i| i.buscar(&item.nome)),
            path: PathBuf::from("saf").join(&item.nome),
            sistema,
            saf: Some(RomSaf {
                tree_uri: tree_uri.to_string(),
                doc_id: item.doc_id,
                parent_doc_id: item.parent_doc_id,
                arquivo: item.nome,
            }),
        });
    }
    out.sort_by(|a, b| a.nome.to_lowercase().cmp(&b.nome.to_lowercase()));
    Ok(out)
}

pub(crate) fn decodificar_imagem(bytes: &[u8]) -> Option<egui::ColorImage> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().ok()?;
        let (w, h) = reader.info().size();
        if w > 4096 || h > 4096 || w * h > 4_194_304 { return None; }
        let mut buf = vec![0u8; reader.output_buffer_size()?];
        let info = reader.next_frame(&mut buf).ok()?;
        let (w, h) = (info.width as usize, info.height as usize);
        let px = &buf[..info.buffer_size()];
        let pixels: Vec<Color32> = match info.color_type {
            png::ColorType::Rgba => px
                .chunks_exact(4)
                .map(|c| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
                .collect(),
            png::ColorType::Rgb => px
                .chunks_exact(3)
                .map(|c| Color32::from_rgb(c[0], c[1], c[2]))
                .collect(),
            png::ColorType::GrayscaleAlpha => px
                .chunks_exact(2)
                .map(|c| Color32::from_rgba_unmultiplied(c[0], c[0], c[0], c[1]))
                .collect(),
            png::ColorType::Grayscale => px
                .iter()
                .map(|&g| Color32::from_rgb(g, g, g))
                .collect(),
            _ => return None,
        };
        if pixels.len() != w * h {
            return None;
        }
        return Some(egui::ColorImage::new([w, h], pixels));
    }
    if bytes.starts_with(&[0xFF, 0xD8]) {
        let mut dec = jpeg_decoder::Decoder::new(std::io::Cursor::new(bytes));
        let px = dec.decode().ok()?;
        let info = dec.info()?;
        let (w, h) = (info.width as usize, info.height as usize);
        let pixels: Vec<Color32> = match info.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => px
                .chunks_exact(3)
                .map(|c| Color32::from_rgb(c[0], c[1], c[2]))
                .collect(),
            jpeg_decoder::PixelFormat::L8 => {
                px.iter().map(|&g| Color32::from_rgb(g, g, g)).collect()
            }
            _ => return None,
        };
        if pixels.len() != w * h {
            return None;
        }
        return Some(egui::ColorImage::new([w, h], pixels));
    }
    None
}


impl App {
    /// Alternativa ao SAF (PC ou falha do seletor do Android):
    /// navega pelas pastas locais acessíveis. No Android o
    /// caminho principal é o seletor do sistema, botão abaixo.
    pub(crate) fn seletor_pasta(&mut self, ui: &mut egui::Ui, area: Rect) {
        let p = ui.painter().clone();
        let margem = 20.0;
        p.text(Pos2::new(area.left() + margem, area.top() + 40.0),
            Align2::LEFT_CENTER, "Pasta de jogos", FontId::proportional(26.0), pal().texto);
        p.text(Pos2::new(area.left() + margem, area.top() + 68.0),
            Align2::LEFT_CENTER,
            texto_que_cabe(&p, &self.pasta_atual.display().to_string(),
                FontId::proportional(13.0), area.width() - margem * 2.0),
            FontId::proportional(13.0), TURQUESA);
        if self.pasta_cache.as_ref().is_none_or(|c| c.dir != self.pasta_atual) {
            let qtd_roms = listar_roms(&self.pasta_atual).len();
            let mut entradas: Vec<(String, PathBuf)> = Vec::new();
            if let Some(pai) = self.pasta_atual.parent().filter(|p| p.starts_with(&self.pasta_padrao)) {
                entradas.push((".. (voltar)".to_string(), pai.to_path_buf()));
            }
            let erro = match std::fs::read_dir(&self.pasta_atual) {
                Ok(itens) => {
                    let mut pastas: Vec<(String, PathBuf)> = itens
                        .flatten()
                        .filter(|i| i.path().is_dir())
                        .map(|i| (i.file_name().to_string_lossy().into_owned(), i.path()))
                        .collect();
                    pastas.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
                    entradas.extend(pastas);
                    String::new()
                }
                Err(e) => format!(
                    "Sem acesso a esta pasta ({e}). O Android pode bloquear fora da pasta do app."
                ),
            };
            self.erro_pasta = erro;
            self.pasta_cache = Some(PastaCache {
                dir: self.pasta_atual.clone(),
                qtd_roms,
                entradas,
            });
        }
        let qtd = self.pasta_cache.as_ref().map(|c| c.qtd_roms).unwrap_or(0);
        p.text(Pos2::new(area.left() + margem, area.top() + 90.0),
            Align2::LEFT_CENTER,
            format!("{qtd} ROM(s) nesta pasta e subpastas"),
            FontId::proportional(13.0), pal().fraco);
        if !self.erro_pasta.is_empty() {
            p.text(Pos2::new(area.left() + margem, area.top() + 112.0),
                Align2::LEFT_CENTER,
                texto_que_cabe(&p, &self.erro_pasta, FontId::proportional(12.5),
                    area.width() - margem * 2.0),
                FontId::proportional(12.5), ROSA_B);
        }
        let saf_rect = Rect::from_min_size(
            Pos2::new(area.left() + margem, area.top() + 126.0),
            Vec2::new(area.width() - margem * 2.0, 44.0),
        );
        let resp_saf = ui.interact(saf_rect, egui::Id::new("seletor-android"), Sense::click());
        p.rect_filled(saf_rect, 22.0, TURQUESA);
        p.text(saf_rect.center(), Align2::CENTER_CENTER,
            "Selecionar pelo Android (Arquivos)", FontId::proportional(15.0),
            Color32::from_rgb(10, 40, 38));
        if resp_saf.clicked() {
            self.selecionar_pasta();
        }
        let atalhos = [
            ("Pasta do app", self.pasta_padrao.clone()),
        ];
        let mut navegar: Option<PathBuf> = None;
        for (i, (rotulo, destino)) in atalhos.iter().enumerate() {
            let atalho_w = ((area.width() - margem * 2.0 - 10.0) / 2.0).min(146.0);
            let r = Rect::from_min_size(
                Pos2::new(area.left() + margem + i as f32 * (atalho_w + 10.0),
                    area.top() + 182.0),
                Vec2::new(atalho_w, 34.0));
            let resp = ui.interact(r, egui::Id::new(("atalho-pasta", i)), Sense::click());
            p.rect_filled(r, 17.0, pal().superficie);
            p.text(r.center(), Align2::CENTER_CENTER, *rotulo, FontId::proportional(13.0), pal().texto);
            if resp.clicked() {
                navegar = Some(destino.clone());
            }
        }
        let topo = area.top() + 230.0;
        let rodape = area.bottom() - 76.0;
        let entradas = self
            .pasta_cache
            .as_ref()
            .map(|c| c.entradas.as_slice())
            .unwrap_or(&[]);
        ui.add_space(topo - area.top());
        egui::ScrollArea::vertical()
            .max_height(rodape - topo)
            .show(ui, |ui| {
                let (rect_total, _) = ui.allocate_exact_size(
                    Vec2::new(area.width() - margem * 2.0, entradas.len() as f32 * 48.0),
                    Sense::hover(),
                );
                let rect_total = rect_total.translate(Vec2::new(margem, 0.0));
                let p = ui.painter().clone();
                for (i, (nome, caminho)) in entradas.iter().enumerate() {
                    let r = Rect::from_min_size(
                        Pos2::new(rect_total.left(), rect_total.top() + i as f32 * 48.0),
                        Vec2::new(rect_total.width(), 42.0),
                    );
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let resp = ui.interact(r, egui::Id::new(("pasta", caminho)), Sense::click());
                    p.rect_filled(r, 12.0, if resp.is_pointer_button_down_on() {
                        pal().lavanda_clara
                    } else {
                        pal().superficie_clara
                    });
                    p.text(Pos2::new(r.left() + 16.0, r.center().y),
                        Align2::LEFT_CENTER,
                        texto_que_cabe(&p, nome, FontId::proportional(15.0),
                            r.width() - 56.0),
                        FontId::proportional(15.0), pal().texto);
                    p.text(Pos2::new(r.right() - 16.0, r.center().y),
                        Align2::RIGHT_CENTER, "›", FontId::proportional(20.0), pal().fraco);
                    if resp.clicked() {
                        navegar = Some(caminho.clone());
                    }
                }
            });
        if let Some(destino) = navegar {
            self.pasta_atual = destino;
            self.erro_pasta.clear();
        }
        let cancelar = Rect::from_min_size(
            Pos2::new(area.left() + margem, area.bottom() - 62.0), Vec2::new(120.0, 42.0));
        let usar = Rect::from_min_size(
            Pos2::new(area.right() - margem - 180.0, area.bottom() - 62.0), Vec2::new(180.0, 42.0));
        let resp_cancelar = ui.interact(cancelar, egui::Id::new("pasta-cancelar"), Sense::click());
        let resp_usar = ui.interact(usar, egui::Id::new("pasta-usar"), Sense::click());
        p.rect_filled(cancelar, 21.0, pal().superficie);
        p.text(cancelar.center(), Align2::CENTER_CENTER, "Cancelar", FontId::proportional(14.0), pal().texto);
        p.rect_filled(usar, 21.0, TURQUESA_ESCURO);
        p.text(usar.center(), Align2::CENTER_CENTER, "Usar esta pasta", FontId::proportional(15.0), Color32::WHITE);
        if resp_cancelar.clicked() {
            self.escolhendo_pasta = false;
        }
        if resp_usar.clicked() {
            if let Err(e) = self.usar_pasta_local(self.pasta_atual.clone()) {
                self.erro_pasta = e;
            }
        }
    }


    pub(crate) fn abrir_busca_capa(&mut self, rom: RomInfo) {
        self.busca_capa = Some(BuscaCapa {
            texto: rom.nome.clone(),
            rom,
            resultados: Vec::new(),
            buscando: false,
            erro: String::new(),
            rx: None,
        });
    }

    /// Screenshot/teste: busca de capa com resultados de exemplo.
    pub fn abrir_busca_capa_teste(&mut self) {
        let rom = self.roms.first().cloned().unwrap_or(RomInfo {
            capa: None,
            path: PathBuf::from("jogo.gba"),
            nome: "Jogo".into(),
            sistema: "GBA",
            saf: None,
        });
        self.abrir_busca_capa(rom);
        if let Some(b) = self.busca_capa.as_mut() {
            b.resultados = [
                "Legend of Zelda, The - The Minish Cap (USA)",
                "Legend of Zelda, The - The Minish Cap (Europe)",
                "Legend of Zelda, The - A Link to the Past (USA)",
                "Metroid Fusion (USA)",
                "Pokemon - FireRed Version (USA)",
                "Final Fantasy VI Advance (USA)",
            ]
            .iter()
            .map(|nome| ResultadoCapa {
                cand: CoverCandidate {
                    name: nome.to_string(),
                    system_dir: "Nintendo - Game Boy Advance".into(),
                    sub: "gba".into(),
                    repo: "Nintendo_-_Game_Boy_Advance".into(),
                },
                bytes: None,
                textura: None,
            })
            .collect();
        }
    }

    pub(crate) fn iniciar_busca_capa(&mut self) {
        let searcher = self.gerenciador_capas().searcher();
        let Some(busca) = self.busca_capa.as_mut() else { return };
        if busca.buscando {
            return;
        }
        busca.buscando = true;
        busca.erro.clear();
        busca.resultados.clear();
        let rom = busca.rom.path.clone();
        let texto = busca.texto.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        busca.rx = Some(rx);
        std::thread::spawn(move || {
            let candidatos = searcher.search(&rom, &texto);
            if candidatos.is_empty() {
                let _ = tx.send(Err(
                    "Nenhuma capa encontrada com esse nome. Tente o nome em inglês."
                        .to_string(),
                ));
                return;
            }
            let resultados = candidatos
                .into_iter()
                .take(12)
                .map(|cand| {
                    let bytes = searcher.fetch_candidate(&cand);
                    (cand, bytes)
                })
                .collect();
            let _ = tx.send(Ok(resultados));
        });
    }

    /// Tela "Buscar capa": campo de nome + resultados com
    /// miniatura pra escolher; escolhida salva no cache
    /// associada à ROM e nunca é apagada/sobrescrita depois.
    pub(crate) fn tela_busca_capa(&mut self, ui: &mut egui::Ui, area: Rect) {
        let mut chegou: Option<Result<Vec<(CoverCandidate, Option<Vec<u8>>)>, String>> = None;
        if let Some(busca) = self.busca_capa.as_mut() {
            if let Some(rx) = &busca.rx {
                if let Ok(msg) = rx.try_recv() {
                    chegou = Some(msg);
                }
            }
        }
        if let Some(msg) = chegou {
            if let Some(busca) = self.busca_capa.as_mut() {
                busca.buscando = false;
                busca.rx = None;
                match msg {
                    Ok(resultados) => {
                        busca.resultados = resultados
                            .into_iter()
                            .map(|(cand, bytes)| ResultadoCapa { cand, bytes, textura: None })
                            .collect();
                    }
                    Err(e) => busca.erro = e,
                }
            }
        }
        let p = ui.painter().clone();
        let margem = 20.0;
        let Some(busca) = self.busca_capa.as_mut() else { return };
        p.text(Pos2::new(area.left() + margem, area.top() + 40.0),
            Align2::LEFT_CENTER, "Buscar capa", FontId::proportional(26.0), pal().texto);
        p.text(Pos2::new(area.left() + margem, area.top() + 68.0),
            Align2::LEFT_CENTER,
            texto_que_cabe(&p, &format!("para {}", busca.rom.nome),
                FontId::proportional(14.0), area.width() - margem * 2.0),
            FontId::proportional(14.0), pal().fraco);
        let campo = Rect::from_min_size(
            Pos2::new(area.left() + margem, area.top() + 88.0),
            Vec2::new(area.width() - margem * 2.0 - 104.0, 40.0),
        );
        let mut enter = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(campo), |ui| {
            let resp = ui.add_sized(
                campo.size(),
                egui::TextEdit::singleline(&mut busca.texto)
                    .hint_text(egui::RichText::new("Nome do jogo (em inglês acha mais)")
                        .color(pal().fraco))
                    .text_color(pal().texto),
            );
            enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        });
        let botao_buscar = Rect::from_min_size(
            Pos2::new(campo.right() + 10.0, area.top() + 88.0), Vec2::new(94.0, 40.0));
        let resp_buscar = ui.interact(botao_buscar, egui::Id::new("capa-buscar"), Sense::click());
        p.rect_filled(botao_buscar, 20.0, TURQUESA_ESCURO);
        p.text(botao_buscar.center(), Align2::CENTER_CENTER,
            if busca.buscando { "Buscando…" } else { "Buscar" },
            FontId::proportional(14.0), Color32::WHITE);
        let voltar = Rect::from_min_size(
            Pos2::new(area.left() + margem, area.bottom() - 62.0), Vec2::new(110.0, 42.0));
        let resp_voltar = ui.interact(voltar, egui::Id::new("capa-voltar"), Sense::click());
        p.rect_filled(voltar, 21.0, pal().superficie);
        p.text(voltar.center(), Align2::CENTER_CENTER, "Voltar", FontId::proportional(14.0), pal().texto);
        if resp_voltar.clicked() {
            self.busca_capa = None;
            return;
        }
        if resp_buscar.clicked() || enter {
            self.iniciar_busca_capa();
            return;
        }
        if !busca.erro.is_empty() {
            p.text(Pos2::new(area.center().x, area.top() + 160.0),
                Align2::CENTER_CENTER,
                texto_que_cabe(&p, &busca.erro, FontId::proportional(13.5),
                    area.width() - margem * 2.0),
                FontId::proportional(13.5), ROSA_B);
        } else if busca.buscando {
            p.text(Pos2::new(area.center().x, area.top() + 160.0),
                Align2::CENTER_CENTER, "Procurando no catálogo…",
                FontId::proportional(14.0), pal().fraco);
        } else if busca.resultados.is_empty() {
            p.text(Pos2::new(area.center().x, area.top() + 160.0),
                Align2::CENTER_CENTER,
                "Digite o nome e toque em Buscar. Toque numa capa pra usar ela.",
                FontId::proportional(13.5), pal().fraco);
        }
        let topo = area.top() + 142.0;
        let cols = if area.width() > area.height() { 4 } else { 3 };
        let gap = 14.0;
        let largura = (area.width() - margem * 2.0 - gap * (cols as f32 - 1.0)) / cols as f32;
        let altura = largura;
        let mut escolhida: Option<usize> = None;
        ui.add_space(topo - area.top());
        egui::ScrollArea::vertical()
            .max_height(area.bottom() - 76.0 - topo)
            .show(ui, |ui| {
                let linhas = (busca.resultados.len() + cols - 1) / cols;
                let (rect_total, _) = ui.allocate_exact_size(
                    Vec2::new(area.width() - margem * 2.0, linhas as f32 * (altura + 40.0)),
                    Sense::hover(),
                );
                let rect_total = rect_total.translate(Vec2::new(margem, 0.0));
                let p = ui.painter().clone();
                for (i, resultado) in busca.resultados.iter_mut().enumerate() {
                    let x = rect_total.left() + (i % cols) as f32 * (largura + gap);
                    let y = rect_total.top() + (i / cols) as f32 * (altura + 40.0);
                    let capa = Rect::from_min_size(Pos2::new(x, y), Vec2::new(largura, altura));
                    if !ui.is_rect_visible(capa) {
                        continue;
                    }
                    if resultado.textura.is_none() {
                        if let Some(bytes) = &resultado.bytes {
                            if let Some(img) = decodificar_imagem(bytes) {
                                resultado.textura = Some(ui.ctx().load_texture(
                                    format!("busca-capa-{i}"),
                                    img,
                                    egui::TextureOptions::LINEAR,
                                ));
                            }
                        }
                    }
                    let resp = ui.interact(capa, egui::Id::new(("resultado-capa", i)), Sense::click());
                    p.rect_filled(capa.translate(Vec2::new(0.0, 5.0)), 14.0, Color32::from_black_alpha(110));
                    match &resultado.textura {
                        Some(tex) => {
                            let uv = uv_cover(tex.size_vec2(), capa.size());
                            p.image(tex.id(), capa, uv, Color32::WHITE);
                        }
                        None => {
                            let (c1, c2) = cores_do_nome(&resultado.cand.name);
                            gradiente_vertical(&p, capa, 14.0, c1, c2);
                            p.text(capa.center(), Align2::CENTER_CENTER,
                                if resultado.bytes.is_some() { "?" } else { "sem imagem" },
                                FontId::proportional(13.0), Color32::from_white_alpha(210));
                        }
                    }
                    p.rect_stroke(capa, 14.0,
                        Stroke::new(1.0_f32, Color32::from_white_alpha(40)), StrokeKind::Inside);
                    p.text(Pos2::new(capa.left() + 2.0, capa.bottom() + 11.0),
                        Align2::LEFT_CENTER,
                        texto_que_cabe(&p, &resultado.cand.name,
                            FontId::proportional(11.5), capa.width()),
                        FontId::proportional(11.5), pal().texto);
                    if resp.clicked() {
                        escolhida = Some(i);
                    }
                }
            });
        if let Some(i) = escolhida {
            let Some((rom, cand, bytes)) = self.busca_capa.as_ref().map(|busca| {
                let r = &busca.resultados[i];
                (busca.rom.clone(), r.cand.clone(), r.bytes.clone())
            }) else {
                return;
            };
            match bytes {
                Some(bytes) => {
                    let searcher = self.gerenciador_capas().searcher();
                    if searcher.save_chosen(&rom.path, &cand, &bytes) {
                        self.texturas_capa.remove(&rom.path);
                        self.capas_falhas.remove(&rom.path);
                        self.capas_sem.remove(&rom.path);
                        self.capas_pedidas.remove(&rom.path);
                        self.mensagem = format!("Capa salva para {}", rom.nome);
                        self.busca_capa = None;
                    } else if let Some(busca) = self.busca_capa.as_mut() {
                        busca.erro = "Não consegui salvar a capa escolhida.".into();
                    }
                }
                None => {
                    if let Some(busca) = self.busca_capa.as_mut() {
                        busca.erro = "Essa capa não baixou; escolha outra.".into();
                    }
                }
            }
        }
    }

    /// Home: lavanda e menta claro, premium.
    /// Vazio = cartucho ilustrado + escolher pasta (SAF);
    /// cheia = "Continuar jogando" + grade com favoritos.
    pub(crate) fn biblioteca(&mut self, ui: &mut egui::Ui, area: Rect) {
        self.locais.atualizar(ui.ctx());
        // Capas que terminaram de baixar: invalida textura/falha;
        // falha automática marca pra oferecer "Buscar capa".
        {
            let done = self.gerenciador_capas().poll();
            for (rom, ok) in done {
                self.capas_pedidas.remove(&rom);
                if ok {
                    self.texturas_capa.remove(&rom);
                    self.capas_falhas.remove(&rom);
                    self.capas_sem.remove(&rom);
                } else {
                    self.capas_sem.insert(rom);
                }
            }
        }
        // Download automático de todas as capas ao abrir a
        // biblioteca (gerenciador limita 2 por vez e deduplica).
        {
            let pendentes: Vec<PathBuf> = self
                .roms
                .iter()
                .filter(|r| !self.locais.preferir(r.capa.as_ref()))
                .map(|r| r.path.clone())
                .filter(|path| {
                    !self.capas_sem.contains(path)
                        && !self.capas_pedidas.contains(path)
                        && !self.texturas_capa.contains_key(path)
                })
                .collect();
            for path in pendentes {
                self.gerenciador_capas().request(&path);
                if self.gerenciador_capas().downloading(&path) {
                    self.capas_pedidas.insert(path);
                }
            }
        }
        let p = ui.painter().clone();
        // Fundo lavanda com manchas suaves (arte).
        gradiente_vertical(&p, area, 0.0, pal().fundo_topo, pal().fundo);
        p.circle_filled(
            Pos2::new(area.right() - 30.0, area.top() + 190.0),
            130.0,
            pal().mancha_lavanda,
        );
        p.circle_filled(
            Pos2::new(area.left() + 10.0, area.bottom() - 210.0),
            110.0,
            pal().mancha_menta,
        );
        let margem = 20.0;
        let nav_h = 64.0;
        let conteudo = Rect::from_min_max(area.min, Pos2::new(area.right(), area.bottom() - nav_h));

        desenhar_logo(&p, Pos2::new(area.left() + margem + 19.0, area.top() + 36.0), 38.0);
        let nome_x = area.left() + margem + 50.0;
        p.text(Pos2::new(nome_x, area.top() + 36.0), Align2::LEFT_CENTER,
            "Retro", FontId::proportional(21.0), pal().titulo);
        let larg = p.layout_no_wrap("Retro".into(), FontId::proportional(21.0), pal().titulo).size().x;
        p.text(Pos2::new(nome_x + larg, area.top() + 36.0), Align2::LEFT_CENTER,
            "Nox", FontId::proportional(21.0), pal().verde_texto);
        let engrenagem = Rect::from_center_size(
            Pos2::new(area.right() - margem - 20.0, area.top() + 36.0), Vec2::splat(40.0));
        let resp_eng = ui.interact(engrenagem, egui::Id::new("home-ajustes"), Sense::click());
        p.circle_filled(engrenagem.center(), 20.0, pal().card);
        p.circle_stroke(engrenagem.center(), 20.0, Stroke::new(1.0_f32, pal().lavanda_clara));
        p.text(engrenagem.center(), Align2::CENTER_CENTER, "⚙", FontId::proportional(19.0), pal().titulo);
        if resp_eng.clicked() {
            self.aba = Aba::Ajustes;
            self.busca_aberta = false;
        }
        // Busca: só a lupa no topo, perto da engrenagem. Tocando
        // abre o campinho expandindo; fechada, a home fica limpa
        // (nada de caixa grande/pílula na biblioteca).
        let mut conteudo = conteudo;
        if !self.roms.is_empty() && self.aba != Aba::Ajustes {
            let lupa = Rect::from_center_size(
                Pos2::new(area.right() - margem - 68.0, area.top() + 36.0),
                Vec2::splat(40.0));
            let resp_lupa = ui.interact(lupa, egui::Id::new("home-busca"), Sense::click());
            p.circle_filled(lupa.center(), 20.0,
                if self.busca_aberta { pal().lavanda_clara } else { pal().card });
            p.circle_stroke(lupa.center(), 20.0, Stroke::new(1.0_f32, pal().lavanda_clara));
            desenhar_lupa(&p, lupa.center(), pal().titulo);
            if !self.busca.is_empty() && !self.busca_aberta {
                p.circle_filled(lupa.center() + Vec2::new(13.0, -13.0), 5.0, pal().verde);
            }
            if resp_lupa.clicked() {
                self.busca_aberta = !self.busca_aberta;
                if self.busca_aberta {
                    ui.ctx().memory_mut(|m| {
                        m.request_focus(egui::Id::new("busca-jogo"))
                    });
                } else {
                    self.busca.clear();
                }
            }
            let t = ui.ctx().animate_value_with_time(
                egui::Id::new("busca-expande"),
                if self.busca_aberta { 1.0 } else { 0.0 },
                0.18);
            if t > 0.02 {
                conteudo = Rect::from_min_max(
                    Pos2::new(area.left(), area.top() + 58.0 * t),
                    conteudo.max);
                let largura_total = area.width() - margem * 2.0;
                let largura = 150.0 + (largura_total - 150.0) * t;
                let balao = Rect::from_min_size(
                    Pos2::new(area.right() - margem - largura, area.top() + 62.0),
                    Vec2::new(largura, 46.0));
                p.rect_filled(balao.translate(Vec2::new(0.0, 3.0)), 16.0,
                    Color32::from_black_alpha(if pal().escuro { 70 } else { 22 }));
                p.rect_filled(balao, 16.0, pal().card);
                p.rect_stroke(balao, 16.0, Stroke::new(1.0_f32, pal().divisor),
                    StrokeKind::Inside);
                desenhar_lupa(&p, Pos2::new(balao.left() + 22.0, balao.center().y),
                    pal().fraco);
                let fechar = Rect::from_min_size(
                    Pos2::new(balao.right() - 74.0, balao.center().y - 15.0),
                    Vec2::new(62.0, 30.0));
                let resp_fechar = ui.interact(fechar,
                    egui::Id::new("busca-fechar"), Sense::click());
                p.rect_filled(fechar, 15.0, pal().superficie);
                p.text(fechar.center(), Align2::CENTER_CENTER, "Fechar",
                    FontId::proportional(12.5), pal().titulo);
                let mut campo_direita = fechar.left() - 8.0;
                if !self.busca.is_empty() {
                    let limpar = Rect::from_center_size(
                        Pos2::new(campo_direita - 13.0, balao.center().y),
                        Vec2::splat(26.0));
                    let resp_limpar = ui.interact(limpar,
                        egui::Id::new("busca-limpar"), Sense::click());
                    p.circle_filled(limpar.center(), 11.0, pal().superficie);
                    p.text(limpar.center(), Align2::CENTER_CENTER, "×",
                        FontId::proportional(15.0), pal().fraco);
                    if resp_limpar.clicked() {
                        self.busca.clear();
                        ui.ctx().memory_mut(|m| {
                            m.request_focus(egui::Id::new("busca-jogo"))
                        });
                    }
                    campo_direita = limpar.left() - 4.0;
                }
                let campo = Rect::from_min_max(
                    Pos2::new(balao.left() + 40.0, balao.top() + 6.0),
                    Pos2::new(campo_direita, balao.bottom() - 6.0));
                if campo.width() > 40.0 {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(campo), |ui| {
                        ui.visuals_mut().extreme_bg_color = pal().card;
                        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                        ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
                        ui.visuals_mut().widgets.active.bg_stroke = Stroke::NONE;
                        ui.add_sized(campo.size(),
                            egui::TextEdit::singleline(&mut self.busca)
                                .id(egui::Id::new("busca-jogo"))
                                .hint_text(egui::RichText::new("Buscar jogo…")
                                    .color(pal().fraco).size(14.5))
                                .font(FontId::proportional(14.5))
                                .text_color(pal().texto)
                                .frame(false));
                    });
                }
                if resp_fechar.clicked()
                    || ui.ctx().input(|i| i.key_pressed(egui::Key::Escape))
                {
                    self.busca_aberta = false;
                    self.busca.clear();
                }
            }
        }

        if self.aba == Aba::Ajustes {
            self.tela_ajustes(ui, conteudo);
        } else if self.roms.is_empty() {
            self.home_vazia(ui, conteudo);
        } else {
            self.home_cheia(ui, conteudo);
        }

        if !self.mensagem.is_empty() {
            let largura_texto = area.width() - margem * 2.0 - 24.0;
            let galley = p.layout(self.mensagem.clone(), FontId::proportional(13.0),
                pal().perigo, largura_texto);
            let caixa = Rect::from_center_size(
                Pos2::new(area.center().x, area.bottom() - nav_h - 16.0 - galley.size().y / 2.0),
                Vec2::new(galley.size().x + 24.0, galley.size().y + 16.0),
            );
            p.rect_filled(caixa.translate(Vec2::new(0.0, 3.0)), 14.0, Color32::from_black_alpha(36));
            p.rect_filled(caixa, 14.0, pal().card);
            p.galley(Pos2::new(caixa.center().x - galley.size().x / 2.0, caixa.top() + 8.0),
                galley, pal().perigo);
        }

        let nav = Rect::from_min_max(Pos2::new(area.left(), area.bottom() - nav_h), area.max);
        p.rect_filled(nav, 0.0, pal().card);
        p.line_segment([nav.left_top(), nav.right_top()],
            Stroke::new(1.0_f32, pal().lavanda_clara));
        let abas = [(Aba::Inicio, "●", "Início"), (Aba::Biblioteca, "🎮", "Biblioteca"),
                    (Aba::Ajustes, "⚙", "Ajustes")];
        for (i, (aba, icone, rotulo)) in abas.iter().enumerate() {
            let r = Rect::from_min_size(
                Pos2::new(nav.left() + i as f32 * nav.width() / 3.0, nav.top()),
                Vec2::new(nav.width() / 3.0, nav_h),
            );
            let resp = ui.interact(r, egui::Id::new(("aba", i)), Sense::click());
            let ativo = self.aba == *aba;
            let cor = if ativo { pal().titulo } else { pal().fraco };
            if *aba == Aba::Inicio {
                // Casinha desenhada (a fonte não tem o glifo).
                let c = Pos2::new(r.center().x, r.top() + 22.0);
                p.add(egui::Shape::convex_polygon(
                    vec![c + Vec2::new(-9.0, 1.0), c + Vec2::new(0.0, -8.0), c + Vec2::new(9.0, 1.0)],
                    cor, Stroke::NONE));
                p.rect_filled(Rect::from_center_size(c + Vec2::new(0.0, 5.0), Vec2::new(13.0, 9.0)), 1.5, cor);
            } else {
                p.text(Pos2::new(r.center().x, r.top() + 22.0), Align2::CENTER_CENTER,
                    *icone, FontId::proportional(19.0), cor);
            }
            p.text(Pos2::new(r.center().x, r.top() + 45.0), Align2::CENTER_CENTER,
                *rotulo, FontId::proportional(12.5), cor);
            if resp.clicked() {
                self.aba = *aba;
            }
        }
    }

    /// Estado vazio: cartucho ilustrado + escolher pasta (SAF).
    pub(crate) fn home_vazia(&mut self, ui: &mut egui::Ui, area: Rect) {
        let p = ui.painter().clone();
        let margem = 20.0;
        let largura_texto = (area.width() - margem * 2.0).min(360.0);
        let centro_x = area.center().x;
        let topo_cartucho = area.top() + 84.0;
        desenhar_cartucho(&p, Pos2::new(centro_x, topo_cartucho + 104.0), 1.0);
        let mut y = topo_cartucho + 238.0;
        p.text(Pos2::new(centro_x, y), Align2::CENTER_CENTER,
            "Sua biblioteca", FontId::proportional(30.0), pal().titulo);
        p.text(Pos2::new(centro_x, y + 36.0), Align2::CENTER_CENTER,
            "está vazia", FontId::proportional(30.0), pal().titulo);
        y += 66.0;
        let galley = p.layout(
            "Adicione sua pasta de jogos para começar a jogar seus clássicos.".into(),
            FontId::proportional(14.5), pal().fraco, largura_texto - 30.0);
        p.galley(Pos2::new(centro_x - galley.size().x / 2.0, y), galley, pal().fraco);
        y += 52.0;
        let botao = Rect::from_center_size(Pos2::new(centro_x, y + 28.0),
            Vec2::new(largura_texto, 56.0));
        let resp = ui.interact(botao, egui::Id::new("home-escolher-pasta"), Sense::click());
        p.rect_filled(botao.translate(Vec2::new(0.0, 5.0)), 28.0,
            Color32::from_rgba_unmultiplied(62, 207, 155, 90));
        gradiente_vertical(&p, botao, 28.0,
            if resp.is_pointer_button_down_on() { pal().verde } else { pal().verde_claro },
            pal().verde_escuro);
        p.text(botao.center(), Align2::CENTER_CENTER, "Escolher pasta de jogos",
            FontId::proportional(16.5), Color32::WHITE);
        if resp.clicked() {
            self.selecionar_pasta();
        }
        y = botao.bottom() + 18.0;
        let passos = Rect::from_center_size(Pos2::new(centro_x, y + 24.0),
            Vec2::new(largura_texto, 48.0));
        p.rect_filled(passos, 16.0, pal().superficie);
        p.text(passos.center(), Align2::CENTER_CENTER,
            texto_que_cabe(&p, "1. Escolha a pasta    2. Seus jogos aparecem aqui",
                FontId::proportional(12.5), passos.width() - 24.0),
            FontId::proportional(12.5), pal().titulo);
        y = passos.bottom() + 16.0;
        let formatos = Rect::from_center_size(Pos2::new(centro_x, y + 42.0),
            Vec2::new(largura_texto, 84.0));
        p.rect_filled(formatos, 18.0, pal().superficie_menta);
        p.text(Pos2::new(formatos.left() + 18.0, formatos.top() + 20.0),
            Align2::LEFT_CENTER, "Formatos suportados", FontId::proportional(13.5), pal().titulo);
        let chip_w = ((formatos.width() - 36.0 - 32.0) / 5.0).min(54.0);
        for (i, ext) in [".gb", ".gbc", ".gba", ".zip", ".7z"].iter().enumerate() {
            let chip = Rect::from_min_size(
                Pos2::new(formatos.left() + 18.0 + i as f32 * (chip_w + 8.0),
                    formatos.top() + 38.0),
                Vec2::new(chip_w, 30.0));
            p.rect_filled(chip, 15.0, pal().card);
            p.text(chip.center(), Align2::CENTER_CENTER, *ext,
                FontId::proportional(13.0), pal().fraco);
        }
        p.text(Pos2::new(centro_x, formatos.bottom() + 22.0), Align2::CENTER_CENTER,
            texto_que_cabe(&p,
                &format!("Pasta atual: {}", self.nome_pasta_atual()),
                FontId::proportional(12.5), largura_texto),
            FontId::proportional(12.5), pal().fraco);
    }

    /// Biblioteca cheia: continuar jogando + busca/chips + grade.
    pub(crate) fn home_cheia(&mut self, ui: &mut egui::Ui, area: Rect) {
        let p = ui.painter().clone();
        let margem = 20.0;
        let paisagem = area.width() > area.height();
        let mut y = area.top() + 66.0;
        let ultimo = if self.aba == Aba::Inicio { self.ultimo_jogado() } else { None };
        if self.aba == Aba::Inicio {
            p.text(Pos2::new(area.left() + margem, y), Align2::LEFT_CENTER,
                "Olá, jogador!", FontId::proportional(14.0), pal().fraco);
            p.text(Pos2::new(area.left() + margem, y + 28.0), Align2::LEFT_CENTER,
                "Pronto para jogar?", FontId::proportional(25.0), pal().titulo);
            y += 58.0;
        }
        let mut abrir: Option<RomInfo> = None;
        if let Some((rom, ts)) = &ultimo {
            p.text(Pos2::new(area.left() + margem, y), Align2::LEFT_CENTER,
                "Continuar jogando", FontId::proportional(16.0), pal().titulo);
            y += 14.0;
            let largura = (area.width() - margem * 2.0).min(600.0);
            let compacto = largura < 360.0;
            let altura = if compacto { 96.0 } else { 118.0 };
            let card = Rect::from_min_size(Pos2::new(area.left() + margem, y),
                Vec2::new(largura, altura));
            let resp = ui.interact(card, egui::Id::new("continuar-jogando"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(&rom.nome);
            p.rect_filled(card.translate(Vec2::new(0.0, 4.0)), 18.0, Color32::from_black_alpha(32));
            gradiente_vertical(&p, card, 18.0, pal().roxo_medio, pal().roxo_fundo);

            // A capa ocupa uma caixa quadrada, independente da largura da janela.
            let caixa = Rect::from_min_size(card.min + Vec2::splat(10.0), Vec2::splat(altura - 20.0));
            if let Some(tex) = self.textura_capa(ui.ctx(), rom) {
                let imagem = ajustar_capa(caixa, tex.size_vec2());
                p.add(egui::epaint::RectShape::filled(imagem, 8.0, Color32::WHITE)
                    .with_texture(tex.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
            } else {
                let (cor, fundo) = cores_do_nome(&rom.nome);
                gradiente_vertical(&p, caixa, 10.0, cor, fundo);
                p.text(caixa.center(), Align2::CENTER_CENTER, rom.nome.chars().next().unwrap_or('?'),
                    FontId::proportional(32.0), Color32::WHITE);
            }
            let raio = if compacto { 19.0 } else { 24.0 };
            let play = Pos2::new(card.right() - raio - 16.0, card.center().y);
            p.circle_filled(play, raio, pal().menta);
            p.text(play + Vec2::new(1.5, 0.0), Align2::CENTER_CENTER, "▶",
                FontId::proportional(raio * 0.8), Color32::from_rgb(44, 34, 77));
            let x = caixa.right() + if compacto { 10.0 } else { 16.0 };
            let espaco = (play.x - raio - x - 10.0).max(1.0);
            let titulo = FontId::proportional(if compacto { 16.0 } else { 20.0 });
            p.text(Pos2::new(x, play.y - 12.0), Align2::LEFT_CENTER,
                texto_que_cabe(&p, &rom.nome, titulo.clone(), espaco), titulo, Color32::WHITE);
            let tempo = tempo_relativo(*ts);
            let detalhe = if rom.sistema == "ROM" || compacto {
                tempo
            } else {
                format!("{}  •  {tempo}", rom.sistema)
            };
            let fonte = FontId::proportional(13.0);
            p.text(Pos2::new(x, play.y + 14.0), Align2::LEFT_CENTER,
                texto_que_cabe(&p, &detalhe, fonte.clone(), espaco), fonte, pal().lavanda_texto);
            if resp.clicked() {
                abrir = Some(rom.clone());
            }
            y = card.bottom() + 24.0;
        }
        p.text(Pos2::new(area.left() + margem, y), Align2::LEFT_CENTER,
            "Minha biblioteca", FontId::proportional(16.0), pal().titulo);
        let titulo_larg = largura_texto(&p, "Minha biblioteca", FontId::proportional(16.0));
        p.text(Pos2::new(area.right() - margem, y), Align2::RIGHT_CENTER,
            texto_que_cabe(&p,
                &format!("{} jogos  •  {}", self.roms.len(), self.nome_pasta_atual()),
                FontId::proportional(12.0),
                (area.width() - margem * 2.0 - titulo_larg - 16.0).max(40.0)),
            FontId::proportional(12.0), pal().fraco);
        y += 34.0;
        // Chips Todos / Favoritos / Recentes + trocar pasta,
        // medidos na fonte e encolhendo o respiro se a tela
        // for estreita — nada estoura a largura.
        let chips = [(Filtro::Todos, "Todos"), (Filtro::Favoritos, "★ Favoritos"),
                     (Filtro::Recentes, "Recentes")];
        let fonte_chip = FontId::proportional(13.0);
        let larguras: Vec<f32> = chips.iter()
            .map(|(_, r)| largura_texto(&p, r, fonte_chip.clone()) + 26.0).collect();
        let trocar_w = largura_texto(&p, "Trocar pasta", FontId::proportional(12.5)) + 26.0;
        let disponivel = area.width() - margem * 2.0;
        let soma: f32 = larguras.iter().sum::<f32>() + trocar_w;
        let gap_chip = ((disponivel - soma) / 3.0).clamp(4.0, 10.0);
        let mut x = area.left() + margem;
        for ((filtro, rotulo), w) in chips.iter().zip(&larguras) {
            let chip = Rect::from_min_size(Pos2::new(x, y), Vec2::new(*w, 34.0));
            let resp = ui.interact(chip, egui::Id::new(("filtro", rotulo)), Sense::click());
            let ativo = self.filtro == *filtro;
            p.rect_filled(chip, 17.0, if ativo { pal().roxo_fundo } else { pal().card });
            if !ativo {
                p.rect_stroke(chip, 17.0, Stroke::new(1.0_f32, pal().lavanda_clara), StrokeKind::Inside);
            }
            p.text(chip.center(), Align2::CENTER_CENTER, *rotulo,
                fonte_chip.clone(), if ativo { Color32::WHITE } else { pal().fraco });
            if resp.clicked() {
                self.filtro = *filtro;
            }
            x += w + gap_chip;
        }
        let trocar = Rect::from_min_size(
            Pos2::new((area.right() - margem - trocar_w).max(x), y),
            Vec2::new(trocar_w, 34.0));
        let resp_trocar = ui.interact(trocar, egui::Id::new("home-trocar-pasta"), Sense::click());
        p.rect_filled(trocar, 17.0, pal().lavanda_clara);
        p.text(trocar.center(), Align2::CENTER_CENTER, "Trocar pasta",
            FontId::proportional(12.5), pal().titulo);
        if resp_trocar.clicked() {
            self.selecionar_pasta();
        }
        y += 48.0;

        let busca = self.busca.to_lowercase();
        let ordem_recentes: HashMap<String, usize> = self.recentes.iter().enumerate()
            .map(|(i, (_, c))| (c.clone(), i)).collect();
        let mut visiveis: Vec<RomInfo> = self.roms.iter()
            .filter(|r| busca.is_empty() || r.nome.to_lowercase().contains(&busca))
            .filter(|r| match self.filtro {
                Filtro::Todos => true,
                Filtro::Favoritos => self.favoritos.contains(&chave_rom(r)),
                Filtro::Recentes => ordem_recentes.contains_key(&chave_rom(r)),
            })
            .cloned()
            .collect();
        if self.filtro == Filtro::Recentes {
            visiveis.sort_by_key(|r| ordem_recentes.get(&chave_rom(r)).copied().unwrap_or(usize::MAX));
        }
        if visiveis.is_empty() {
            p.text(Pos2::new(area.center().x, y + 60.0), Align2::CENTER_CENTER,
                match self.filtro {
                    Filtro::Favoritos => "Nenhum favorito ainda — toque na estrela de um jogo.",
                    Filtro::Recentes => "Nenhum jogo jogado ainda.",
                    Filtro::Todos => "Nenhum jogo com esse nome.",
                },
                FontId::proportional(14.0), pal().fraco);
        }
        // Colunas pela largura real (card mínimo ~104px).
        let cols = (((area.width() - margem * 2.0 + 14.0) / 118.0).floor() as usize)
            .clamp(2, if paisagem { 6 } else { 4 });
        let gap = 14.0;
        let largura = (area.width() - margem * 2.0 - gap * (cols as f32 - 1.0)) / cols as f32;
        let altura_capa = largura;
        let altura_card = altura_capa + 46.0;
        let mut favoritar: Option<RomInfo> = None;
        let mut buscar_capa: Option<RomInfo> = None;
        let cursor_y = ui.cursor().min.y;
        if y > cursor_y {
            ui.add_space(y - cursor_y);
        }
        egui::ScrollArea::vertical()
            .max_height(area.bottom() - y)
            .show(ui, |ui| {
                let linhas = (visiveis.len() + cols - 1) / cols;
                let (rect_total, _) = ui.allocate_exact_size(
                    Vec2::new(area.width() - margem * 2.0, linhas as f32 * (altura_card + gap)),
                    Sense::hover());
                let rect_total = rect_total.translate(Vec2::new(margem, 0.0));
                let p = ui.painter().clone();
                for (i, rom) in visiveis.iter().enumerate() {
                    let cx = rect_total.left() + (i % cols) as f32 * (largura + gap);
                    let cy = rect_total.top() + (i / cols) as f32 * (altura_card + gap);
                    let card = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(largura, altura_card));
                    if !ui.is_rect_visible(card) {
                        continue;
                    }
                    let capa = Rect::from_min_size(card.min, Vec2::new(largura, altura_capa));
                    let resp = ui.interact(capa, egui::Id::new(("capa", &rom.path)), Sense::click());
                    let elev = if resp.is_pointer_button_down_on() { 3.0 } else { 0.0 };
                    let capa = capa.translate(Vec2::new(0.0, -elev));
                    p.rect_filled(card.translate(Vec2::new(0.0, 4.0)), 16.0, Color32::from_black_alpha(30));
                    p.rect_filled(card, 16.0, pal().card);
                    let tem_capa = self.desenhar_capa(ui, capa, rom, 16.0);
                    let selo_w = largura_texto(&p, rom.sistema, FontId::proportional(11.0)) + 16.0;
                    let selo = Rect::from_min_size(Pos2::new(capa.left() + 8.0, capa.top() + 8.0),
                        Vec2::new(selo_w, 18.0));
                    p.rect_filled(selo, 9.0, Color32::from_black_alpha(120));
                    p.text(selo.center(), Align2::CENTER_CENTER, rom.sistema,
                        FontId::proportional(11.0), Color32::WHITE);
                    let estrela_c = Pos2::new(capa.right() - 18.0, capa.top() + 18.0);
                    let estrela_rect = Rect::from_center_size(estrela_c, Vec2::splat(34.0));
                    let resp_estrela = ui.interact(estrela_rect,
                        egui::Id::new(("favorito", &rom.path)), Sense::click());
                    p.circle_filled(estrela_c, 13.0, Color32::from_white_alpha(225));
                    let favorito = self.favoritos.contains(&chave_rom(rom));
                    desenhar_estrela(&p, estrela_c, 8.0,
                        if favorito { pal().ouro } else { pal().texto_desativado });
                    if resp_estrela.clicked() {
                        favoritar = Some(rom.clone());
                    }
                    p.text(Pos2::new(card.left() + 8.0, capa.bottom() + 14.0),
                        Align2::LEFT_CENTER,
                        texto_que_cabe(&p, &rom.nome, FontId::proportional(12.5),
                            card.width() - 16.0),
                        FontId::proportional(12.5), pal().texto);
                    p.text(Pos2::new(card.left() + 8.0, capa.bottom() + 32.0),
                        Align2::LEFT_CENTER, rom.sistema,
                        FontId::proportional(11.0), pal().fraco);
                    // Sem capa: buscar pelo nome (fluxo GBA Forge)
                    let mut buscar = false;
                    if !tem_capa {
                        if self.capas_sem.contains(&rom.path) {
                            let botao = Rect::from_center_size(
                                Pos2::new(capa.center().x, capa.bottom() - 20.0),
                                Vec2::new((capa.width() - 16.0).min(104.0), 28.0));
                            let resp_botao = ui.interact(botao,
                                egui::Id::new(("buscar-capa", &rom.path)), Sense::click());
                            p.rect_filled(botao, 14.0, pal().roxo_fundo);
                            p.text(botao.center(), Align2::CENTER_CENTER, "Buscar capa",
                                FontId::proportional(13.0), Color32::WHITE);
                            buscar = resp_botao.clicked();
                        } else if self.capas_pedidas.contains(&rom.path) {
                            p.text(Pos2::new(capa.center().x, capa.bottom() - 20.0),
                                Align2::CENTER_CENTER, "baixando capa…",
                                FontId::proportional(12.0), Color32::from_white_alpha(220));
                        }
                    }
                    if buscar {
                        buscar_capa = Some(rom.clone());
                    } else if resp.clicked() && !resp_estrela.clicked() {
                        abrir = Some(rom.clone());
                    }
                }
            });
        if let Some(rom) = favoritar {
            self.alternar_favorito(&rom);
        }
        if let Some(rom) = buscar_capa {
            self.abrir_busca_capa(rom);
        } else if let Some(rom) = abrir {
            self.abrir(&rom);
        }
    }

    /// Capa da ROM (cache/download) ou placeholder em gradiente
    /// com inicial. Retorna se tem capa de verdade.
    pub(crate) fn desenhar_capa(&mut self, ui: &mut egui::Ui, capa: Rect, rom: &RomInfo, raio: f32) -> bool {
        let p = ui.painter().clone();
        let textura = self.textura_capa(ui.ctx(), rom);
        match textura {
            Some(tex) => {
                let uv = uv_cover(tex.size_vec2(), capa.size());
                p.image(tex.id(), capa, uv, Color32::WHITE);
                p.rect_stroke(capa, raio, Stroke::new(1.0_f32, Color32::from_black_alpha(24)), StrokeKind::Inside);
                true
            }
            None => {
                let (c1, c2) = cores_do_nome(&rom.nome);
                gradiente_vertical(&p, capa, raio, c1, c2);
                p.circle_filled(Pos2::new(capa.right() - 14.0, capa.top() + 30.0), 26.0,
                    Color32::from_white_alpha(36));
                p.circle_filled(Pos2::new(capa.left() + 16.0, capa.bottom() - 12.0), 18.0,
                    Color32::from_white_alpha(28));
                let inicial = rom.nome.chars().next().unwrap_or('?').to_string();
                p.text(capa.center() - Vec2::new(0.0, 8.0), Align2::CENTER_CENTER, inicial,
                    FontId::proportional(capa.width() * 0.36), Color32::from_white_alpha(225));
                p.text(Pos2::new(capa.center().x, capa.bottom() - 34.0), Align2::CENTER_CENTER,
                    texto_que_cabe(&p, &rom.nome, FontId::proportional(11.0),
                        capa.width() - 16.0),
                    FontId::proportional(11.0),
                    Color32::from_white_alpha(220));
                false
            }
        }
    }

    pub(crate) fn textura_capa(&mut self, ctx: &egui::Context, rom: &RomInfo) -> Option<egui::TextureHandle> {
        if let Some(fonte) = &rom.capa {
            if self.locais.preferir(Some(fonte)) {
                return self.locais.textura(ctx, fonte);
            }
        }
        if let Some(t) = self.texturas_capa.get(&rom.path) {
            return Some(t.clone());
        }
        if self.capas_falhas.contains(&rom.path) {
            return None;
        }
        // Sem capa local: só o cache do que já baixou/escolheu.
        let cache = self.cache_dir.join("capas");
        match capixaba_frontend::covers::cached_path(&cache, &rom.path) {
            Some(c) => {
                let img = std::fs::read(&c).ok().and_then(|b| decodificar_imagem(&b));
                match img {
                    Some(img) => {
                        self.capas_sem.remove(&rom.path);
                        let tex = ctx.load_texture(
                            format!("capa-{}", rom.path.display()),
                            img,
                            egui::TextureOptions::LINEAR,
                        );
                        self.texturas_capa.insert(rom.path.clone(), tex.clone());
                        Some(tex)
                    }
                    None => {
                        self.capas_falhas.insert(rom.path.clone());
                        None
                    }
                }
            }
            None => {
                // Download automático (sempre; ainda não
                // tentou nesta sessão).
                if !self.capas_sem.contains(&rom.path)
                    && !self.capas_pedidas.contains(&rom.path)
                {
                    self.gerenciador_capas().request(&rom.path);
                    if self.gerenciador_capas().downloading(&rom.path) {
                        self.capas_pedidas.insert(rom.path.clone());
                    }
                }
                None
            }
        }
    }
}
