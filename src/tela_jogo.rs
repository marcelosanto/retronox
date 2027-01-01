//! Tela de jogo: emulação, moldura, touch e HUD.

use crate::{PainelJogo, App, Layout, gravar_save, FRAME, desenhar_corpo, vetor_analogico, desenhar_controles, saf, util, audio};
use crate::ajustes::{Escala, FiltroTextura, Frameskip, TipoDirecional};
use crate::desenho::{desenhar_crt, encaixar, gradiente_vertical};
use crate::tema::pal;
use capixaba_emu::Input;
use capixaba_frontend::color::{apply_ghosting, filter_pixels, upscale2x, ColorLut};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::time::{Duration, Instant};

impl App {
    pub(crate) fn tela_jogo(&mut self, ui: &mut egui::Ui, area: Rect) {
        let paisagem = area.width() > area.height();
        let sistema = self.sessao.as_ref().map(|s| s.sistema).unwrap_or("GBA");
        let touch_ativo = self.mostrar_touch();
        // Layout padrão + overrides do perfil (orientação+sistema).
        let mut layout = if touch_ativo || self.editando {
            Layout::calcular(area, paisagem)
        } else {
            Layout::calcular_desktop(area)
        };
        if let Some(perfil) = self.layouts.get(&(paisagem, sistema.to_string())) {
            layout.aplicar(area, perfil);
        }
        // Editando: nenhum input chega no jogo.
        let input_bruto = if self.editando || self.painel_jogo.is_some() || self.dialogo_sair {
            self.combo_anterior = Input::default();
            Input::default()
        } else {
            self.ler_input(ui.ctx(), &layout)
        };
        // F5 salva / F8 carrega o slot atual (teclado, igual SDL).
        if self.painel_jogo.is_none() && !self.editando && !self.dialogo_sair {
            let (f5, f8) = ui.ctx().input(|i| {
                (i.key_pressed(egui::Key::F5), i.key_pressed(egui::Key::F8))
            });
            if f5 {
                self.salvar_estado(self.cfg().slot.clamp(1, 8));
            } else if f8 {
                self.carregar_estado(self.cfg().slot.clamp(1, 8));
            }
        }
        let input = self.processar_atalhos(input_bruto);
        if self.cfg().vibracao {
            if let Some(s) = self.sessao.as_mut() {
                let novo = (input.a && !s.input_anterior.a) || (input.b && !s.input_anterior.b)
                    || (input.l && !s.input_anterior.l) || (input.r && !s.input_anterior.r)
                    || (input.start && !s.input_anterior.start)
                    || (input.select && !s.input_anterior.select)
                    || (input.up && !s.input_anterior.up) || (input.down && !s.input_anterior.down)
                    || (input.left && !s.input_anterior.left) || (input.right && !s.input_anterior.right);
                if novo && s.ultima_vibracao.elapsed() >= Duration::from_millis(70) {
                    s.ultima_vibracao = Instant::now();
                    saf::vibrar(16);
                }
                s.input_anterior = input;
            }
        }
        let p = ui.painter().clone();
        gradiente_vertical(&p, area, 0.0, pal().fundo_topo, pal().fundo);
        p.circle_filled(Pos2::new(area.right() - 20.0, area.top() + 150.0), 120.0,
            pal().mancha_lavanda);
        p.circle_filled(Pos2::new(area.left() + 0.0, area.bottom() - 160.0), 100.0,
            pal().mancha_menta);
        // Barra superior: botões brancos com sombra, nome do
        // jogo e fps em chip menta.
        let voltar = Rect::from_min_size(Pos2::new(area.left() + 14.0, area.top() + 14.0), Vec2::splat(40.0));
        let resp_voltar = ui.interact(voltar, egui::Id::new("voltar"), Sense::click());
        p.circle_filled(voltar.center() + Vec2::new(0.0, 2.0), 19.0, Color32::from_black_alpha(28));
        p.circle_filled(voltar.center(), 19.0, pal().card);
        p.circle_stroke(voltar.center(), 19.0, Stroke::new(1.0_f32, pal().lavanda_clara));
        p.text(voltar.center(), Align2::CENTER_CENTER, "‹", FontId::proportional(26.0), pal().titulo);
        let menu_rect = Rect::from_min_size(Pos2::new(area.right() - 150.0, area.top() + 14.0), Vec2::new(86.0, 40.0));
        let resp_menu = ui.interact(menu_rect, egui::Id::new("menu-jogo"), Sense::click());
        p.rect_filled(menu_rect.translate(Vec2::new(0.0, 2.0)), 20.0, Color32::from_black_alpha(28));
        p.rect_filled(menu_rect, 20.0, if self.painel_jogo.is_some() { pal().lavanda_clara } else { pal().card });
        p.rect_stroke(menu_rect, 20.0, Stroke::new(1.0_f32, pal().lavanda_clara), StrokeKind::Inside);
        p.text(menu_rect.center(), Align2::CENTER_CENTER, "☰  Menu", FontId::proportional(14.0), pal().titulo);
        if resp_menu.clicked() && !self.dialogo_sair {
            self.painel_jogo = if self.painel_jogo.is_some() {
                None
            } else {
                Some(PainelJogo::Menu)
            };
            self.confirmacao = None;
        }
        let pausa_rect = Rect::from_min_size(Pos2::new(area.right() - 54.0, area.top() + 14.0), Vec2::splat(40.0));
        let resp_pausa = ui.interact(pausa_rect, egui::Id::new("pausa"), Sense::click());
        p.circle_filled(pausa_rect.center() + Vec2::new(0.0, 2.0), 19.0, Color32::from_black_alpha(28));
        p.circle_filled(pausa_rect.center(), 19.0, pal().card);
        p.circle_stroke(pausa_rect.center(), 19.0, Stroke::new(1.0_f32, pal().lavanda_clara));

        // Proteção ao sair: voltar (botão, Esc ou gesto/botão
        // voltar do Android) não sai direto — abre o diálogo.
        // Com o diálogo aberto, voltar de novo = continuar.
        // O voltar do Android chega pelo voltar.txt (ver
        // processar_voltar_android); se o mesmo toque também
        // virar BrowserBack/Esc aqui, ignora por ~500 ms pra
        // não abrir e fechar o diálogo no mesmo gesto.
        let voltar_recente = self
            .ultimo_voltar_android
            .is_some_and(|t| t.elapsed() < Duration::from_millis(500));
        let voltar_tecla = !voltar_recente
            && ui.ctx().input(|i| {
                i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::BrowserBack)
            });
        if self.dialogo_sair {
            if voltar_tecla {
                self.dialogo_sair = false;
            }
        } else if resp_voltar.clicked() || voltar_tecla {
            self.pedir_sair();
        }
        let cfg = self.cfg();
        let Some(s) = self.sessao.as_mut() else { return };
        if resp_pausa.clicked() && !self.dialogo_sair {
            s.pausado = !s.pausado;
            s.ultimo = Instant::now();
            s.acumulado = Duration::ZERO;
            if s.pausado {
                gravar_save(s, true);
            }
        }
        p.text(
            pausa_rect.center(),
            Align2::CENTER_CENTER,
            if s.pausado { "▶" } else { "II" },
            FontId::proportional(14.0),
            pal().titulo,
        );
        // Chip de FPS com lugar fixo colado no Menu: antes ele só
        // desenhava se coubesse depois do nome, e nome de jogo
        // longo empurrava o chip pra fora — sumia no aparelho.
        // Agora quem encolhe é o nome.
        let fps_txt = if s.hardcore {
            "hardcore".to_string()
        } else if cfg.velocidade_x10 != 10 {
            format!("{:.0} fps  •  {}×", s.fps, cfg.velocidade())
        } else {
            format!("{:.0} fps", s.fps)
        };
        let larg_fps = p.layout_no_wrap(fps_txt.clone(), FontId::proportional(12.0), pal().verde_texto).size().x;
        let chip_fps = Rect::from_min_size(
            Pos2::new(menu_rect.left() - 8.0 - (larg_fps + 20.0), area.top() + 22.0),
            Vec2::new(larg_fps + 20.0, 24.0));
        let larg_max_nome = (chip_fps.left() - 8.0 - (area.left() + 64.0)).max(30.0);
        let mut nome_jogo = s.nome.clone();
        while nome_jogo.chars().count() > 4
            && p.layout_no_wrap(nome_jogo.clone(), FontId::proportional(16.0), pal().texto).size().x > larg_max_nome
        {
            nome_jogo.pop();
        }
        if nome_jogo != s.nome {
            nome_jogo = format!("{}…", nome_jogo.trim_end());
        }
        p.text(
            Pos2::new(area.left() + 64.0, area.top() + 34.0),
            Align2::LEFT_CENTER,
            &nome_jogo,
            FontId::proportional(16.0),
            pal().texto,
        );
        if cfg.mostrar_fps {
            p.rect_filled(chip_fps, 12.0, pal().chip_fps);
            p.text(chip_fps.center(), Align2::CENTER_CENTER, fps_txt,
                FontId::proportional(12.0), pal().verde_texto);
        }

        // Emulação com acumulador e velocidade (0,5×–4×).
        // Painel aberto/editor/pausa congela; Backspace segurado
        // no PC é rewind (igual ao SDL).
        let rewind_tecla = ui.ctx().input(|i| i.key_down(egui::Key::Backspace));
        if rewind_tecla && self.painel_jogo.is_none() && !self.editando && !self.dialogo_sair && cfg.rewind {
            self.rewind_voltar();
            if let Some(s) = self.sessao.as_mut() {
                s.ultimo = Instant::now();
                s.acumulado = Duration::ZERO;
            }
        }
        let Some(s) = self.sessao.as_mut() else { return };
        if !s.pausado && !self.editando && self.painel_jogo.is_none() && !self.dialogo_sair && !rewind_tecla {
            let velocidade = if s.hardcore && cfg.velocidade_x10 < 10 {
                1.0
            } else {
                cfg.velocidade()
            };
            s.acumulado += s.ultimo.elapsed().mul_f32(velocidade);
            s.ultimo = Instant::now();
            // Teto anti-espiral: no máximo ~3 quadros de atraso
            // além do que a velocidade pede por apresentação.
            let teto = FRAME * (3 + (velocidade.ceil() as u32));
            if velocidade != 1.0 || cfg.mudo {
                s.compensacao = Default::default();
            } else if s.acumulado > teto {
                s.compensacao.atraso((s.acumulado - teto).as_secs_f64());
            }
            if s.acumulado > teto {
                s.acumulado = teto;
            }
            let atrasado = s.acumulado >= FRAME * 2;
            s.sys.set_input(input);
            s.sys.set_solar_level(cfg.nivel_solar);
            let mut passos = 0u32;
            while s.acumulado >= FRAME && passos < 16 {
                let ultimo_passo = s.acumulado < FRAME * 2;
                // Render só no quadro que vai pra tela: passos
                // intermediários da velocidade alta e o frameskip
                // pulam a renderização da PPU (CPU/áudio rodam).
                let pular_render = if !ultimo_passo && velocidade > 1.0 {
                    true
                } else {
                    match cfg.frameskip {
                        Frameskip::Desligado => false,
                        Frameskip::Auto => atrasado && passos % 2 == 0 && !ultimo_passo,
                        Frameskip::Fixo(n) => {
                            s.frameskip_contador =
                                (s.frameskip_contador + 1) % (u16::from(n) + 1) as u8;
                            s.frameskip_contador != 0
                        }
                    }
                };
                s.sys.run_frame_skip_render(pular_render);
                s.acumulado -= FRAME;
                passos += 1;
                s.fps_contagem += 1;
                let mut audio = s.sys.take_audio();
                if velocidade > 1.0 && !ultimo_passo {
                    // Áudio excedente da aceleração é descartado;
                    // só o último passo soa.
                    drop(audio);
                } else {
                    util::aplicar_volume(&mut audio, cfg.volume, cfg.mudo, cfg.mono);
                    if s.audio.is_none() {
                        s.audio = audio::Saida::abrir(cfg.latencia_audio_ms);
                    }
                    if let Some(saida) = s.audio.as_mut() {
                        saida.definir_latencia(cfg.latencia_audio_ms);
                        s.compensacao.aplicar(&mut audio);
                        #[cfg(not(target_os = "android"))]
                        saida.escrever(&audio);
                        #[cfg(target_os = "android")]
                        if !saida.escrever(&audio) {
                            s.audio = None;
                        }
                    }
                }
            }
            // Rewind: captura a cada N quadros (anel em memória).
            if passos > 0 {
                s.fb_sujo = true;
            }
            if cfg.rewind && !s.hardcore && passos > 0 {
                s.rewind_desde += passos;
                if s.rewind_desde >= u32::from(cfg.rewind_intervalo.max(1)) {
                    s.rewind_desde = 0;
                    Self::rewind_capturar(s);
                }
            }
            if s.fps_desde.elapsed() >= Duration::from_millis(500) {
                s.fps = s.fps_contagem as f32 / s.fps_desde.elapsed().as_secs_f32();
                s.fps_contagem = 0;
                s.fps_desde = Instant::now();
            }
            gravar_save(s, false);
        } else {
            s.ultimo = Instant::now();
        }

        // Framebuffer -> textura: LUT de cor/paleta cinza,
        // ghosting e upscale 2x reusam o color.rs do core;
        // filtro nearest/bilinear vai nas opções da textura.
        // Só reconstrói e envia pra GPU quando há quadro novo
        // ou mudança nos parâmetros de vídeo.
        let (w, h) = (s.sys.width(), s.sys.height());
        let chave_fb = (
            w,
            h,
            cfg.filtro,
            cfg.ghosting,
            cfg.upscale,
            cfg.perfil_cor,
            cfg.saturacao,
            cfg.brilho,
            cfg.contraste,
            cfg.gamma_x10,
            cfg.paleta_cinza,
        );
        if s.fb_sujo || s.textura.is_none() || s.fb_chave != Some(chave_fb) {
            let params = cfg.color_params();
            if params.active() {
                if s.lut_params != Some(params) {
                    s.lut = Some(ColorLut::build(&params));
                    s.lut_params = Some(params);
                }
            } else {
                s.lut = None;
                s.lut_params = None;
            }
            let (tex_w, tex_h) = {
                let precisa_scratch = s.lut.is_some()
                    || cfg.paleta_cinza
                    || cfg.ghosting > 0
                    || cfg.upscale != capixaba_frontend::color::UpscaleMode::Desligado;
                s.fb_pixels.clear();
                if precisa_scratch {
                    s.fb_scratch.clear();
                    s.fb_scratch.extend(s.sys.framebuffer().iter().map(|&px| {
                        let px = match &s.lut {
                            Some(lut) => lut.map(px),
                            None => px,
                        };
                        if cfg.paleta_cinza {
                            let luma = (0.299 * f32::from((px >> 16) as u8)
                                + 0.587 * f32::from((px >> 8) as u8)
                                + 0.114 * f32::from(px as u8)) as u32;
                            (luma << 16) | (luma << 8) | luma
                        } else {
                            px
                        }
                    }));
                    if cfg.ghosting > 0 {
                        let mut prev = std::mem::take(&mut s.ghost_prev);
                        apply_ghosting(&mut s.fb_scratch, &mut prev, cfg.ghosting);
                        s.ghost_prev = prev;
                    }
                    let (fonte, fw, fh): (&[u32], usize, usize) =
                        if cfg.upscale != capixaba_frontend::color::UpscaleMode::Desligado {
                            let mut dst = std::mem::take(&mut s.upscale_scratch);
                            upscale2x(&s.fb_scratch, w, h, cfg.upscale, &mut dst);
                            s.upscale_scratch = dst;
                            (&s.upscale_scratch, w * 2, h * 2)
                        } else {
                            (&s.fb_scratch, w, h)
                        };
                    s.fb_pixels.extend(
                        fonte
                            .iter()
                            .map(|&px| Color32::from_rgb((px >> 16) as u8, (px >> 8) as u8, px as u8)),
                    );
                    (fw, fh)
                } else {
                    s.ghost_prev.clear();
                    s.fb_pixels.extend(
                        s.sys
                            .framebuffer()
                            .iter()
                            .map(|&px| Color32::from_rgb((px >> 16) as u8, (px >> 8) as u8, px as u8)),
                    );
                    (w, h)
                }
            };
            let opcoes_textura = match cfg.filtro {
                FiltroTextura::Nearest => egui::TextureOptions::NEAREST,
                FiltroTextura::Bilinear => egui::TextureOptions::LINEAR,
            };
            let imagem = egui::ColorImage::new([tex_w, tex_h], s.fb_pixels.clone());
            match &mut s.textura {
                Some(tex) => tex.set(imagem, opcoes_textura),
                None => {
                    s.textura = Some(ui.ctx().load_texture("framebuffer", imagem, opcoes_textura));
                }
            }
            s.fb_sujo = false;
            s.fb_chave = Some(chave_fb);
        }
        let Some(tex) = s.textura.as_ref() else { return };
        let tex_id = tex.id();
        let aviso = s.aviso.clone();
        let pausado = s.pausado;

        // Tela do jogo conforme a escala escolhida, ocupando a
        // área de apresentação (não só a moldura 3:2).
        let proporcao = w as f32 / h as f32;
        let (tela, uv) = match cfg.escala {
            Escala::Ajustar => (
                encaixar(layout.area_tela, proporcao),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            ),
            Escala::Esticar => (
                layout.area_tela,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            ),
            Escala::Preencher => {
                // Cobre a moldura cortando o excesso (uv central).
                let alvo = layout.area_tela.width() / layout.area_tela.height();
                let uv = if proporcao > alvo {
                    let visivel = alvo / proporcao;
                    Rect::from_min_max(
                        Pos2::new((1.0 - visivel) / 2.0, 0.0),
                        Pos2::new((1.0 + visivel) / 2.0, 1.0),
                    )
                } else {
                    let visivel = proporcao / alvo;
                    Rect::from_min_max(
                        Pos2::new(0.0, (1.0 - visivel) / 2.0),
                        Pos2::new(1.0, (1.0 + visivel) / 2.0),
                    )
                };
                (layout.area_tela, uv)
            }
            Escala::Inteira => {
                // Múltiplo inteiro do nativo (em pixels físicos).
                let ppp = ui.ctx().pixels_per_point().max(1.0);
                let escala = ((layout.area_tela.width() * ppp / w as f32)
                    .min(layout.area_tela.height() * ppp / h as f32))
                .floor()
                .max(1.0)
                    / ppp;
                (
                    Rect::from_center_size(
                        layout.area_tela.center(),
                        Vec2::new(w as f32 * escala, h as f32 * escala),
                    ),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                )
            }
        };
        desenhar_corpo(&p, &layout, paisagem, tela, cfg.moldura);
        p.image(tex_id, tela, uv, Color32::WHITE);
        // Grade LCD/scanlines: textura do filtro do core,
        // regenerada só quando tamanho/intensidade mudam.
        if cfg.grade_lcd > 0 || cfg.scanlines > 0 {
            let ppp = ui.ctx().pixels_per_point().max(1.0);
            let dst_w = (tela.width() * ppp).round().max(1.0) as usize;
            let dst_h = (tela.height() * ppp).round().max(1.0) as usize;
            let chave_filtro = (dst_w, dst_h, cfg.grade_lcd, cfg.scanlines);
            if let Some(s) = self.sessao.as_mut() {
                if s.filtro_chave != chave_filtro || s.filtro_textura.is_none() {
                    let px = filter_pixels(dst_w, dst_h, w, h, cfg.grade_lcd, cfg.scanlines);
                    let pixels: Vec<Color32> = px
                        .iter()
                        .map(|&v| Color32::from_rgba_unmultiplied(0, 0, 0, (v >> 24) as u8))
                        .collect();
                    let img = egui::ColorImage::new([dst_w, dst_h], pixels);
                    match &mut s.filtro_textura {
                        Some(tex) => tex.set(img, egui::TextureOptions::NEAREST),
                        None => {
                            s.filtro_textura = Some(ui.ctx().load_texture(
                                "filtro-lcd",
                                img,
                                egui::TextureOptions::NEAREST,
                            ));
                        }
                    }
                    s.filtro_chave = chave_filtro;
                }
                if let Some(tex) = &s.filtro_textura {
                    p.image(
                        tex.id(),
                        tela,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            }
        }
        if pausado && self.painel_jogo.is_none() {
            p.rect_filled(tela, 6.0, Color32::from_rgba_unmultiplied(43, 34, 74, 110));
            let pil = Rect::from_center_size(tela.center(), Vec2::new(150.0, 44.0));
            p.rect_filled(pil, 22.0, pal().card);
            p.text(pil.center(), Align2::CENTER_CENTER, "❚❚  Pausado",
                FontId::proportional(16.0), pal().titulo);
        }
        let analogico = if cfg.direcional == TipoDirecional::Analogico {
            let mut pontos: Vec<Pos2> = self.toques.values().copied().collect();
            ui.ctx().input(|i| {
                if i.pointer.primary_down() {
                    if let Some(pos) = i.pointer.interact_pos() {
                        pontos.push(pos);
                    }
                }
            });
            vetor_analogico(&pontos, &layout)
        } else {
            None
        };
        if cfg.crt > 0 { desenhar_crt(&p, tela, cfg.crt); }
        if touch_ativo || self.editando {
            desenhar_controles(&p, &layout, &input, &cfg, analogico);
        }
        match self.painel_jogo {
            Some(PainelJogo::Menu) => self.menu_do_jogo(ui, area, pausado),
            Some(PainelJogo::Estados) => self.painel_estados(ui, area),
            Some(PainelJogo::Cheats) => self.painel_cheats(ui, area),
            Some(PainelJogo::Ajustes) => self.painel_ajustes_jogo(ui, area),
            Some(PainelJogo::Rewind) => self.painel_rewind(ui, area),
            None => {}
        }
        if self.editando {
            self.editor_layout(ui, area, &layout, paisagem, sistema);
        }
        if self.confirmacao.is_some() {
            self.dialogo_confirmacao(ui, area);
        }
        if self.dialogo_sair {
            self.dialogo_sair(ui, area);
        }
        let toast_texto = match &self.toast {
            Some((texto, quando)) if quando.elapsed() < Duration::from_secs(4) => {
                Some(texto.clone())
            }
            _ => None,
        };
        if let Some(texto) = toast_texto {
            let galley = p.layout(texto, FontId::proportional(13.5), pal().titulo,
                area.width() - 64.0);
            let caixa = Rect::from_center_size(
                Pos2::new(area.center().x, area.bottom() - 34.0),
                Vec2::new(galley.size().x + 32.0, galley.size().y + 18.0),
            );
            p.rect_filled(caixa.translate(Vec2::new(0.0, 3.0)), 16.0,
                Color32::from_black_alpha(40));
            p.rect_filled(caixa, 16.0, pal().card);
            p.rect_stroke(caixa, 16.0, Stroke::new(1.0_f32, pal().lavanda_clara),
                StrokeKind::Inside);
            p.galley(Pos2::new(caixa.center().x - galley.size().x / 2.0,
                caixa.top() + 9.0), galley, pal().titulo);
        } else if !aviso.is_empty() {
            p.text(
                Pos2::new(area.center().x, area.bottom() - 16.0),
                Align2::CENTER_CENTER,
                aviso,
                FontId::proportional(12.0),
                pal().perigo,
            );
        }
    }
}
