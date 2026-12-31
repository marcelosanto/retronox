//! Painéis sobre o jogo: menu, estados, cheats, rewind e diálogos.

use crate::biblioteca::decodificar_imagem;
use crate::{PainelJogo, Confirmacao, App, caminho_miniatura, gravar_save, util};
use crate::ajustes::Ajustes;
use crate::desenho::{folha, cabecalho_folha, interruptor, chips, campo_texto, uv_cover, truncar, gradiente_vertical};
use crate::tema::{pal, texto_que_cabe, largura_texto};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::time::{Duration, Instant};

impl App {
    /// Menu do jogo (☰) em folha concepção 2: estados,
    /// cheats, ajustes, rewind, velocidade rápida e sair.
    pub(crate) fn menu_do_jogo(&mut self, ui: &mut egui::Ui, area: Rect, pausado: bool) {
        let p = ui.painter().clone();
        let card = folha(&p, area, 380.0);
        let (nome, sistema, hardcore, qtd_cheats, cheats_ligados) =
            match self.sessao.as_ref() {
                Some(s) => (
                    s.nome.clone(),
                    s.sistema,
                    s.hardcore,
                    s.cheats.len(),
                    s.cheats.iter().filter(|c| c.on).count(),
                ),
                None => (String::new(), "", false, 0, 0),
            };
        if cabecalho_folha(ui, &p, card, &truncar(&nome, 26),
            &format!("{sistema}{}", if hardcore { "  •  hardcore" } else { "" })) {
            self.painel_jogo = None;
            return;
        }
        let cfg = self.cfg();
        let margem = 18.0;
        let mut y = card.top() + 92.0;
        // Velocidade rápida + mudo, sem sair do menu.
        p.text(Pos2::new(card.left() + margem, y), Align2::LEFT_CENTER,
            "Velocidade", FontId::proportional(13.0), pal().fraco);
        let opcoes_vel = ["0,5×", "1×", "2×", "4×"];
        let valores_vel = [5u8, 10, 20, 40];
        let ativo_vel = valores_vel.iter().position(|&v| v == cfg.velocidade_x10).unwrap_or(1);
        let chips_rect = Rect::from_min_size(
            Pos2::new(card.left() + margem, y + 14.0),
            Vec2::new(card.width() - margem * 2.0 - 62.0, 38.0));
        if let Some(i) = chips(ui, &p, chips_rect, &opcoes_vel, ativo_vel, "menu-velocidade") {
            if hardcore && valores_vel[i] < 10 {
                self.avisar("Hardcore: câmera lenta bloqueada");
            } else if self.cfg_jogo.is_some() {
                if let Some(c) = self.cfg_jogo.as_mut() {
                    c.velocidade_x10 = valores_vel[i];
                }
                self.salvar_cfg_jogo();
            } else {
                self.cfg_global.velocidade_x10 = valores_vel[i];
                self.salvar_cfg_global();
            }
        }
        let mudo_rect = Rect::from_min_size(
            Pos2::new(chips_rect.right() + 10.0, y + 14.0), Vec2::new(52.0, 38.0));
        let resp_mudo = ui.interact(mudo_rect, egui::Id::new("menu-mudo"), Sense::click());
        p.rect_filled(mudo_rect, 19.0,
            if cfg.mudo { pal().rosa_suave } else { pal().lavanda_clara });
        p.text(mudo_rect.center(), Align2::CENTER_CENTER,
            if cfg.mudo { "🔇" } else { "🔊" }, FontId::proportional(16.0), pal().titulo);
        if resp_mudo.clicked() {
            if self.cfg_jogo.is_some() {
                if let Some(c) = self.cfg_jogo.as_mut() {
                    c.mudo = !c.mudo;
                }
                self.salvar_cfg_jogo();
            } else {
                self.cfg_global.mudo = !self.cfg_global.mudo;
                self.salvar_cfg_global();
            }
        }
        y += 72.0;
        p.line_segment(
            [Pos2::new(card.left() + margem, y), Pos2::new(card.right() - margem, y)],
            Stroke::new(1.0_f32, pal().lavanda_clara));
        y += 12.0;
        // Itens do menu (rolável em paisagem).
        let itens: [(&str, &str, String); 8] = [
            ("▶", if pausado { "Continuar" } else { "Pausar" }, String::new()),
            ("💾", "Savestates", format!("slot {}", cfg.slot)),
            ("★", "Cheats", if hardcore {
                "bloqueado no hardcore".into()
            } else if qtd_cheats == 0 {
                "nenhum pra este jogo".into()
            } else {
                format!("{cheats_ligados} de {qtd_cheats} ligados")
            }),
            ("⚙", "Ajustes do emulador", String::new()),
            ("⟲", "Rewind — voltar no tempo", if hardcore {
                "bloqueado no hardcore".into()
            } else if !cfg.rewind {
                "desligado nos ajustes".into()
            } else {
                String::new()
            }),
            ("✚", "Editar botões", String::new()),
            ("↻", "Reiniciar jogo", String::new()),
            ("‹", "Sair do jogo", String::new()),
        ];
        let topo_lista = y;
        let mut acao: Option<usize> = None;
        ui.add_space(topo_lista - area.top());
        egui::ScrollArea::vertical()
            .max_height(card.bottom() - topo_lista - 14.0)
            .show(ui, |ui| {
                let (rect_total, _) = ui.allocate_exact_size(
                    Vec2::new(card.width() - margem * 2.0, itens.len() as f32 * 56.0),
                    Sense::hover());
                let rect_total = Rect::from_min_size(
                    Pos2::new(card.left() + margem, rect_total.top()), rect_total.size());
                let p = ui.painter().clone();
                for (i, (icone, rotulo, detalhe)) in itens.iter().enumerate() {
                    let r = Rect::from_min_size(
                        Pos2::new(rect_total.left(), rect_total.top() + i as f32 * 56.0),
                        Vec2::new(rect_total.width(), 50.0));
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let resp = ui.interact(r, egui::Id::new(("menu-item", i)), Sense::click());
                    if resp.hovered() || resp.is_pointer_button_down_on() {
                        p.rect_filled(r, 16.0, pal().superficie);
                    }
                    let c = Pos2::new(r.left() + 28.0, r.center().y);
                    let perigo = i == 7;
                    p.circle_filled(c, 17.0, if perigo {
                        pal().rosa_suave
                    } else {
                        pal().lavanda_clara
                    });
                    p.text(c, Align2::CENTER_CENTER, *icone, FontId::proportional(15.0),
                        if perigo { pal().perigo } else { pal().titulo });
                    let detalhe_w = if detalhe.is_empty() {
                        0.0
                    } else {
                        largura_texto(&p, detalhe, FontId::proportional(12.0)) + 20.0
                    };
                    p.text(Pos2::new(r.left() + 58.0, r.center().y), Align2::LEFT_CENTER,
                        texto_que_cabe(&p, rotulo, FontId::proportional(15.5),
                            r.width() - 58.0 - detalhe_w),
                        FontId::proportional(15.5), pal().texto);
                    if !detalhe.is_empty() {
                        p.text(Pos2::new(r.right() - 12.0, r.center().y),
                            Align2::RIGHT_CENTER,
                            texto_que_cabe(&p, detalhe, FontId::proportional(12.0),
                                r.width() * 0.45),
                            FontId::proportional(12.0), pal().fraco);
                    }
                    if resp.clicked() {
                        acao = Some(i);
                    }
                }
            });
        match acao {
            Some(0) => {
                self.painel_jogo = None;
                if let Some(s) = self.sessao.as_mut() {
                    s.pausado = !s.pausado;
                    s.ultimo = Instant::now();
                    s.acumulado = Duration::ZERO;
                    if s.pausado {
                        gravar_save(s, true);
                    }
                }
            }
            Some(1) => {
                self.recarregar_slots();
                self.painel_jogo = Some(PainelJogo::Estados);
            }
            Some(2) => self.painel_jogo = Some(PainelJogo::Cheats),
            Some(3) => self.painel_jogo = Some(PainelJogo::Ajustes),
            Some(4) => self.painel_jogo = Some(PainelJogo::Rewind),
            Some(5) => {
                self.painel_jogo = None;
                self.editando = true;
                self.arrasto = None;
            }
            Some(6) => self.confirmacao = Some(Confirmacao::Reiniciar),
            Some(7) => self.pedir_sair(),
            _ => {}
        }
    }

    /// Savestates: 8 slots com miniatura, data/hora, salvar/
    /// carregar/apagar e confirmação de sobrescrita.
    pub(crate) fn painel_estados(&mut self, ui: &mut egui::Ui, area: Rect) {
        if self.slots.is_empty() {
            self.recarregar_slots();
        }
        let p = ui.painter().clone();
        let card = folha(&p, area, 520.0);
        let (nome, hardcore, saf) = match self.sessao.as_ref() {
            Some(s) => (s.nome.clone(), s.hardcore, s.saf.is_some()),
            None => (String::new(), false, false),
        };
        if cabecalho_folha(ui, &p, card, "Savestates", &truncar(&nome, 30)) {
            self.painel_jogo = Some(PainelJogo::Menu);
            return;
        }
        let margem = 18.0;
        let nota = if hardcore {
            "Hardcore: salvar pode, carregar é bloqueado. O save do jogo (.sav) nunca é tocado pelos estados."
        } else if saf {
            "Guardados no app (a pasta do jogo é do Android). O save do jogo (.sav) nunca é tocado pelos estados."
        } else {
            "Guardados ao lado do jogo (jogo.state1, jogo.state2…). O save do jogo (.sav) nunca é tocado pelos estados."
        };
        let galley = p.layout(nota.into(), FontId::proportional(12.5), pal().fraco,
            card.width() - margem * 2.0);
        let nota_h = galley.size().y;
        p.galley(Pos2::new(card.left() + margem, card.top() + 86.0), galley, pal().fraco);
        let topo = card.top() + 94.0 + nota_h;
        let slot_atual = self.cfg().slot;
        let mut acao: Option<(u8, u8)> = None; // (slot, 0 salvar 1 carregar 2 apagar)
        // Miniaturas preguiçosas.
        let rom = self.rom_info_da_sessao();
        let chave = self.sessao.as_ref().map(|s| s.chave.clone()).unwrap_or_default();
        if let Some(rom) = &rom {
            for info in &self.slots {
                if info.existe && !self.slot_texturas.contains_key(&info.slot) {
                    let caminho =
                        caminho_miniatura(&self.cache_dir, rom, &chave, info.slot);
                    if let Some(img) = std::fs::read(&caminho)
                        .ok()
                        .and_then(|b| decodificar_imagem(&b))
                    {
                        let tex = ui.ctx().load_texture(
                            format!("slot-{}", info.slot),
                            img,
                            egui::TextureOptions::NEAREST,
                        );
                        self.slot_texturas.insert(info.slot, tex);
                    }
                }
            }
        }
        ui.add_space(topo - area.top());
        egui::ScrollArea::vertical()
            .max_height(card.bottom() - topo - 14.0)
            .show(ui, |ui| {
                let altura_linha = 86.0;
                let (rect_total, _) = ui.allocate_exact_size(
                    Vec2::new(card.width() - margem * 2.0, 8.0 * altura_linha),
                    Sense::hover());
                let rect_total = Rect::from_min_size(
                    Pos2::new(card.left() + margem, rect_total.top()), rect_total.size());
                let p = ui.painter().clone();
                for info in &self.slots {
                    let r = Rect::from_min_size(
                        Pos2::new(rect_total.left(),
                            rect_total.top() + (info.slot as f32 - 1.0) * altura_linha),
                        Vec2::new(rect_total.width(), altura_linha - 8.0));
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let atual = info.slot == slot_atual;
                    p.rect_filled(r, 16.0, if atual {
                        pal().superficie
                    } else {
                        pal().superficie_clara
                    });
                    p.rect_stroke(r, 16.0, Stroke::new(
                        if atual { 1.5 } else { 1.0_f32 },
                        if atual { pal().lavanda } else { pal().lavanda_clara }),
                        StrokeKind::Inside);
                    // Miniatura + slot/data em cima, botões embaixo.
                    let mini = Rect::from_min_size(
                        Pos2::new(r.left() + 10.0, r.top() + 7.0), Vec2::new(58.0, 38.0));
                    p.rect_filled(mini, 8.0, Color32::from_rgb(30, 26, 48));
                    match self.slot_texturas.get(&info.slot) {
                        Some(tex) if info.existe => {
                            let uv = uv_cover(tex.size_vec2(), mini.size());
                            p.image(tex.id(), mini, uv, Color32::WHITE);
                        }
                        _ => {
                            p.text(mini.center(), Align2::CENTER_CENTER,
                                if info.existe { "sem foto" } else { "vazio" },
                                FontId::proportional(11.0),
                                Color32::from_white_alpha(170));
                        }
                    }
                    p.text(Pos2::new(mini.right() + 12.0, r.top() + 20.0),
                        Align2::LEFT_CENTER, format!("Slot {}", info.slot),
                        FontId::proportional(15.0), pal().texto);
                    let detalhe = if info.existe {
                        match info.modificado {
                            Some(ts) => format!("{}  •  {} KB",
                                util::formatar_data_hora(ts),
                                info.tamanho / 1024),
                            None => format!("{} KB", info.tamanho / 1024),
                        }
                    } else {
                        "Nenhum estado guardado".to_string()
                    };
                    p.text(Pos2::new(mini.right() + 12.0, r.top() + 38.0),
                        Align2::LEFT_CENTER,
                        texto_que_cabe(&p, &detalhe, FontId::proportional(12.0),
                            r.right() - mini.right() - 24.0),
                        FontId::proportional(12.0), pal().fraco);
                    let botoes: [(&str, bool); 3] = [
                        ("Salvar", true),
                        ("Carregar", info.existe && !hardcore),
                        ("Apagar", info.existe),
                    ];
                    let bw = (r.width() - 20.0 - 16.0) / 3.0;
                    for (i, (rotulo, ativo)) in botoes.iter().enumerate() {
                        let b = Rect::from_min_size(
                            Pos2::new(r.left() + 10.0 + i as f32 * (bw + 8.0),
                                r.bottom() - 27.0),
                            Vec2::new(bw, 22.0));
                        let resp = ui.interact(b,
                            egui::Id::new(("slot-botao", info.slot, i)), Sense::click());
                        let cor_fundo = if !ativo {
                            pal().desativado
                        } else if i == 0 {
                            pal().verde
                        } else if i == 2 {
                            pal().rosa_suave
                        } else {
                            pal().lavanda_clara
                        };
                        p.rect_filled(b, 12.0, cor_fundo);
                        p.text(b.center(), Align2::CENTER_CENTER, *rotulo,
                            FontId::proportional(12.5),
                            if !ativo {
                                pal().texto_desativado
                            } else if i == 0 {
                                Color32::WHITE
                            } else if i == 2 {
                                pal().perigo
                            } else {
                                pal().titulo
                            });
                        if resp.clicked() && *ativo {
                            acao = Some((info.slot, i as u8));
                        }
                    }
                }
            });
        match acao {
            Some((slot, 0)) => {
                let ocupado = self.slots.iter().any(|s| s.slot == slot && s.existe);
                if ocupado {
                    self.confirmacao = Some(Confirmacao::SobrescreverSlot(slot));
                } else {
                    self.salvar_estado(slot);
                }
            }
            Some((slot, 1)) => {
                self.confirmacao = Some(Confirmacao::CarregarSlot(slot));
            }
            Some((slot, 2)) => {
                self.confirmacao = Some(Confirmacao::ApagarSlot(slot));
            }
            _ => {}
        }
    }

    /// Cheats do jogo: lista com interruptores + adicionar manual.
    pub(crate) fn painel_cheats(&mut self, ui: &mut egui::Ui, area: Rect) {
        let p = ui.painter().clone();
        let card = folha(&p, area, 520.0);
        let (nome, hardcore, total) = match self.sessao.as_ref() {
            Some(s) => (s.nome.clone(), s.hardcore, s.cheats.len()),
            None => (String::new(), false, 0),
        };
        if cabecalho_folha(ui, &p, card, "Cheats", &truncar(&nome, 30)) {
            self.painel_jogo = Some(PainelJogo::Menu);
            return;
        }
        let margem = 18.0;
        let mut y = card.top() + 86.0;
        if hardcore {
            let galley = p.layout(
                "Modo hardcore: cheats bloqueados nesta sessão. Desligue o hardcore nos ajustes (reinicia o jogo) pra usar."
                    .into(), FontId::proportional(13.0), pal().perigo,
                card.width() - margem * 2.0);
            p.galley(Pos2::new(card.left() + margem, y), galley, pal().perigo);
            y += 48.0;
        }
        // Lista rolável (deixa espaço pro formulário embaixo).
        let altura_form = 168.0;
        let topo_lista = y;
        let mut alternar: Option<usize> = None;
        if total == 0 {
            let galley = p.layout(
                "Nenhum cheat encontrado pra este jogo. Coloque um arquivo .cht ou .cheats ao lado do jogo, ou adicione um código aqui embaixo."
                    .into(), FontId::proportional(13.5), pal().fraco,
                card.width() - margem * 2.0);
            p.galley(Pos2::new(card.left() + margem, y + 8.0), galley, pal().fraco);
        } else if let Some(s) = self.sessao.as_ref() {
            let entradas: Vec<(String, bool, bool)> = s
                .cheats
                .iter()
                .map(|c| (c.name.clone(), c.on, c.manual))
                .collect();
            ui.add_space(topo_lista - area.top());
            egui::ScrollArea::vertical()
                .max_height((card.bottom() - altura_form - topo_lista).max(80.0))
                .show(ui, |ui| {
                    let (rect_total, _) = ui.allocate_exact_size(
                        Vec2::new(card.width() - margem * 2.0, entradas.len() as f32 * 58.0),
                        Sense::hover());
                    let rect_total = Rect::from_min_size(
                        Pos2::new(card.left() + margem, rect_total.top()), rect_total.size());
                    let p = ui.painter().clone();
                    for (i, (nome_cheat, ligado, manual)) in entradas.iter().enumerate() {
                        let r = Rect::from_min_size(
                            Pos2::new(rect_total.left(), rect_total.top() + i as f32 * 58.0),
                            Vec2::new(rect_total.width(), 52.0));
                        if !ui.is_rect_visible(r) {
                            continue;
                        }
                        p.rect_filled(r, 14.0, pal().superficie_clara);
                        p.rect_stroke(r, 14.0, Stroke::new(1.0_f32, pal().lavanda_clara),
                            StrokeKind::Inside);
                        p.text(Pos2::new(r.left() + 14.0, r.center().y - 8.0),
                            Align2::LEFT_CENTER,
                            texto_que_cabe(&p, nome_cheat, FontId::proportional(14.0),
                                r.width() - 96.0),
                            FontId::proportional(14.0), pal().texto);
                        p.text(Pos2::new(r.left() + 14.0, r.center().y + 12.0),
                            Align2::LEFT_CENTER,
                            if *manual { "manual" } else { "banco / .cht" },
                            FontId::proportional(11.5), pal().fraco);
                        let sw = Rect::from_min_size(
                            Pos2::new(r.right() - 66.0, r.center().y - 14.0),
                            Vec2::new(52.0, 28.0));
                        if interruptor(ui, &p, sw, *ligado && !hardcore,
                            egui::Id::new(("cheat-sw", i))) && !hardcore {
                            alternar = Some(i);
                        }
                    }
                });
        }
        if let Some(i) = alternar {
            self.alternar_cheat(i);
        }
        // Formulário: adicionar cheat manual.
        let form = Rect::from_min_max(
            Pos2::new(card.left() + margem, card.bottom() - altura_form + 8.0),
            Pos2::new(card.right() - margem, card.bottom() - 14.0));
        p.line_segment([Pos2::new(form.left(), form.top() - 4.0),
                        Pos2::new(form.right(), form.top() - 4.0)],
            Stroke::new(1.0_f32, pal().lavanda_clara));
        p.text(Pos2::new(form.left(), form.top() + 14.0), Align2::LEFT_CENTER,
            "Adicionar cheat", FontId::proportional(15.0), pal().texto);
        let campo_nome = Rect::from_min_size(
            Pos2::new(form.left(), form.top() + 28.0), Vec2::new(form.width(), 38.0));
        let campo_codigo = Rect::from_min_size(
            Pos2::new(form.left(), form.top() + 74.0),
            Vec2::new(form.width() - 128.0, 38.0));
        campo_texto(ui, campo_nome, &mut self.novo_cheat_nome, "Nome (ex.: Vida infinita)");
        campo_texto(ui, campo_codigo, &mut self.novo_cheat_codigo,
            "Código (ex.: 82005230 03E7)");
        let botao = Rect::from_min_size(
            Pos2::new(campo_codigo.right() + 10.0, form.top() + 74.0),
            Vec2::new(118.0, 38.0));
        let resp = ui.interact(botao, egui::Id::new("cheat-adicionar"), Sense::click());
        gradiente_vertical(&p, botao, 19.0, pal().verde_claro, pal().verde_escuro);
        p.text(botao.center(), Align2::CENTER_CENTER, "Adicionar",
            FontId::proportional(14.0), Color32::WHITE);
        if resp.clicked() {
            self.adicionar_cheat();
        }
        p.text(Pos2::new(form.left(), form.top() + 128.0), Align2::LEFT_CENTER,
            "Antes do 1º cheat ligado, guardamos .sav.antes-cheat.",
            FontId::proportional(11.5), pal().fraco);
    }

    /// Rewind: segurar o botão volta no tempo (anel em memória).
    pub(crate) fn painel_rewind(&mut self, ui: &mut egui::Ui, area: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(area, 0.0, Color32::from_rgba_unmultiplied(43, 34, 74, 90));
        let card = Rect::from_center_size(area.center(),
            Vec2::new((area.width() - 40.0).min(380.0), 340.0));
        p.rect_filled(card.translate(Vec2::new(0.0, 6.0)), 24.0,
            Color32::from_black_alpha(44));
        p.rect_filled(card, 24.0, pal().card);
        p.rect_stroke(card, 24.0, Stroke::new(1.0_f32, pal().lavanda_clara), StrokeKind::Inside);
        let cfg = self.cfg();
        let (hardcore, estados) = match self.sessao.as_ref() {
            Some(s) => (s.hardcore, s.rewind_ring.len()),
            None => (false, 0),
        };
        let segundos = estados as f32 * f32::from(cfg.rewind_intervalo) / 59.73;
        p.text(Pos2::new(card.center().x, card.top() + 38.0), Align2::CENTER_CENTER,
            "⟲  Rewind", FontId::proportional(22.0), pal().titulo);
        let texto = if hardcore {
            "Bloqueado no modo hardcore.".to_string()
        } else if !cfg.rewind {
            "Desligado nos ajustes do emulador.".to_string()
        } else if estados == 0 {
            "Ainda sem estados guardados — jogue um pouco e volte aqui.".to_string()
        } else {
            format!("Segure o botão pra voltar no tempo.\n≈ {segundos:.0} s guardados ({estados} estados).")
        };
        let galley = p.layout(texto, FontId::proportional(13.5), pal().fraco,
            card.width() - 48.0);
        p.galley(Pos2::new(card.center().x - galley.size().x / 2.0, card.top() + 62.0),
            galley, pal().fraco);
        let botao = Rect::from_center_size(
            Pos2::new(card.center().x, card.center().y + 34.0), Vec2::new(220.0, 76.0));
        let ativo = !hardcore && cfg.rewind && estados > 0;
        let resp = ui.interact(botao, egui::Id::new("rewind-segurar"), Sense::click_and_drag());
        let segurando = ativo && resp.is_pointer_button_down_on();
        gradiente_vertical(&p, botao, 38.0,
            if segurando { pal().verde } else if ativo { pal().lavanda } else { pal().lavanda_clara },
            if segurando { pal().verde_escuro } else { pal().roxo_vivo });
        p.text(botao.center(), Align2::CENTER_CENTER,
            if segurando { "Voltando…" } else { "Segurar pra voltar" },
            FontId::proportional(16.0), Color32::WHITE);
        if segurando && self.rewind_ultimo_pop.elapsed() >= Duration::from_millis(100) {
            self.rewind_ultimo_pop = Instant::now();
            self.rewind_voltar();
        }
        let fechar = Rect::from_center_size(
            Pos2::new(card.center().x, card.bottom() - 36.0), Vec2::new(150.0, 40.0));
        let resp_fechar = ui.interact(fechar, egui::Id::new("rewind-fechar"), Sense::click());
        p.rect_filled(fechar, 20.0, pal().lavanda_clara);
        p.text(fechar.center(), Align2::CENTER_CENTER, "Voltar ao jogo",
            FontId::proportional(14.0), pal().titulo);
        if resp_fechar.clicked() {
            self.painel_jogo = None;
        }
    }

    /// Diálogo de confirmação (sobrescrever/carregar/apagar
    /// slot, hardcore, reiniciar, restaurar).
    pub(crate) fn dialogo_confirmacao(&mut self, ui: &mut egui::Ui, area: Rect) {
        let Some(confirmacao) = self.confirmacao else { return };
        let (titulo, corpo, rotulo_ok, perigo) = match confirmacao {
            Confirmacao::SobrescreverSlot(slot) => (
                format!("Sobrescrever o slot {slot}?"),
                "O estado guardado nele será substituído pelo momento atual do jogo.".into(),
                "Sobrescrever", false),
            Confirmacao::CarregarSlot(slot) => (
                format!("Carregar o slot {slot}?"),
                "O jogo volta pro momento guardado. O save do jogo (.sav) é preservado.".into(),
                "Carregar", false),
            Confirmacao::ApagarSlot(slot) => (
                format!("Apagar o slot {slot}?"),
                "O estado e a miniatura serão apagados. O save do jogo (.sav) não é tocado.".into(),
                "Apagar", true),
            Confirmacao::Hardcore(true) => (
                "Ligar o modo hardcore?".into(),
                "Sem carregar estados, cheats, rewind ou câmera lenta — e o jogo reinicia agora. Vale só pra este jogo.".into(),
                "Ligar e reiniciar", true),
            Confirmacao::Hardcore(false) => (
                "Desligar o modo hardcore?".into(),
                "Estados, cheats e rewind voltam a valer — e o jogo reinicia agora.".into(),
                "Desligar e reiniciar", false),
            Confirmacao::Reiniciar => (
                "Reiniciar o jogo?".into(),
                "Volta pra tela inicial do jogo. O save (.sav) é gravado antes.".into(),
                "Reiniciar", false),
            Confirmacao::ApagarConfigJogo => (
                "Apagar ajustes deste jogo?".into(),
                "Este jogo volta a usar as configurações globais.".into(),
                "Apagar", true),
            Confirmacao::RestaurarPadrao => (
                "Restaurar configurações?".into(),
                "Vídeo, áudio e jogo voltam ao padrão neste escopo.".into(),
                "Restaurar", true),
        };
        let p = ui.painter().clone();
        p.rect_filled(area, 0.0, Color32::from_rgba_unmultiplied(43, 34, 74, 110));
        let largura = (area.width() - 48.0).min(360.0);
        let galley = p.layout(corpo, FontId::proportional(13.5), pal().fraco, largura - 40.0);
        let altura = 118.0 + galley.size().y;
        let card = Rect::from_center_size(area.center(), Vec2::new(largura, altura));
        p.rect_filled(card.translate(Vec2::new(0.0, 6.0)), 22.0,
            Color32::from_black_alpha(50));
        p.rect_filled(card, 22.0, pal().card);
        p.text(Pos2::new(card.left() + 20.0, card.top() + 30.0), Align2::LEFT_CENTER,
            texto_que_cabe(&p, &titulo, FontId::proportional(17.0), largura - 40.0),
            FontId::proportional(17.0), pal().titulo);
        p.galley(Pos2::new(card.left() + 20.0, card.top() + 50.0), galley, pal().fraco);
        let cancelar = Rect::from_min_size(
            Pos2::new(card.left() + 20.0, card.bottom() - 60.0),
            Vec2::new((largura - 52.0) / 2.0, 42.0));
        let ok = Rect::from_min_size(
            Pos2::new(cancelar.right() + 12.0, card.bottom() - 60.0),
            Vec2::new((largura - 52.0) / 2.0, 42.0));
        let resp_cancelar = ui.interact(cancelar, egui::Id::new("confirmar-cancelar"),
            Sense::click());
        let resp_ok = ui.interact(ok, egui::Id::new("confirmar-ok"), Sense::click());
        p.rect_filled(cancelar, 21.0, pal().lavanda_clara);
        p.text(cancelar.center(), Align2::CENTER_CENTER, "Cancelar",
            FontId::proportional(14.0), pal().titulo);
        if perigo {
            p.rect_filled(ok, 21.0, Color32::from_rgb(190, 24, 93));
        } else {
            gradiente_vertical(&p, ok, 21.0, pal().verde_claro,
                pal().verde_escuro);
        }
        p.text(ok.center(), Align2::CENTER_CENTER, rotulo_ok,
            FontId::proportional(14.0), Color32::WHITE);
        if resp_cancelar.clicked() {
            self.confirmacao = None;
        }
        if resp_ok.clicked() {
            self.confirmacao = None;
            match confirmacao {
                Confirmacao::SobrescreverSlot(slot) => self.salvar_estado(slot),
                Confirmacao::CarregarSlot(slot) => self.carregar_estado(slot),
                Confirmacao::ApagarSlot(slot) => self.apagar_estado(slot),
                Confirmacao::Hardcore(ligar) => self.definir_hardcore(ligar),
                Confirmacao::Reiniciar => self.reiniciar_jogo(),
                Confirmacao::ApagarConfigJogo => {
                    if let Some(s) = self.sessao.as_ref() {
                        let caminho = self.caminho_cfg_jogo(&s.chave);
                        let _ = std::fs::remove_file(caminho);
                    }
                    let hardcore_antes = self.sessao.as_ref().map(|s| s.hardcore);
                    self.cfg_jogo = None;
                    self.escopo_jogo = false;
                    if hardcore_antes == Some(true) {
                        if let Some(s) = self.sessao.as_mut() {
                            s.hardcore = false;
                        }
                        self.reiniciar_jogo();
                    }
                    self.avisar("Ajustes deste jogo apagados");
                }
                Confirmacao::RestaurarPadrao => {
                    let hardcore = self.cfg().hardcore;
                    let mut padrao = Ajustes::default();
                    padrao.hardcore = hardcore;
                    padrao.tema = self.cfg_global.tema;
                    if self.escopo_jogo && self.sessao.is_some() {
                        self.cfg_jogo = Some(padrao);
                        self.salvar_cfg_jogo();
                    } else {
                        self.cfg_global = padrao;
                        self.salvar_cfg_global();
                    }
                    self.avisar("Configurações restauradas");
                }
            }
        }
    }

    /// Diálogo "Sair do jogo?": salvar estado e sair / sair
    /// sem salvar / continuar jogando. O .sav do jogo é
    /// gravado protegido nos dois caminhos de saída; o que
    /// muda é o savestate.
    pub(crate) fn dialogo_sair(&mut self, ui: &mut egui::Ui, area: Rect) {
        let (nome, slot) = match self.sessao.as_ref() {
            Some(s) => (s.nome.clone(), self.cfg().slot),
            None => {
                self.dialogo_sair = false;
                return;
            }
        };
        let p = ui.painter().clone();
        p.rect_filled(area, 0.0, Color32::from_rgba_unmultiplied(43, 34, 74, 110));
        let largura = (area.width() - 48.0).min(360.0);
        let corpo = format!(
            "Salvar estado guarda o momento atual no slot {slot} e você volta nele ao abrir. O save do jogo (.sav) é gravado de qualquer jeito."
        );
        let galley = p.layout(corpo, FontId::proportional(13.5), pal().fraco,
            largura - 40.0);
        let altura = 108.0 + galley.size().y + 3.0 * 54.0;
        let card = Rect::from_center_size(area.center(), Vec2::new(largura, altura));
        p.rect_filled(card.translate(Vec2::new(0.0, 6.0)), 22.0,
            Color32::from_black_alpha(50));
        p.rect_filled(card, 22.0, pal().card);
        p.text(Pos2::new(card.left() + 20.0, card.top() + 30.0), Align2::LEFT_CENTER,
            "Sair do jogo?", FontId::proportional(18.0), pal().titulo);
        p.text(Pos2::new(card.left() + 20.0, card.top() + 54.0), Align2::LEFT_CENTER,
            texto_que_cabe(&p, &nome, FontId::proportional(13.0), largura - 40.0),
            FontId::proportional(13.0), pal().fraco);
        p.galley(Pos2::new(card.left() + 20.0, card.top() + 72.0), galley, pal().fraco);
        let botoes: [(&str, u8); 3] = [
            ("Salvar estado e sair", 0),
            ("Sair sem salvar", 1),
            ("Continuar jogando", 2),
        ];
        let mut acao: Option<u8> = None;
        for (i, (rotulo, id)) in botoes.iter().enumerate() {
            let r = Rect::from_min_size(
                Pos2::new(card.left() + 20.0,
                    card.bottom() - 20.0 - (3 - i) as f32 * 54.0 + 12.0),
                Vec2::new(largura - 40.0, 44.0));
            let resp = ui.interact(r, egui::Id::new(("sair-botao", id)), Sense::click());
            match id {
                0 => gradiente_vertical(&p, r, 22.0, pal().verde_claro, pal().verde_escuro),
                1 => { p.rect_filled(r, 22.0, pal().rosa_suave); }
                _ => { p.rect_filled(r, 22.0, pal().superficie); }
            }
            p.text(r.center(), Align2::CENTER_CENTER, *rotulo,
                FontId::proportional(15.0),
                match id {
                    0 => Color32::WHITE,
                    1 => pal().perigo,
                    _ => pal().titulo,
                });
            if resp.clicked() {
                acao = Some(*id);
            }
        }
        match acao {
            Some(0) => {
                self.dialogo_sair = false;
                self.salvar_estado(slot);
                self.fechar_sessao();
            }
            Some(1) => self.fechar_sessao(),
            Some(2) => self.dialogo_sair = false,
            _ => {}
        }
    }

}
