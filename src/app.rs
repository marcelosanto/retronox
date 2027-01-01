//! App: estado geral, abertura de jogos e desenho das telas.

use crate::{saf, capas_locais, persistencia, util};
use crate::sessao::{RomInfo, Sessao, chave_rom, nome_com_extensao, abrir_sessao, caminho_estado, caminho_miniatura, aplicar_cheats, gravar_save};
use crate::controles::{Botao, Perfil, carregar_layouts, salvar_layouts, carregar_teclas, salvar_teclas};
use crate::biblioteca::{BuscaCapa, PastaCache, listar_roms, listar_roms_saf};
use crate::ajustes::{Ajustes, Escala, FiltroTextura, Moldura, SkinBotoes, Tema, TipoDirecional};
use crate::tema::{pal, definir_paleta};
use capixaba_emu::{make_system_arc, Input};
use capixaba_frontend::cheats::CheatEntry;
use capixaba_frontend::covers::CoverManager;
use capixaba_frontend::cheats;
use eframe::egui::{self, Pos2, Vec2};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Painel aberto sobre o jogo (congela a emulação, igual ao
/// menu ☰ de antes; o rewind roda só enquanto segura o botão).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PainelJogo {
    Menu,
    Estados,
    Cheats,
    Ajustes,
    Rewind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Confirmacao {
    SobrescreverSlot(u8),
    CarregarSlot(u8),
    ApagarSlot(u8),
    /// Ligar (true) ou desligar (false) o hardcore: reinicia.
    Hardcore(bool),
    Reiniciar,
    ApagarConfigJogo,
    RestaurarPadrao,
}

pub(crate) struct SlotInfo {
    pub(crate) slot: u8,
    pub(crate) existe: bool,
    pub(crate) tamanho: u64,
    pub(crate) modificado: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aba {
    Inicio,
    Biblioteca,
    Ajustes,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Filtro {
    Todos,
    Favoritos,
    Recentes,
}

/// O que o voltar do Android faz, conforme a tela. A
/// MainActivity intercepta o voltar (não fecha a Activity) e
/// avisa via voltar.txt; a decisão mora aqui, testável.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AcaoVoltar {
    /// Diálogo "Sair do jogo?" aberto: voltar = continuar.
    FecharDialogoSair,
    FecharPainel,
    SairEditor,
    /// Jogando: abre o diálogo (nunca sai direto).
    PedirSair,
    FecharBuscaCapa,
    FecharSeletorPasta,
    FecharBusca,
    VoltarInicio,
    /// Home (Início, nada aberto): aí sim fecha o app.
    FecharApp,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct EstadoVoltar {
    pub(crate) jogando: bool,
    pub(crate) dialogo_sair: bool,
    pub(crate) painel_aberto: bool,
    pub(crate) editando: bool,
    pub(crate) busca_capa: bool,
    pub(crate) escolhendo_pasta: bool,
    pub(crate) busca_aberta: bool,
    pub(crate) aba_inicio: bool,
}

pub(crate) fn decidir_voltar(e: EstadoVoltar) -> AcaoVoltar {
    if e.jogando && e.dialogo_sair {
        AcaoVoltar::FecharDialogoSair
    } else if e.jogando && e.painel_aberto {
        AcaoVoltar::FecharPainel
    } else if e.editando {
        AcaoVoltar::SairEditor
    } else if e.jogando {
        AcaoVoltar::PedirSair
    } else if e.busca_capa {
        AcaoVoltar::FecharBuscaCapa
    } else if e.escolhendo_pasta {
        AcaoVoltar::FecharSeletorPasta
    } else if e.busca_aberta {
        AcaoVoltar::FecharBusca
    } else if !e.aba_inicio {
        AcaoVoltar::VoltarInicio
    } else {
        AcaoVoltar::FecharApp
    }
}

pub struct App {
    pub(crate) roms_dir: PathBuf,
    pub(crate) pasta_padrao: PathBuf,
    pub(crate) escolhendo_pasta: bool,
    pub(crate) pasta_atual: PathBuf,
    pub(crate) pasta_cache: Option<PastaCache>,
    pub(crate) erro_pasta: String,
    /// Pasta concedida pelo seletor do Android (SAF): URI da
    /// árvore + nome amigável pra UI (nunca path cru).
    pub(crate) privacidade: bool,
    pub(crate) pasta_saf: Option<(String, String)>,
    #[cfg(target_os = "android")]
    pub(crate) aguardando_saf: bool,
    pub(crate) recarregando_saf: Option<std::thread::JoinHandle<(String, Result<Vec<RomInfo>, String>)>>,
    #[cfg(not(target_os = "android"))]
    pub(crate) seletor_desktop: Option<std::thread::JoinHandle<Option<PathBuf>>>,
    pub(crate) cache_dir: PathBuf,
    pub(crate) roms: Vec<RomInfo>,
    pub(crate) busca: String,
    pub(crate) busca_aberta: bool,
    pub(crate) covers: Option<CoverManager>,
    pub(crate) locais: capas_locais::Locais,
    pub(crate) texturas_capa: HashMap<PathBuf, egui::TextureHandle>,
    pub(crate) capas_falhas: HashSet<PathBuf>,
    pub(crate) capas_sem: HashSet<PathBuf>,
    pub(crate) capas_pedidas: HashSet<PathBuf>,
    pub(crate) busca_capa: Option<BuscaCapa>,
    pub(crate) sessao: Option<Sessao>,
    pub(crate) toques: HashMap<u64, Pos2>,
    pub(crate) forcar_touch: bool,
    pub(crate) layouts: HashMap<(bool, String), Perfil>,
    pub(crate) editando: bool,
    pub(crate) painel_jogo: Option<PainelJogo>,
    /// Configurações globais + por jogo (sobrescreve o global).
    pub(crate) cfg_global: Ajustes,
    pub(crate) cfg_jogo: Option<Ajustes>,
    pub(crate) escopo_jogo: bool,
    pub(crate) confirmacao: Option<Confirmacao>,
    /// Diálogo "Sair do jogo?" (proteção contra voltar por descuido).
    pub(crate) dialogo_sair: bool,
    /// Quando o voltar do Android (voltar.txt) foi consumido:
    /// se o mesmo toque também virar BrowserBack/Esc no egui,
    /// ignora por ~500 ms (senão o diálogo abre e fecha).
    pub(crate) ultimo_voltar_android: Option<Instant>,
    pub(crate) previa_textura: Option<egui::TextureHandle>,
    pub(crate) previa_overlay: Option<egui::TextureHandle>,
    pub(crate) previa_chave: String,
    pub(crate) slots: Vec<SlotInfo>,
    pub(crate) slot_texturas: HashMap<u8, egui::TextureHandle>,
    pub(crate) novo_cheat_nome: String,
    pub(crate) novo_cheat_codigo: String,
    pub(crate) toast: Option<(String, Instant)>,
    /// Input do quadro anterior, pra detectar a borda dos
    /// combos Select+... sem repetir enquanto segura.
    pub(crate) combo_anterior: Input,
    pub(crate) rewind_ultimo_pop: Instant,
    pub(crate) selecionado: Option<Botao>,
    pub(crate) arrasto: Option<(u64, Botao, Vec2)>,
    pub(crate) pontos_anteriores: HashSet<u64>,
    pub(crate) mensagem: String,
    pub(crate) frames: u32,
    pub(crate) aba: Aba,
    pub(crate) filtro: Filtro,
    pub(crate) favoritos: HashSet<String>,
    /// (timestamp unix, chave da ROM), mais recente primeiro.
    pub(crate) recentes: Vec<(u64, String)>,
    #[cfg(not(target_os = "android"))]
    pub(crate) controle: crate::controle_desktop::Controle,
    /// Teclas remapeadas [cima,baixo,esq,dir,A,B,L,R,Start,Select]
    pub(crate) teclas: [egui::Key; 10],
    pub(crate) remapeando: Option<usize>,
}


impl App {
    pub fn novo(roms_dir: PathBuf, cache_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&roms_dir);
        let _ = std::fs::create_dir_all(&cache_dir);
        // Voltar/pausa de sessão anterior não podem disparar ao abrir.
        let _ = saf::consumir_voltar(&cache_dir);
        let _ = saf::consumir_pausa(&cache_dir);
        let layouts = carregar_layouts(&cache_dir);
        let favoritos: HashSet<String> =
            std::fs::read_to_string(cache_dir.join("favoritos.txt"))
                .map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
                .unwrap_or_default();
        let recentes: Vec<(u64, String)> =
            std::fs::read_to_string(cache_dir.join("recentes.txt"))
                .map(|t| {
                    t.lines()
                        .filter_map(|l| {
                            let (ts, chave) = l.split_once('|')?;
                            Some((ts.trim().parse().ok()?, chave.trim().to_string()))
                        })
                        .collect()
                })
                .unwrap_or_default();
        // Pasta de ROMs escolhida pelo usuário (persistida);
        // sem escolha, vale a pasta externa do app.
        let pasta_escolhida = std::fs::read_to_string(cache_dir.join("pasta-roms.txt"))
            .ok()
            .map(|t| PathBuf::from(t))
            .filter(|p| p.is_dir());
        let pasta_padrao = roms_dir.clone();
        let roms_dir = pasta_escolhida.unwrap_or(roms_dir);
        let pasta_atual = roms_dir.clone();
        // Pasta concedida pelo SAF numa sessão anterior (a
        // permissão persistida é do Android; aqui só a URI+nome).
        #[cfg(not(target_os = "android"))]
        let pasta_saf = None;
        #[cfg(target_os = "android")]
        let pasta_saf = std::fs::read_to_string(cache_dir.join("pasta-saf.txt"))
            .ok()
            .and_then(|t| {
                let mut linhas = t.lines();
                let uri = linhas.next()?.trim().to_string();
                let nome = linhas.next().unwrap_or("Pasta de jogos").trim().to_string();
                (!uri.is_empty()).then_some((uri, nome))
            });
        let cfg_global = Ajustes::carregar(&cache_dir.join("configuracoes.txt"))
            .unwrap_or_default();
        let teclas = carregar_teclas(&cache_dir);
        let mut app = Self {
            roms_dir,
            pasta_padrao,
            escolhendo_pasta: false,
            pasta_atual,
            pasta_cache: None,
            erro_pasta: String::new(),
            privacidade: false,
            pasta_saf,
            #[cfg(target_os = "android")]
            aguardando_saf: false,
            recarregando_saf: None,
            #[cfg(not(target_os = "android"))]
            seletor_desktop: None,
            cache_dir,
            roms: Vec::new(),
            busca: String::new(),
            busca_aberta: false,
            covers: None,
            locais: Default::default(),
            texturas_capa: HashMap::new(),
            capas_falhas: HashSet::new(),
            capas_sem: HashSet::new(),
            capas_pedidas: HashSet::new(),
            busca_capa: None,
            sessao: None,
            toques: HashMap::new(),
            forcar_touch: false,
            layouts,
            editando: false,
            painel_jogo: None,
            cfg_global,
            cfg_jogo: None,
            escopo_jogo: false,
            confirmacao: None,
            dialogo_sair: false,
            ultimo_voltar_android: None,
            previa_textura: None,
            previa_overlay: None,
            previa_chave: String::new(),
            slots: Vec::new(),
            slot_texturas: HashMap::new(),
            novo_cheat_nome: String::new(),
            novo_cheat_codigo: String::new(),
            toast: None,
            combo_anterior: Input::default(),
            rewind_ultimo_pop: Instant::now(),
            selecionado: None,
            arrasto: None,
            pontos_anteriores: HashSet::new(),
            mensagem: String::new(),
            frames: 0,
            aba: Aba::Inicio,
            filtro: Filtro::Todos,
            favoritos,
            recentes,
            #[cfg(not(target_os = "android"))]
            controle: crate::controle_desktop::Controle::novo(),
            teclas,
            remapeando: None,
        };
        app.recarregar();
        app
    }

    pub fn com_touch(mut self, ativo: bool) -> Self {
        self.forcar_touch = ativo;
        self
    }

    /// Toque aparece só no Android (ou com `--touch`) e some quando
    /// há controle físico conectado.
    pub(crate) fn mostrar_touch(&self) -> bool {
        let base = cfg!(target_os = "android") || self.forcar_touch;
        if !base {
            return false;
        }
        #[cfg(target_os = "android")]
        if saf::ler_controle() & (1 << 16) != 0 {
            return false;
        }
        #[cfg(not(target_os = "android"))]
        if self.controle.conectado() {
            return false;
        }
        true
    }

    pub(crate) fn recarregar(&mut self) {
        self.locais = Default::default();
        if let Some((uri, nome)) = self.pasta_saf.clone() {
            if self.recarregando_saf.is_none() {
                self.recarregando_saf = Some(std::thread::spawn(move || {
                    let res = listar_roms_saf(&uri);
                    (nome, res)
                }));
            }
            return;
        }
        self.roms = listar_roms(&self.roms_dir);
    }

    pub(crate) fn verificar_recarregamento_saf(&mut self) {
        if self.recarregando_saf.as_ref().is_some_and(|t| t.is_finished()) {
            if let Some(handle) = self.recarregando_saf.take() {
                if let Ok((nome, res)) = handle.join() {
                    match res {
                        Ok(roms) => {
                            self.roms = roms;
                        }
                        Err(e) => {
                            // Permissão revogada/pasta sumiu: avisa e cai
                            // pra pasta do app sem apagar a escolha.
                            self.mensagem = format!(
                                "Não consegui ler a pasta \"{nome}\" ({e}). Mostrando a pasta do app."
                            );
                            self.roms = listar_roms(&self.roms_dir);
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn nome_pasta_atual(&self) -> String {
        if let Some((_, nome)) = &self.pasta_saf {
            return nome.clone();
        }
        if self.roms_dir == self.pasta_padrao {
            "Pasta do app".to_string()
        } else {
            self.roms_dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Pasta de jogos".to_string())
        }
    }

    #[cfg(not(target_os = "android"))]
    pub(crate) fn selecionar_pasta(&mut self) {
        if self.seletor_desktop.is_some() {
            return;
        }
        let atual = self.roms_dir.clone();
        self.seletor_desktop = Some(std::thread::spawn(move || {
            let mut dialogo = rfd::FileDialog::new().set_title("Escolher pasta de jogos");
            if atual.is_dir() {
                dialogo = dialogo.set_directory(atual);
            }
            dialogo.pick_folder()
        }));
    }

    #[cfg(not(target_os = "android"))]
    pub(crate) fn verificar_pasta_desktop(&mut self) {
        if self.seletor_desktop.as_ref().is_some_and(|t| t.is_finished()) {
            if let Some(handle) = self.seletor_desktop.take() {
                match handle.join() {
                    Ok(Some(pasta)) => {
                        if let Err(e) = self.usar_pasta_local(pasta) {
                            self.mensagem = e;
                        }
                    }
                    Ok(None) => {} // Cancelamento preserva a biblioteca.
                    Err(_) => self.mensagem = "Falha ao abrir o seletor de pastas.".into(),
                }
            }
        }
    }

    pub(crate) fn usar_pasta_local(&mut self, pasta: PathBuf) -> Result<(), String> {
        std::fs::read_dir(&pasta).map_err(|e| format!("Não consegui ler esta pasta ({e})."))?;
        let texto = pasta.to_str().ok_or("O caminho da pasta não é UTF-8.")?;
        capixaba_frontend::write_atomic(&self.cache_dir.join("pasta-roms.txt"), texto.as_bytes())
            .map_err(|e| format!("Não consegui salvar a escolha da pasta ({e})."))?;
        self.pasta_saf = None;
        #[cfg(target_os = "android")]
        let _ = std::fs::remove_file(self.cache_dir.join("pasta-saf.txt"));
        self.pasta_atual = pasta.clone();
        self.pasta_cache = None;
        self.roms_dir = pasta;
        self.texturas_capa.clear();
        self.capas_falhas.clear();
        self.capas_sem.clear();
        self.capas_pedidas.clear();
        self.busca.clear();
        self.escolhendo_pasta = false;
        self.mensagem.clear();
        self.recarregar();
        Ok(())
    }

    #[cfg(target_os = "android")]
    pub(crate) fn selecionar_pasta(&mut self) {
        match saf::abrir_seletor() {
            Ok(()) => {
                self.aguardando_saf = true;
                self.mensagem.clear();
            }
            Err(e) => {
                // Falha do JNI: alternativa é o navegador
                // interno de pastas locais.
                self.mensagem = e;
                self.abrir_seletor_pasta();
            }
        }
    }

    /// Resultado do seletor do Android, quando a pessoa volta.
    #[cfg(target_os = "android")]
    pub(crate) fn verificar_resultado_saf(&mut self) {
        if !self.aguardando_saf {
            return;
        }
        let Some(resultado) = saf::consumir_resultado(&self.cache_dir) else {
            return;
        };
        self.aguardando_saf = false;
        match resultado {
            saf::ResultadoSaf::Selecionada(uri, nome) => {
                let _ = capixaba_frontend::write_atomic(
                    &self.cache_dir.join("pasta-saf.txt"),
                    format!("{uri}\n{nome}").as_bytes(),
                );
                self.pasta_saf = Some((uri, nome));
                self.texturas_capa.clear();
                self.capas_falhas.clear();
                self.capas_sem.clear();
                self.capas_pedidas.clear();
                self.busca.clear();
                self.escolhendo_pasta = false;
                self.mensagem.clear();
                self.recarregar();
            }
            saf::ResultadoSaf::Cancelado => {}
            saf::ResultadoSaf::Erro(e) => self.mensagem = e,
        }
    }

    pub(crate) fn gerenciador_capas(&mut self) -> &mut CoverManager {
        self.covers.get_or_insert_with(|| {
            // Fetcher próprio (ureq + rustls, TLS puro em Rust):
            // NativeActivity não tem Java pra HTTPS do sistema.
            // O Agent é construído uma vez para reutilizar pool/TLS.
            let mut cfg = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(15)));
            if let Ok(proxy) = std::env::var("https_proxy")
                .or_else(|_| std::env::var("HTTPS_PROXY"))
            {
                if let Ok(p) = ureq::Proxy::new(&proxy) {
                    cfg = cfg.proxy(Some(p));
                }
            }
            let agente: ureq::Agent = cfg.build().into();
            let fetch: capixaba_frontend::covers::Fetcher = Arc::new(move |url: &str| {
                let mut resp = match agente.get(url).call() {
                    Ok(r) => r,
                    Err(e) => {
                        eprintln!("capa fetch {url}: {e}");
                        return None;
                    }
                };
                if resp.status().as_u16() != 200 {
                    return None;
                }
                resp.body_mut()
                    .with_config()
                    .limit(8 * 1024 * 1024)
                    .read_to_vec()
                    .ok()
            });
            CoverManager::with_fetcher(self.cache_dir.join("capas"), fetch)
        })
    }

    pub(crate) fn caminho_cfg_global(&self) -> PathBuf {
        self.cache_dir.join("configuracoes.txt")
    }

    pub(crate) fn caminho_cfg_jogo(&self, chave: &str) -> PathBuf {
        self.cache_dir
            .join("config-por-jogo")
            .join(format!("{}.txt", util::hash_chave(chave)))
    }

    /// Configuração vigente: por jogo quando existe, senão global.
    pub(crate) fn cfg(&self) -> Ajustes {
        self.cfg_jogo.unwrap_or(self.cfg_global)
    }

    pub(crate) fn salvar_cfg_global(&self) {
        self.cfg_global.salvar(&self.caminho_cfg_global());
    }

    pub(crate) fn salvar_cfg_jogo(&self) {
        if let (Some(cfg), Some(s)) = (self.cfg_jogo, self.sessao.as_ref()) {
            cfg.salvar(&self.caminho_cfg_jogo(&s.chave));
        }
    }

    pub(crate) fn avisar(&mut self, texto: impl Into<String>) {
        self.toast = Some((texto.into(), Instant::now()));
    }

    pub(crate) fn abrir(&mut self, rom: &RomInfo) {
        let chave = chave_rom(rom);
        self.cfg_jogo = Ajustes::carregar(&self.caminho_cfg_jogo(&chave));
        self.escopo_jogo = false;
        let mut cfg = self.cfg();
        if self.cfg_jogo.is_none() {
            cfg.hardcore = false; // hardcore só existe por jogo
        }
        match abrir_sessao(rom, &self.cache_dir, &cfg) {
            Ok(sessao) => {
                self.mensagem.clear();
                self.registrar_jogado(rom);
                let aviso = sessao.aviso.clone();
                self.sessao = Some(sessao);
                self.painel_jogo = None;
                self.confirmacao = None;
                self.combo_anterior = Input::default();
                self.slot_texturas.clear();
                if !aviso.is_empty() {
                    self.avisar(aviso);
                }
            }
            Err(e) => {
                self.cfg_jogo = None;
                self.mensagem = e;
            }
        }
    }

    /// "Continuar jogando"/Recentes: último jogo persistido.
    pub(crate) fn registrar_jogado(&mut self, rom: &RomInfo) {
        let chave = chave_rom(rom);
        let agora = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.recentes.retain(|(_, c)| *c != chave);
        self.recentes.insert(0, (agora, chave));
        self.recentes.truncate(24);
        let texto: String = self
            .recentes
            .iter()
            .map(|(ts, c)| format!("{ts}|{c}\n"))
            .collect();
        let _ = std::fs::create_dir_all(&self.cache_dir);
        let _ = capixaba_frontend::write_atomic(
            &self.cache_dir.join("recentes.txt"),
            texto.as_bytes(),
        );
    }

    pub(crate) fn alternar_favorito(&mut self, rom: &RomInfo) {
        let chave = chave_rom(rom);
        if !self.favoritos.remove(&chave) {
            self.favoritos.insert(chave);
        }
        let mut lista: Vec<&String> = self.favoritos.iter().collect();
        lista.sort();
        let texto: String = lista.iter().map(|c| format!("{c}\n")).collect();
        let _ = std::fs::create_dir_all(&self.cache_dir);
        let _ = capixaba_frontend::write_atomic(
            &self.cache_dir.join("favoritos.txt"),
            texto.as_bytes(),
        );
    }

    pub(crate) fn ultimo_jogado(&self) -> Option<(RomInfo, u64)> {
        self.recentes.iter().find_map(|(ts, chave)| {
            self.roms
                .iter()
                .find(|r| chave_rom(r) == *chave)
                .map(|r| (r.clone(), *ts))
        })
    }

    pub fn abrir_primeiro(&mut self) {
        if let Some(rom) = self.roms.first().cloned() {
            self.abrir(&rom);
        }
    }

    pub fn preparar_teste_video(&mut self, escala: Escala) {
        self.cfg_global.escala = escala;
        if let Some(cfg) = self.cfg_jogo.as_mut() {
            cfg.escala = escala;
        }
        self.rodar_quadros_teste(240);
    }

    pub fn abrir_seletor_pasta(&mut self) {
        self.escolhendo_pasta = true;
        self.pasta_atual = self.roms_dir.clone();
        self.pasta_cache = None;
    }

    pub fn abrir_ajustes(&mut self) {
        self.aba = Aba::Ajustes;
    }

    pub fn abrir_editor(&mut self) {
        self.editando = true;
        self.selecionado = Some(Botao::A);
    }

    /// Proteção ao sair: voltar/gesto/menu durante a partida
    /// não sai direto — pergunta antes (salvar estado e sair /
    /// sair sem salvar / continuar jogando).
    pub(crate) fn pedir_sair(&mut self) {
        if self.sessao.is_some() {
            self.painel_jogo = None;
            self.editando = false;
            self.confirmacao = None;
            self.dialogo_sair = true;
        }
    }

    pub(crate) fn fechar_sessao(&mut self) {
        self.dialogo_sair = false;
        self.editando = false;
        self.arrasto = None;
        self.painel_jogo = None;
        self.confirmacao = None;
        self.escopo_jogo = false;
        if let Some(mut s) = self.sessao.take() {
            gravar_save(&mut s, true);
        }
        self.cfg_jogo = None;
    }

    pub fn abrir_menu_jogo(&mut self) {
        self.rodar_quadros_teste(240);
        self.painel_jogo = Some(PainelJogo::Menu);
    }

    pub(crate) fn rodar_quadros_teste(&mut self, quadros: u32) {
        if let Some(s) = self.sessao.as_mut() {
            for _ in 0..quadros {
                s.sys.run_frame();
            }
            s.sys.discard_audio();
            s.fps = 59.7;
        }
    }

    pub fn abrir_estados_teste(&mut self) {
        if let Some(s) = self.sessao.as_mut() {
            for _ in 0..180 {
                s.sys.run_frame();
            }
            s.sys.discard_audio();
        }
        self.salvar_estado(1);
        if let Some(s) = self.sessao.as_mut() {
            for _ in 0..240 {
                s.sys.run_frame();
            }
            s.sys.discard_audio();
        }
        self.salvar_estado(3);
        self.toast = None;
        self.painel_jogo = Some(PainelJogo::Estados);
        self.recarregar_slots();
    }

    pub fn abrir_cheats_teste(&mut self) {
        self.rodar_quadros_teste(240);
        self.painel_jogo = Some(PainelJogo::Cheats);
    }

    pub fn definir_tema_teste(&mut self, escuro: bool) {
        self.cfg_global.tema = if escuro { Tema::Escuro } else { Tema::Claro };
    }

    pub fn abrir_busca_teste(&mut self, texto: &str) {
        self.busca_aberta = true;
        self.busca = texto.to_owned();
    }

    pub fn abrir_sair_teste(&mut self) {
        self.rodar_quadros_teste(240);
        self.pedir_sair();
    }

    pub fn preparar_previa_teste(&mut self) {
        self.cfg_global.grade_lcd = 42;
        self.cfg_global.scanlines = 36;
        self.cfg_global.ghosting = 55;
        self.cfg_global.perfil_cor = capixaba_frontend::color::ColorProfile::Gba;
        self.cfg_global.saturacao = 145;
        self.cfg_global.escala = Escala::Preencher;
        self.cfg_global.filtro = FiltroTextura::Bilinear;
        self.aba = Aba::Ajustes;
    }

    pub fn preparar_atalhos_teste(&mut self) {
        self.rodar_quadros_teste(240);
        self.processar_atalhos(Input { select: true, r: true, ..Default::default() });
    }

    pub fn preparar_analogico_teste(&mut self) {
        self.cfg_global.direcional = TipoDirecional::Analogico;
        self.cfg_global.skin_botoes = SkinBotoes::Verde;
        self.rodar_quadros_teste(240);
    }

    pub fn preparar_crt_teste(&mut self) {
        self.cfg_global.crt = 80;
        self.cfg_global.moldura = Moldura::Colorida;
        self.rodar_quadros_teste(240);
    }
    pub fn abrir_ajustes_jogo(&mut self) {
        self.rodar_quadros_teste(240);
        self.painel_jogo = Some(PainelJogo::Ajustes);
    }


    pub(crate) fn rom_info_da_sessao(&self) -> Option<RomInfo> {
        let s = self.sessao.as_ref()?;
        Some(RomInfo {
            capa: None,
            path: s.rom_path.clone(),
            nome: s.nome.clone(),
            sistema: s.sistema,
            saf: s.saf.clone(),
        })
    }

    pub(crate) fn recarregar_slots(&mut self) {
        let (Some(rom), Some(s)) = (self.rom_info_da_sessao(), self.sessao.as_ref()) else {
            self.slots.clear();
            return;
        };
        let chave = s.chave.clone();
        self.slots = (1..=8u8)
            .map(|slot| {
                let caminho = caminho_estado(&self.cache_dir, &rom, &chave, slot);
                match std::fs::metadata(&caminho) {
                    Ok(meta) => SlotInfo {
                        slot,
                        existe: true,
                        tamanho: meta.len(),
                        modificado: meta
                            .modified()
                            .ok()
                            .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_secs()),
                    },
                    Err(_) => SlotInfo { slot, existe: false, tamanho: 0, modificado: None },
                }
            })
            .collect();
    }

    /// Salva o estado no slot (com miniatura PNG). Nunca toca
    /// no .sav além da gravação normal protegida.
    pub(crate) fn salvar_estado(&mut self, slot: u8) {
        let (Some(rom), Some(s)) = (self.rom_info_da_sessao(), self.sessao.as_ref()) else {
            return;
        };
        let chave = s.chave.clone();
        let caminho = caminho_estado(&self.cache_dir, &rom, &chave, slot);
        let miniatura = caminho_miniatura(&self.cache_dir, &rom, &chave, slot);
        let Some(s) = self.sessao.as_mut() else { return };
        gravar_save(s, true);
        let dados = s.sys.save_state();
        let (w, h) = (s.sys.width(), s.sys.height());
        let pixels: Vec<u32> = s.sys.framebuffer().to_vec();
        if let Some(pai) = caminho.parent() {
            let _ = std::fs::create_dir_all(pai);
        }
        if capixaba_frontend::write_atomic(&caminho, &dados).is_err() {
            self.avisar(format!("Não consegui salvar o estado no slot {slot}"));
            return;
        }
        util::escrever_png(&miniatura, w, h, &pixels);
        self.slot_texturas.remove(&slot);
        // Lembra o último slot usado no escopo vigente.
        if self.cfg_jogo.is_some() {
            if let Some(cfg) = self.cfg_jogo.as_mut() {
                cfg.slot = slot;
            }
            self.salvar_cfg_jogo();
        } else {
            self.cfg_global.slot = slot;
            self.salvar_cfg_global();
        }
        self.recarregar_slots();
        self.avisar(format!("Estado salvo no slot {slot}"));
    }

    /// Carrega o estado do slot preservando a bateria atual
    /// (o .sav não reverte). Estado de outra ROM/corrompido é
    /// recusado pelo core e nada muda.
    pub(crate) fn carregar_estado(&mut self, slot: u8) {
        let (Some(rom), Some(s)) = (self.rom_info_da_sessao(), self.sessao.as_ref()) else {
            return;
        };
        if s.hardcore {
            self.avisar("Hardcore: carregar estado bloqueado");
            return;
        }
        let chave = s.chave.clone();
        let caminho = caminho_estado(&self.cache_dir, &rom, &chave, slot);
        let dados = match std::fs::read(&caminho) {
            Ok(d) => d,
            Err(_) => {
                self.avisar(format!("Slot {slot} vazio"));
                return;
            }
        };
        let Some(s) = self.sessao.as_mut() else { return };
        gravar_save(s, true);
        if !persistencia::restaurar(s.sys.as_mut(), &dados) {
            self.avisar(
                "Estado inválido ou de outra ROM — nada foi carregado",
            );
            return;
        }
        s.sys.set_input(Input::default());
        s.sys.run_frame();
        s.sys.discard_audio();
        s.ghost_prev.clear();
        s.rewind_ring.clear();
        s.rewind_bytes = 0;
        s.rewind_desde = 0;
        s.fb_sujo = true;
        self.painel_jogo = None;
        self.avisar(format!("Estado {slot} carregado"));
    }

    pub(crate) fn apagar_estado(&mut self, slot: u8) {
        let (Some(rom), Some(s)) = (self.rom_info_da_sessao(), self.sessao.as_ref()) else {
            return;
        };
        let chave = s.chave.clone();
        let _ = std::fs::remove_file(caminho_estado(&self.cache_dir, &rom, &chave, slot));
        let _ = std::fs::remove_file(caminho_miniatura(&self.cache_dir, &rom, &chave, slot));
        self.slot_texturas.remove(&slot);
        self.recarregar_slots();
        self.avisar(format!("Slot {slot} apagado"));
    }


    pub(crate) fn persistir_cheats_ligados(&self) {
        let Some(s) = self.sessao.as_ref() else { return };
        match &s.saf {
            None => {
                let _ = cheats::save_enabled(&s.rom_path, &s.cheats);
            }
            Some(_) => {
                let caminho = self
                    .cache_dir
                    .join("cheats-ligados")
                    .join(format!("{}.txt", util::hash_chave(&s.chave)));
                let nomes: Vec<&str> = s
                    .cheats
                    .iter()
                    .filter(|c| c.on)
                    .map(|c| c.name.as_str())
                    .collect();
                if nomes.is_empty() {
                    let _ = std::fs::remove_file(&caminho);
                } else {
                    if let Some(pai) = caminho.parent() {
                        let _ = std::fs::create_dir_all(pai);
                    }
                    let _ = capixaba_frontend::write_atomic(&caminho, nomes.join("\n").as_bytes());
                }
            }
        }
    }

    /// Liga/desliga um cheat. Antes do primeiro ligado da
    /// sessão, guarda `.sav.antes-cheat` (ponto de retorno).
    pub(crate) fn alternar_cheat(&mut self, indice: usize) {
        let Some(s) = self.sessao.as_mut() else { return };
        if s.hardcore {
            self.avisar("Hardcore: cheats bloqueados");
            return;
        }
        let Some(entry) = s.cheats.get(indice) else { return };
        let ligando = !entry.on;
        if ligando && !s.cheat_backup_done {
            gravar_save(s, true);
            let bytes = match &s.saf {
                None => std::fs::read(s.rom_path.with_extension("sav"))
                    .unwrap_or_else(|_| s.sys.save_ram().to_vec()),
                Some(_) => s.sys.save_ram().to_vec(),
            };
            if !bytes.is_empty() {
                let ok = match &s.saf {
                    None => {
                        let backup = s.rom_path.with_extension("sav.antes-cheat");
                        capixaba_frontend::write_atomic(&backup, &bytes).is_ok()
                    }
                    Some(saf_rom) => {
                        let nome = nome_com_extensao(&saf_rom.arquivo, "sav.antes-cheat");
                        let existente = saf::listar_filhos(&saf_rom.tree_uri, &saf_rom.parent_doc_id).ok().and_then(|itens| {
                            itens
                                .iter()
                                .find(|i| {
                                    !i.eh_pasta()
                                        && i.parent_doc_id == saf_rom.parent_doc_id
                                        && i.nome.eq_ignore_ascii_case(&nome)
                                })
                                .and_then(|i| {
                                    saf::uri_documento(&saf_rom.tree_uri, &i.doc_id).ok()
                                })
                        });
                        let uri = existente.or_else(|| {
                            saf::criar(
                                &saf_rom.tree_uri,
                                &saf_rom.parent_doc_id,
                                "application/octet-stream",
                                &nome,
                            )
                            .ok()
                        });
                        uri.map(|u| saf::escrever(&u, &bytes).is_ok()).unwrap_or(false)
                    }
                };
                if ok {
                    self.avisar("Backup do save guardado (.antes-cheat)");
                }
            }
            if let Some(s) = self.sessao.as_mut() {
                s.cheat_backup_done = true;
            }
        }
        let Some(s) = self.sessao.as_mut() else { return };
        if let Some(entry) = s.cheats.get_mut(indice) {
            entry.on = ligando;
        }
        aplicar_cheats(s.sys.as_mut(), &s.cheats, s.hardcore);
        self.persistir_cheats_ligados();
    }

    /// Adiciona cheat manual (nome + código), validado pelo
    /// core e persistido no `.cheats` ao lado da ROM (local)
    /// ou no cache (SAF).
    pub(crate) fn adicionar_cheat(&mut self) {
        let nome = self.novo_cheat_nome.trim().to_string();
        let codigo_bruto = self.novo_cheat_codigo.trim().to_string();
        let Some(s) = self.sessao.as_mut() else { return };
        if s.hardcore {
            self.avisar("Hardcore: cheats bloqueados");
            return;
        }
        if nome.is_empty() || codigo_bruto.is_empty() {
            self.avisar("Preencha nome e código do cheat");
            return;
        }
        let Some(codigo) = cheats::normalize_code(&codigo_bruto, s.kind) else {
            self.avisar("Código em formato não suportado pra este sistema");
            return;
        };
        if !s.sys.configure_cheats(&[&codigo]) {
            aplicar_cheats(s.sys.as_mut(), &s.cheats, s.hardcore);
            self.avisar("O core recusou esse código (criptografado/condicional?)");
            return;
        }
        s.cheats.retain(|c| c.name != nome);
        s.cheats.push(CheatEntry {
            name: nome.clone(),
            codes: vec![codigo.clone()],
            on: true,
            manual: true,
        });
        aplicar_cheats(s.sys.as_mut(), &s.cheats, s.hardcore);
        let linha = format!("{codigo} # {nome}\n");
        match &s.saf {
            None => {
                let caminho = s.rom_path.with_extension("cheats");
                let mut texto = std::fs::read_to_string(&caminho).unwrap_or_default();
                if !texto.is_empty() && !texto.ends_with('\n') {
                    texto.push('\n');
                }
                texto.push_str(&linha);
                let _ = capixaba_frontend::write_atomic(&caminho, texto.as_bytes());
            }
            Some(_) => {
                let caminho = self
                    .cache_dir
                    .join("cheats-manual")
                    .join(format!("{}.txt", util::hash_chave(&s.chave)));
                if let Some(pai) = caminho.parent() {
                    let _ = std::fs::create_dir_all(pai);
                }
                let mut texto = std::fs::read_to_string(&caminho).unwrap_or_default();
                if !texto.is_empty() && !texto.ends_with('\n') {
                    texto.push('\n');
                }
                texto.push_str(&linha);
                let _ = capixaba_frontend::write_atomic(&caminho, texto.as_bytes());
            }
        }
        self.persistir_cheats_ligados();
        self.novo_cheat_nome.clear();
        self.novo_cheat_codigo.clear();
        self.avisar(format!("Cheat \"{nome}\" adicionado e ligado"));
    }


    pub(crate) fn rewind_capturar(s: &mut Sessao) {
        let estado = s.sys.save_state();
        s.rewind_bytes += estado.len();
        s.rewind_ring.push_back(estado);
        // Teto igual ao SDL: 24 MB ou 240 estados.
        while s.rewind_bytes > 24 * 1024 * 1024 || s.rewind_ring.len() > 240 {
            match s.rewind_ring.pop_front() {
                Some(velho) => s.rewind_bytes -= velho.len(),
                None => break,
            }
        }
    }

    /// Volta um passo do anel preservando a bateria atual.
    pub(crate) fn rewind_voltar(&mut self) -> bool {
        let Some(s) = self.sessao.as_mut() else { return false };
        if s.hardcore {
            return false;
        }
        let Some(estado) = s.rewind_ring.pop_back() else {
            return false;
        };
        s.rewind_bytes -= estado.len();
        if !persistencia::restaurar(s.sys.as_mut(), &estado) {
            return false;
        }
        s.sys.set_input(Input::default());
        s.sys.run_frame();
        s.sys.discard_audio();
        s.ghost_prev.clear();
        s.fb_sujo = true;
        true
    }

    /// Reinicia o jogo preservando a bateria (grava o .sav
    /// antes, com a proteção de sempre).
    pub(crate) fn reiniciar_jogo(&mut self) {
        let Some(s) = self.sessao.as_mut() else { return };
        gravar_save(s, true);
        let bateria = s.sys.save_ram().to_vec();
        s.sys = make_system_arc(s.rom_bytes.clone(), s.kind);
        if !bateria.is_empty() && s.sys.accepts_save_size(bateria.len()) {
            s.sys.load_save_ram(&bateria);
        }
        s.save_baseline = s.sys.save_ram().to_vec();
        aplicar_cheats(s.sys.as_mut(), &s.cheats, s.hardcore);
        s.rewind_ring.clear();
        s.rewind_bytes = 0;
        s.rewind_desde = 0;
        s.ghost_prev.clear();
        s.pausado = false;
        s.acumulado = Duration::ZERO;
        s.ultimo = Instant::now();
        s.fb_sujo = true;
        self.painel_jogo = None;
        self.avisar("Jogo reiniciado");
    }

    /// Liga/desliga o hardcore deste jogo (persiste por jogo
    /// e reinicia, igual ao SDL).
    pub(crate) fn definir_hardcore(&mut self, ligar: bool) {
        if self.sessao.is_none() {
            return;
        }
        if self.cfg_jogo.is_none() {
            self.cfg_jogo = Some(self.cfg_global);
        }
        if let Some(cfg) = self.cfg_jogo.as_mut() {
            cfg.hardcore = ligar;
            if ligar && cfg.velocidade_x10 < 10 {
                cfg.velocidade_x10 = 10;
            }
        }
        self.salvar_cfg_jogo();
        if let Some(s) = self.sessao.as_mut() {
            s.hardcore = ligar;
        }
        self.reiniciar_jogo();
        self.avisar(if ligar {
            "Modo hardcore ligado — sem load, cheats, rewind ou câmera lenta"
        } else {
            "Modo hardcore desligado"
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.desenhar(ctx);
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.fechar_sessao();
    }
}

impl App {
    /// Voltar do Android (voltar.txt da MainActivity, que não
    /// fecha a Activity): age conforme a tela, antes de
    /// renderizar. Jogando abre o diálogo de sair; na home
    /// fecha o app de verdade.
    fn processar_voltar_android(&mut self) {
        if !saf::consumir_voltar(&self.cache_dir) {
            return;
        }
        self.ultimo_voltar_android = Some(Instant::now());
        if self.privacidade {
            self.privacidade = false;
            return;
        }
        let acao = decidir_voltar(EstadoVoltar {
            jogando: self.sessao.is_some(),
            dialogo_sair: self.dialogo_sair,
            painel_aberto: self.painel_jogo.is_some(),
            editando: self.editando,
            busca_capa: self.busca_capa.is_some(),
            escolhendo_pasta: self.escolhendo_pasta,
            busca_aberta: self.busca_aberta,
            aba_inicio: self.aba == Aba::Inicio,
        });
        match acao {
            AcaoVoltar::FecharDialogoSair => self.dialogo_sair = false,
            AcaoVoltar::FecharPainel => {
                self.painel_jogo = None;
                self.confirmacao = None;
            }
            AcaoVoltar::SairEditor => {
                self.editando = false;
                self.arrasto = None;
                salvar_layouts(&self.cache_dir, &self.layouts);
            }
            AcaoVoltar::PedirSair => self.pedir_sair(),
            AcaoVoltar::FecharBuscaCapa => self.busca_capa = None,
            AcaoVoltar::FecharSeletorPasta => self.escolhendo_pasta = false,
            AcaoVoltar::FecharBusca => {
                self.busca_aberta = false;
                self.busca.clear();
            }
            AcaoVoltar::VoltarInicio => self.aba = Aba::Inicio,
            AcaoVoltar::FecharApp => {
                let _ = saf::fechar_app();
            }
        }
    }

    pub fn desenhar(&mut self, ctx: &egui::Context) {
        if self.privacidade {
            if saf::consumir_voltar(&self.cache_dir) || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.privacidade = false;
                return;
            }
            egui::CentralPanel::default().show(ctx, |ui| {
                if ui.button("← Voltar").clicked() { self.privacidade = false; }
                ui.heading("Política de privacidade");
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_max_width(720.0);
                    for bloco in include_str!("../docs/privacidade-retronox.txt").split("\n\n") {
                        ui.add_space(12.0);
                        if let Some((titulo, texto)) = bloco.trim().split_once('\n') {
                            ui.strong(titulo);
                            ui.label(texto);
                        } else {
                            ui.label(bloco);
                        }
                    }
                });
            });
            return;
        }
        self.frames += 1;
        if let Some(i) = self.remapeando {
            let tecla = ctx.input(|inp| inp.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, .. } => Some(*key), _ => None }));
            if let Some(tecla) = tecla {
                if tecla != egui::Key::Escape {
                    self.teclas[i] = tecla;
                    salvar_teclas(&self.cache_dir, &self.teclas);
                    self.mensagem = format!("Tecla remapeada: {tecla:?}");
                }
                self.remapeando = None;
            }
        }
        self.processar_voltar_android();
        if saf::consumir_pausa(&self.cache_dir) {
            if let Some(s) = self.sessao.as_mut() {
                gravar_save(s, true);
                s.audio = None;
                s.ultimo = Instant::now();
                s.acumulado = Duration::ZERO;
            }
        }
        #[cfg(target_os = "android")]
        self.verificar_resultado_saf();
        self.verificar_recarregamento_saf();
        #[cfg(not(target_os = "android"))]
        self.verificar_pasta_desktop();

        // Repaint sob demanda: 60+ fps só com emulação ativa ou remapeamento;
        // tarefas em background usam intervalo curto; ocioso economiza bateria.
        let emulando = self.sessao.as_ref().is_some_and(|s| {
            !s.pausado && !self.editando && self.painel_jogo.is_none() && !self.dialogo_sair
        });
        let bg_ativo = self.busca_capa.as_ref().is_some_and(|b| b.buscando)
            || !self.capas_pedidas.is_empty()
            || self.recarregando_saf.is_some();
        #[cfg(target_os = "android")]
        let bg_ativo = bg_ativo || self.aguardando_saf;
        #[cfg(not(target_os = "android"))]
        let bg_ativo = bg_ativo || self.seletor_desktop.is_some();
        if emulando || self.remapeando.is_some() {
            ctx.request_repaint();
        } else if bg_ativo {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if self
            .toast
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed() < Duration::from_secs(4))
        {
            ctx.request_repaint_after(Duration::from_millis(200));
        } else if cfg!(target_os = "android") {
            ctx.request_repaint_after(Duration::from_millis(150));
        } else {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        // Multitouch: acompanha cada dedo pelo id.
        ctx.input(|i| {
            for e in &i.events {
                if let egui::Event::Touch { id, pos, phase, .. } = e {
                    match phase {
                        egui::TouchPhase::Start | egui::TouchPhase::Move => {
                            self.toques.insert(id.0, *pos);
                        }
                        egui::TouchPhase::End | egui::TouchPhase::Cancel => {
                            self.toques.remove(&id.0);
                        }
                    }
                }
            }
        });
        self.screenshot_se_pedido(ctx);
        // Tema (Ajustes > Aparência): claro/escuro/sistema,
        // aplicado em todas as telas via paleta.
        let escuro = match self.cfg_global.tema {
            Tema::Claro => false,
            Tema::Escuro => true,
            Tema::Sistema => ctx.system_theme() == Some(egui::Theme::Dark),
        };
        definir_paleta(escuro);
        ctx.set_theme(if escuro { egui::Theme::Dark } else { egui::Theme::Light });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal().fundo))
            .show(ctx, |ui| {
                let area = ui.max_rect();
                if self.sessao.is_some() {
                    self.tela_jogo(ui, area);
                } else if self.busca_capa.is_some() {
                    self.tela_busca_capa(ui, area);
                } else if self.escolhendo_pasta {
                    self.seletor_pasta(ui, area);
                } else {
                    self.biblioteca(ui, area);
                }
            });
    }

    fn screenshot_se_pedido(&mut self, ctx: &egui::Context) {
        let Ok(caminho) = std::env::var("CAPIXABA_SHOT") else { return };
        if self.frames == 40 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let imagem = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = imagem {
            let [w, h] = img.size;
            let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
            for p in &img.pixels {
                ppm.extend_from_slice(&[p.r(), p.g(), p.b()]);
            }
            let _ = std::fs::write(&caminho, ppm);
            std::process::exit(0);
        }
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controles::{vetor_analogico, Layout};
    use eframe::egui::Rect;
    use crate::desenho::ajustar_capa;

    fn rom_gba_sintetica() -> Vec<u8> {
        let mut rom = vec![0u8; 0x8000];
        rom[0x04..0x0C].copy_from_slice(&[0x24, 0xFF, 0xAE, 0x51, 0x69, 0x9A, 0xA2, 0x21]);
        rom[0xA0..0xAC].copy_from_slice(b"TESTE       ");
        rom[0xAC..0xB0].copy_from_slice(b"TEST");
        rom
    }

    fn app_teste(nome: &str) -> (App, PathBuf, RomInfo) {
        let base = std::env::temp_dir().join(format!(
            "capixaba-eframe-teste-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let roms = base.join("roms");
        let cache = base.join("cache");
        std::fs::create_dir_all(&roms).unwrap();
        let caminho = roms.join("teste.gba");
        std::fs::write(&caminho, rom_gba_sintetica()).unwrap();
        std::fs::write(roms.join("teste.cheats"),
            "02000018 0000270F # Dinheiro\n").unwrap();
        let app = App::novo(roms, cache);
        let rom = app.roms.first().cloned().expect("ROM de teste listada");
        (app, base, rom)
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn seletor_desktop_preserva_cancelamento_e_reabre_pasta() {
        let (mut app, base, _) = app_teste("pasta-desktop");
        let original = app.roms_dir.clone();
        let nova = base.join("Jogos de ação");
        std::fs::create_dir(&nova).unwrap();
        std::fs::write(nova.join("novo.gba"), rom_gba_sintetica()).unwrap();
        for escolha in [Some(nova.clone()), None, Some(base.join("ausente"))] {
            app.seletor_desktop = Some(std::thread::spawn(move || escolha));
            while app.seletor_desktop.is_some() {
                app.verificar_pasta_desktop();
                std::thread::yield_now();
            }
            assert_eq!(app.roms_dir, nova);
            assert_eq!(app.roms[0].path, nova.join("novo.gba"));
            assert!(!app.escolhendo_pasta);
        }
        assert_eq!(App::novo(original, base.join("cache")).roms_dir, nova);
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn continuar_preserva_proporcao_da_capa() {
        for lado in [76.0, 98.0] {
            let caixa = Rect::from_min_size(Pos2::new(30.0, 140.0), Vec2::splat(lado));
            for tamanho in [Vec2::splat(300.0), Vec2::new(160.0, 240.0), Vec2::new(320.0, 180.0)] {
                let r = ajustar_capa(caixa, tamanho);
                assert!(caixa.expand(0.001).contains_rect(r));
                assert!((r.width() / r.height() - tamanho.x / tamanho.y).abs() < 0.001);
                assert!((r.width().max(r.height()) - lado).abs() < 0.001);
            }
        }
    }

    #[test]
    fn analogico_vetor_zona_morta_e_diagonal() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(412.0, 915.0));
        let layout = Layout::calcular(area, false);
        let c = layout.dpad_centro;
        assert_eq!(vetor_analogico(&[c], &layout), Some(Vec2::ZERO));
        let v = vetor_analogico(
            &[c + Vec2::new(layout.dpad_braco * 0.7, -layout.dpad_braco * 0.7)], &layout)
            .unwrap();
        assert!(v.x > 0.35 && v.y < -0.35, "{v:?}");
        assert_eq!(vetor_analogico(&[Pos2::new(400.0, 100.0)], &layout), None);
    }

    #[test]
    fn atualizacao_preserva_save_backup_estado_e_preferencias() {
        let (mut app, base, rom) = app_teste("atualizacao");
        let mut bytes = rom_gba_sintetica();
        bytes[512..520].copy_from_slice(b"SRAM_V11");
        std::fs::write(&rom.path, bytes).unwrap();
        app.abrir(&rom);
        let sys = &mut app.sessao.as_mut().unwrap().sys;
        let tamanho = sys.save_ram().len();
        assert!(tamanho > 0);
        let antiga = vec![3; tamanho];
        let nova = vec![7; tamanho];
        sys.load_save_ram(&antiga);
        app.salvar_estado(2);
        let s = app.sessao.as_mut().unwrap();
        s.sys.load_save_ram(&nova);
        gravar_save(s, true);
        let cache = base.join("cache");
        app.salvar_cfg_global();
        let zip = cache.join("backup-capixaba.zip");
        let n = util::exportar_backup(&cache, &zip).unwrap();
        assert!(n > 0);
        let copia = std::fs::read(&zip).unwrap();
        assert!(copia.starts_with(b"PK"));
        drop(app);
        let mut atualizado = App::novo(base.join("roms"), cache.clone());
        atualizado.abrir(&rom);
        atualizado.carregar_estado(2);
        assert_eq!(atualizado.toast.as_ref().unwrap().0, "Estado 2 carregado");
        assert_eq!(atualizado.sessao.as_ref().unwrap().sys.save_ram(), nova);
        assert_eq!(std::fs::read(rom.path.with_extension("sav")).unwrap(), nova);
        assert_eq!(std::fs::read(rom.path.with_extension("sav.bak")).unwrap(), antiga);
        assert_eq!(std::fs::read(&zip).unwrap(), copia);
        assert_eq!(util::exportar_backup(&cache, &zip).unwrap(), n);
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn savestate_salva_carrega_e_recusa_invalido() {
        let (mut app, base, rom) = app_teste("estados");
        app.abrir(&rom);
        assert!(app.sessao.is_some());
        app.rodar_quadros_teste(120);
        app.salvar_estado(2);
        let estado = base.join("roms/teste.state2");
        assert!(estado.exists(), "estado ao lado da ROM");
        assert!(base.join("roms/teste.state2.png").exists(), "miniatura");
        assert!(!base.join("roms/teste.sav").exists(), ".sav não nasceu à toa");
        app.rodar_quadros_teste(120);
        app.carregar_estado(2);
        assert_eq!(app.toast.as_ref().map(|(t, _)| t.as_str()),
            Some("Estado 2 carregado"));
        std::fs::write(&estado, b"lixo").unwrap();
        app.carregar_estado(2);
        assert!(app.toast.as_ref().unwrap().0.contains("inválido"));
        app.apagar_estado(2);
        assert!(!estado.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cheat_liga_persiste_e_hardcore_bloqueia() {
        let (mut app, base, rom) = app_teste("cheats");
        app.abrir(&rom);
        let s = app.sessao.as_ref().unwrap();
        assert_eq!(s.cheats.len(), 1);
        assert!(!s.cheats[0].on);
        app.alternar_cheat(0);
        assert!(app.sessao.as_ref().unwrap().cheats[0].on);
        assert!(base.join("roms/teste.cheats-on").exists(), "ligado persistido");
        app.salvar_estado(1);
        app.definir_hardcore(true);
        assert!(app.sessao.as_ref().unwrap().hardcore);
        app.carregar_estado(1);
        assert!(app.toast.as_ref().unwrap().0.contains("Hardcore"));
        app.alternar_cheat(0);
        assert!(app.toast.as_ref().unwrap().0.contains("Hardcore"));
        let cfg_jogo = std::fs::read_dir(base.join("cache/config-por-jogo"))
            .unwrap().next().unwrap().unwrap().path();
        let texto = std::fs::read_to_string(cfg_jogo).unwrap();
        assert!(texto.contains("hardcore=sim"), "{texto}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn sair_pede_confirmacao_e_salva_estado() {
        let (mut app, base, rom) = app_teste("sair");
        app.abrir(&rom);
        app.rodar_quadros_teste(60);
        app.pedir_sair();
        assert!(app.dialogo_sair);
        assert!(app.sessao.is_some());
        app.dialogo_sair = false;
        app.salvar_estado(app.cfg().slot);
        app.fechar_sessao();
        assert!(app.sessao.is_none());
        assert!(!app.dialogo_sair);
        assert!(base.join("roms/teste.state1").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn atalhos_select_estado_slot_velocidade_menu() {
        let (mut app, base, rom) = app_teste("atalhos");
        app.abrir(&rom);
        app.rodar_quadros_teste(60);
        let resto = app.processar_atalhos(Input { select: true, r: true, ..Default::default() });
        assert!(!resto.select && !resto.r, "combo consumido");
        assert!(base.join("roms/teste.state1").exists(), "Select+R salvou");
        app.toast = None;
        app.processar_atalhos(Input { select: true, r: true, ..Default::default() });
        assert!(app.toast.is_none(), "segurar não salva de novo");
        app.processar_atalhos(Input::default());
        app.rodar_quadros_teste(60);
        app.processar_atalhos(Input { select: true, l: true, ..Default::default() });
        assert_eq!(app.toast.as_ref().map(|(t, _)| t.as_str()),
            Some("Estado 1 carregado"));
        app.processar_atalhos(Input::default());
        app.processar_atalhos(Input { select: true, up: true, ..Default::default() });
        assert_eq!(app.cfg().slot, 2);
        app.processar_atalhos(Input::default());
        app.processar_atalhos(Input { select: true, right: true, ..Default::default() });
        assert_eq!(app.cfg().velocidade_x10, 20);
        app.processar_atalhos(Input::default());
        app.processar_atalhos(Input { select: true, b: true, ..Default::default() });
        assert!(app.sessao.as_ref().unwrap().pausado);
        app.processar_atalhos(Input::default());
        app.processar_atalhos(Input { select: true, start: true, ..Default::default() });
        assert!(app.painel_jogo == Some(PainelJogo::Menu));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn rewind_captura_e_volta() {
        let (mut app, base, rom) = app_teste("rewind");
        app.abrir(&rom);
        app.rodar_quadros_teste(60);
        {
            let s = app.sessao.as_mut().unwrap();
            App::rewind_capturar(s);
            assert_eq!(s.rewind_ring.len(), 1);
        }
        app.rodar_quadros_teste(60);
        assert!(app.rewind_voltar());
        assert_eq!(app.sessao.as_ref().unwrap().rewind_ring.len(), 0);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn voltar_android_decide_por_tela() {
        assert_eq!(
            decidir_voltar(EstadoVoltar { jogando: true, ..Default::default() }),
            AcaoVoltar::PedirSair
        );
        assert_eq!(
            decidir_voltar(EstadoVoltar {
                jogando: true,
                dialogo_sair: true,
                ..Default::default()
            }),
            AcaoVoltar::FecharDialogoSair
        );
        assert_eq!(
            decidir_voltar(EstadoVoltar {
                jogando: true,
                painel_aberto: true,
                ..Default::default()
            }),
            AcaoVoltar::FecharPainel
        );
        assert_eq!(
            decidir_voltar(EstadoVoltar {
                jogando: true,
                editando: true,
                ..Default::default()
            }),
            AcaoVoltar::SairEditor
        );
        assert_eq!(
            decidir_voltar(EstadoVoltar { busca_capa: true, ..Default::default() }),
            AcaoVoltar::FecharBuscaCapa
        );
        assert_eq!(
            decidir_voltar(EstadoVoltar { escolhendo_pasta: true, ..Default::default() }),
            AcaoVoltar::FecharSeletorPasta
        );
        assert_eq!(
            decidir_voltar(EstadoVoltar { busca_aberta: true, ..Default::default() }),
            AcaoVoltar::FecharBusca
        );
        assert_eq!(
            decidir_voltar(EstadoVoltar::default()),
            AcaoVoltar::VoltarInicio
        );
        assert_eq!(
            decidir_voltar(EstadoVoltar { aba_inicio: true, ..Default::default() }),
            AcaoVoltar::FecharApp
        );
        let base = std::env::temp_dir().join(format!(
            "capixaba-eframe-teste-voltar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let roms = base.join("roms");
        let cache = base.join("cache");
        std::fs::create_dir_all(&roms).unwrap();
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("voltar.txt"), "123").unwrap();
        let app = App::novo(roms, cache.clone());
        assert!(!app.dialogo_sair);
        assert!(!cache.join("voltar.txt").exists(), "flag velha apagada");
        std::fs::write(cache.join("voltar.txt"), "456").unwrap();
        assert!(saf::consumir_voltar(&cache));
        assert!(!saf::consumir_voltar(&cache), "consumo único");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn touch_respeita_flag_e_controle() {
        let (app, base, _) = app_teste("touch");
        assert!(!app.mostrar_touch());
        let app = app.com_touch(true);
        assert_eq!(app.mostrar_touch(), !app.controle.conectado());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn detecta_sistema_em_roms_compactadas() {
        use crate::biblioteca::detectar_sistema_nome;
        assert_eq!(detectar_sistema_nome("Pokemon.gba"), "GBA");
        assert_eq!(detectar_sistema_nome("Pokemon.gba.zip"), "GBA");
        assert_eq!(detectar_sistema_nome("Zelda.gbc.7z"), "GBC");
        assert_eq!(detectar_sistema_nome("Tetris.GB.ZIP"), "GB");
        assert_eq!(detectar_sistema_nome("Desconhecido.zip"), "ROM");
    }
}
