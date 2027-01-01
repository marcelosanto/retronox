//! Sessão de jogo: ROM, estado da emulação, save e cheats.

use crate::{saf, sincronia, capas_locais, persistencia, util, audio};
#[cfg(target_os = "android")]
use crate::banco_android;
use crate::ajustes::{Ajustes, FiltroTextura};
use capixaba_emu::{detect, make_system_arc, Input, Kind, System};
use capixaba_frontend::cheats::CheatEntry;
use capixaba_frontend::color::ColorLut;
use capixaba_frontend::{archive, cheats};
use eframe::egui;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// ROM dentro da pasta concedida pelo SAF: sem caminho de
/// arquivo, só URI de documento + onde ela mora na árvore
/// (pro .sav nascer ao lado dela).
#[derive(Clone)]
pub(crate) struct RomSaf {
    pub(crate) tree_uri: String,
    pub(crate) doc_id: String,
    pub(crate) parent_doc_id: String,
    pub(crate) arquivo: String,
}

#[derive(Clone)]
pub(crate) struct RomInfo {
    pub(crate) capa: Option<capas_locais::Fonte>,
    /// Arquivo local, ou caminho sintético `saf/<arquivo>` quando
    /// a ROM mora na pasta concedida (capas usam o nome daqui).
    pub(crate) path: PathBuf,
    pub(crate) nome: String,
    pub(crate) sistema: &'static str,
    pub(crate) saf: Option<RomSaf>,
}

pub(crate) type FbChave = (
    usize,
    usize,
    FiltroTextura,
    u8,
    capixaba_frontend::color::UpscaleMode,
    capixaba_frontend::color::ColorProfile,
    u8,
    u8,
    u8,
    u8,
    bool,
);

pub(crate) struct Sessao {
    pub(crate) sys: Box<dyn System>,
    pub(crate) nome: String,
    pub(crate) sistema: &'static str,
    pub(crate) kind: Kind,
    /// Bytes da ROM (reiniciar/hardcore sem reler o arquivo).
    pub(crate) rom_bytes: Arc<[u8]>,
    /// Identidade estável (favoritos/config por jogo/estados SAF).
    pub(crate) chave: String,
    pub(crate) rom_path: PathBuf,
    pub(crate) saf: Option<RomSaf>,
    pub(crate) cheats: Vec<CheatEntry>,
    pub(crate) cheat_backup_done: bool,
    pub(crate) hardcore: bool,
    /// Anel de rewind em memória (só estados, nunca o .sav).
    pub(crate) rewind_ring: VecDeque<Vec<u8>>,
    pub(crate) rewind_bytes: usize,
    pub(crate) rewind_desde: u32,
    pub(crate) ghost_prev: Vec<u32>,
    pub(crate) fb_scratch: Vec<u32>,
    pub(crate) upscale_scratch: Vec<u32>,
    pub(crate) fb_pixels: Vec<egui::Color32>,
    pub(crate) fb_sujo: bool,
    pub(crate) fb_chave: Option<FbChave>,
    pub(crate) lut: Option<ColorLut>,
    pub(crate) lut_params: Option<capixaba_frontend::color::ColorParams>,
    pub(crate) filtro_textura: Option<egui::TextureHandle>,
    pub(crate) filtro_chave: (usize, usize, u8, u8),
    pub(crate) frameskip_contador: u8,
    /// .sav já existente na pasta concedida (URI), se houver.
    pub(crate) sav_uri: Option<String>,
    pub(crate) textura: Option<egui::TextureHandle>,
    pub(crate) ultimo: Instant,
    pub(crate) acumulado: Duration,
    pub(crate) pausado: bool,
    pub(crate) save_baseline: Vec<u8>,
    pub(crate) ultimo_save: Instant,
    pub(crate) aviso: String,
    pub(crate) fps_contagem: u32,
    pub(crate) fps_desde: Instant,
    pub(crate) fps: f32,
    pub(crate) compensacao: sincronia::Compensacao,
    pub(crate) audio: Option<audio::Saida>,
    pub(crate) input_anterior: Input,
    pub(crate) ultima_vibracao: Instant,
}

/// Identidade estável da ROM pra favoritos/recentes (SAF usa
/// o doc_id, arquivo local usa o caminho).
pub(crate) fn chave_rom(rom: &RomInfo) -> String {
    match &rom.saf {
        Some(saf) => format!("saf:{}", saf.doc_id),
        None => rom.path.display().to_string(),
    }
}

/// "jogo.gba.zip" + "sav" -> "jogo.gba.sav" (troca só a última
/// extensão, igual ao save ao lado do arquivo compactado).
pub(crate) fn nome_com_extensao(arquivo: &str, extensao: &str) -> String {
    match arquivo.rsplit_once('.') {
        Some((base, _)) => format!("{base}.{extensao}"),
        None => format!("{arquivo}.{extensao}"),
    }
}

pub(crate) fn abrir_sessao(rom: &RomInfo, cache_dir: &Path, cfg: &Ajustes) -> Result<Sessao, String> {
    // ROM local lê do arquivo; ROM da pasta concedida lê pelo
    // ContentResolver (SAF) e descompacta dos bytes.
    let loaded = match &rom.saf {
        None => archive::load(&rom.path)?,
        Some(saf_rom) => {
            let uri = saf::uri_documento(&saf_rom.tree_uri, &saf_rom.doc_id)?;
            let bytes = saf::ler(&uri)?;
            archive::load_bytes(&bytes, &rom.path)?
        }
    };
    let kind = detect(&loaded.bytes)
        .ok_or_else(|| format!("{} não parece ROM GB/GBC/GBA", rom.nome))?;
    let rom_bytes = loaded.bytes;
    let mut sys = make_system_arc(rom_bytes.clone(), kind);
    // Vizinhos na pasta concedida (SAF): .sav, .cht e .cheats
    // ao lado da ROM, numa listagem só (sem recursão).
    let vizinhos_saf: Vec<saf::ItemSaf> = match &rom.saf {
        Some(saf_rom) => saf::listar_filhos(&saf_rom.tree_uri, &saf_rom.parent_doc_id).unwrap_or_default(),
        None => Vec::new(),
    };
    let ler_vizinho_saf = |nome: &str| -> Option<(String, Vec<u8>)> {
        let saf_rom = rom.saf.as_ref()?;
        let item = vizinhos_saf.iter().find(|i| {
            !i.eh_pasta()
                && i.parent_doc_id == saf_rom.parent_doc_id
                && i.nome.eq_ignore_ascii_case(nome)
        })?;
        let uri = saf::uri_documento(&saf_rom.tree_uri, &item.doc_id).ok()?;
        let dados = saf::ler(&uri).ok()?;
        Some((uri, dados))
    };
    // Save existente: só carrega se o tamanho for aceito pelo
    // core; tamanho estranho = não toca no arquivo.
    let mut sav_uri: Option<String> = None;
    let dados_save: Option<Vec<u8>> = match &rom.saf {
        None => std::fs::read(rom.path.with_extension("sav")).ok(),
        Some(saf_rom) => {
            let nome_sav = nome_com_extensao(&saf_rom.arquivo, "sav");
            ler_vizinho_saf(&nome_sav).map(|(uri, dados)| {
                sav_uri = Some(uri);
                dados
            })
        }
    };
    let mut aviso = String::new();
    if let Some(dados) = dados_save {
        if sys.accepts_save_size(dados.len()) {
            sys.load_save_ram(&dados);
        } else if !dados.is_empty() {
            aviso = format!(
                "save existente com tamanho inesperado ({} bytes) — não carreguei nem vou sobrescrever",
                dados.len()
            );
        }
    }
    let chave = chave_rom(rom);
    // Cheats: banco (cache/cheats ou pasta da ROM), .cht e
    // .cheats manual ao lado da ROM. Validados pelo core;
    // ligados da última sessão voltam ligados (menos hardcore).
    let texto_cht: Option<String> = match &rom.saf {
        None => std::fs::read_to_string(rom.path.with_extension("cht")).ok(),
        Some(saf_rom) => ler_vizinho_saf(&nome_com_extensao(&saf_rom.arquivo, "cht"))
            .and_then(|(_, d)| String::from_utf8(d).ok()),
    };
    let texto_manual: Option<String> = match &rom.saf {
        None => std::fs::read_to_string(rom.path.with_extension("cheats")).ok(),
        Some(saf_rom) => {
            let do_cache = std::fs::read_to_string(
                cache_dir
                    .join("cheats-manual")
                    .join(format!("{}.txt", util::hash_chave(&chave))),
            )
            .ok();
            do_cache.or_else(|| {
                ler_vizinho_saf(&nome_com_extensao(&saf_rom.arquivo, "cheats"))
                    .and_then(|(_, d)| String::from_utf8(d).ok())
            })
        }
    };
    let ligados: Vec<String> = match &rom.saf {
        None => cheats::load_enabled(&rom.path),
        Some(_) => std::fs::read_to_string(
            cache_dir
                .join("cheats-ligados")
                .join(format!("{}.txt", util::hash_chave(&chave))),
        )
        .map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default(),
    };
    let lista_cheats = carregar_cheats(
        sys.as_mut(),
        rom,
        kind,
        &rom_bytes,
        cache_dir,
        texto_cht.as_deref(),
        texto_manual.as_deref(),
        &ligados,
        cfg.hardcore,
    );
    // Carregar o savestate mais recente ao abrir (se ligado;
    // nunca no hardcore; bateria atual preservada).
    if cfg.auto_carregar_estado && !cfg.hardcore {
        let mut candidatos: Vec<(u64, u8, PathBuf)> = (1..=8u8)
            .filter_map(|slot| {
                let caminho = caminho_estado(cache_dir, rom, &chave, slot);
                let meta = std::fs::metadata(&caminho).ok()?;
                let modificado = meta
                    .modified()
                    .ok()
                    .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                Some((modificado, slot, caminho))
            })
            .collect();
        candidatos.sort();
        if let Some((_, slot, caminho)) = candidatos.last() {
            if let Ok(dados) = std::fs::read(caminho) {
                if persistencia::restaurar(sys.as_mut(), &dados) {
                    aviso = format!("Estado {slot} carregado ao iniciar");
                } else if aviso.is_empty() {
                    aviso = "Estado guardado inválido — início normal".into();
                }
            }
        }
    }
    let baseline = sys.save_ram().to_vec();
    Ok(Sessao {
        sys,
        nome: rom.nome.clone(),
        sistema: match kind {
            Kind::Gb => "GB",
            Kind::Gbc => "GBC",
            Kind::Gba => "GBA",
        },
        kind,
        rom_bytes,
        chave,
        rom_path: rom.path.clone(),
        saf: rom.saf.clone(),
        cheats: lista_cheats,
        cheat_backup_done: false,
        hardcore: cfg.hardcore,
        rewind_ring: VecDeque::new(),
        rewind_bytes: 0,
        rewind_desde: 0,
        ghost_prev: Vec::new(),
        fb_scratch: Vec::new(),
        upscale_scratch: Vec::new(),
        fb_pixels: Vec::new(),
        fb_sujo: true,
        fb_chave: None,
        lut: None,
        lut_params: None,
        filtro_textura: None,
        filtro_chave: (0, 0, 0, 0),
        frameskip_contador: 0,
        sav_uri,
        textura: None,
        ultimo: Instant::now(),
        acumulado: Duration::ZERO,
        pausado: false,
        save_baseline: baseline,
        ultimo_save: Instant::now(),
        aviso,
        fps_contagem: 0,
        fps_desde: Instant::now(),
        fps: 0.0,
        compensacao: Default::default(),
        audio: audio::Saida::abrir(cfg.latencia_audio_ms),
        input_anterior: Input::default(),
        ultima_vibracao: Instant::now() - Duration::from_secs(1),
    })
}

/// Onde mora o savestate do slot: ao lado da ROM quando ela é
/// arquivo local (mesmo nome do frontend SDL: `jogo.state1`),
/// e no cache/dados do app quando a ROM é do SAF (a pasta
/// concedida não vira depósito de estados/miniaturas).
pub(crate) fn caminho_estado(cache_dir: &Path, rom: &RomInfo, chave: &str, slot: u8) -> PathBuf {
    match &rom.saf {
        None => rom.path.with_extension(format!("state{slot}")),
        Some(_) => cache_dir
            .join("estados")
            .join(util::hash_chave(chave))
            .join(format!("slot{slot}.state")),
    }
}

pub(crate) fn caminho_miniatura(cache_dir: &Path, rom: &RomInfo, chave: &str, slot: u8) -> PathBuf {
    match &rom.saf {
        None => rom.path.with_extension(format!("state{slot}.png")),
        Some(_) => cache_dir
            .join("estados")
            .join(util::hash_chave(chave))
            .join(format!("slot{slot}.png")),
    }
}

/// Monta a lista de cheats do jogo validando cada entrada no
/// core (código que o motor não executa descarta a entrada).
/// Manual (.cheats) sobrescreve banco/.cht em nome igual.
#[allow(clippy::too_many_arguments)]
pub(crate) fn carregar_cheats(
    sys: &mut dyn System,
    rom: &RomInfo,
    kind: Kind,
    rom_bytes: &[u8],
    cache_dir: &Path,
    texto_cht: Option<&str>,
    texto_manual: Option<&str>,
    ligados: &[String],
    hardcore: bool,
) -> Vec<CheatEntry> {
    let mut lista: Vec<CheatEntry> = Vec::new();
    // Banco: cache do app (banco extraído) e pasta da ROM local.
    let mut dirs = vec![cache_dir.join("cheats")];
    if rom.saf.is_none() {
        if let Some(pai) = rom.path.parent() {
            dirs.push(pai.join("cheats"));
        }
    }
    #[cfg(not(target_os = "android"))]
    dirs.extend(cheats::bank_dirs(&rom.path));
    let banco = cheats::load_bank_from(&dirs, rom_bytes, kind, &rom.path);
    #[cfg(target_os = "android")]
    let banco = if banco.is_empty() {
        banco_android::buscar(rom_bytes, kind, &rom.path)
    } else {
        banco
    };
    for entry in banco {
        let codes: Vec<&str> = entry.codes.iter().map(String::as_str).collect();
        if sys.configure_cheats(&codes) {
            lista.push(entry);
        }
    }
    if let Some(texto) = texto_cht {
        for entry in cheats::parse_cht(texto, kind) {
            if lista.iter().any(|c| c.name == entry.name) {
                continue;
            }
            let codes: Vec<&str> = entry.codes.iter().map(String::as_str).collect();
            if sys.configure_cheats(&codes) {
                lista.push(entry);
            }
        }
    }
    if let Some(texto) = texto_manual {
        for linha in texto.lines() {
            let (codigo, nome) = match linha.split_once('#') {
                Some((c, n)) if !n.trim().is_empty() => (c.trim(), n.trim()),
                _ => (linha.trim(), linha.trim()),
            };
            if codigo.is_empty() {
                continue;
            }
            let Some(normalizado) = cheats::normalize_code(codigo, kind) else {
                continue;
            };
            if sys.configure_cheats(&[&normalizado]) {
                lista.retain(|c| c.name != nome);
                lista.push(CheatEntry {
                    name: nome.to_owned(),
                    codes: vec![normalizado],
                    on: false,
                    manual: true,
                });
            }
        }
    }
    for entry in &mut lista {
        entry.on = ligados.iter().any(|n| n == &entry.name);
    }
    aplicar_cheats(sys, &lista, hardcore);
    lista
}

pub(crate) fn aplicar_cheats(sys: &mut dyn System, lista: &[CheatEntry], hardcore: bool) {
    if hardcore {
        sys.configure_cheats(&[]);
        return;
    }
    let ativos: Vec<&str> = lista
        .iter()
        .filter(|c| c.on)
        .flat_map(|c| c.codes.iter().map(String::as_str))
        .collect();
    sys.configure_cheats(&ativos);
}

/// Grava o .sav se mudou. Proteção: backup do existente em
/// .sav.bak antes de qualquer sobrescrita; escrita via
/// temporário + rename; se o backup falhar, não sobrescreve.
pub(crate) fn gravar_save(s: &mut Sessao, forcado: bool) {
    let atual = s.sys.save_ram();
    if atual.is_empty() || atual == s.save_baseline.as_slice() {
        return;
    }
    if !forcado && s.ultimo_save.elapsed() < Duration::from_secs(5) {
        return;
    }
    if s.saf.is_some() {
        gravar_save_saf(s);
        return;
    }
    let sav = s.rom_path.with_extension("sav");
    // Save com tamanho que o core não aceita: nunca sobrescrever.
    if let Ok(meta) = std::fs::metadata(&sav) {
        if !s.sys.accepts_save_size(meta.len() as usize) && meta.len() > 0 {
            return;
        }
        let bak = s.rom_path.with_extension("sav.bak");
        if std::fs::read(&sav)
            .and_then(|bytes| capixaba_frontend::write_atomic(&bak, &bytes))
            .is_err()
        {
            s.aviso = "não consegui fazer backup do save; gravação adiada".into();
            return;
        }
    }
    let dados = atual.to_vec();
    if capixaba_frontend::write_atomic(&sav, &dados).is_ok() {
        s.save_baseline = dados;
        s.ultimo_save = Instant::now();
    } else {
        s.aviso = "falha ao gravar o save".into();
    }
}

/// Grava o .sav na pasta concedida (SAF), mesma regra do local:
/// backup .sav.bak antes de sobrescrever, tamanho estranho nunca
/// é sobrescrito, e se o backup falhar não grava. O SAF não tem
/// rename atômico garantido: escrevemos num temporário ao lado,
/// conferimos o tamanho relendo, e só então copiamos por cima do
/// .sav (o backup já existe nesse ponto) e apagamos o temporário.
pub(crate) fn gravar_save_saf(s: &mut Sessao) {
    let Some(saf_rom) = s.saf.clone() else { return };
    let dados = s.sys.save_ram().to_vec();
    let nome_sav = nome_com_extensao(&saf_rom.arquivo, "sav");
    // Estado atual da pasta (o .sav pode ter nascido nesta sessão).
    let itens = match saf::listar_filhos(&saf_rom.tree_uri, &saf_rom.parent_doc_id) {
        Ok(itens) => itens,
        Err(e) => {
            s.aviso = format!("save não gravado: {e}");
            return;
        }
    };
    let vizinho = |nome: &str| {
        itens.iter().find(|i| {
            !i.eh_pasta()
                && i.parent_doc_id == saf_rom.parent_doc_id
                && i.nome.eq_ignore_ascii_case(nome)
        })
    };
    let existente = vizinho(&nome_sav);
    if let Some(item) = existente {
        if item.tamanho > 0 && !s.sys.accepts_save_size(item.tamanho as usize) {
            return; // tamanho estranho: nunca sobrescrever
        }
        // Backup antes de qualquer sobrescrita.
        let nome_bak = nome_com_extensao(&saf_rom.arquivo, "sav.bak");
        let backup_ok = (|| -> Result<(), String> {
            let uri_sav = saf::uri_documento(&saf_rom.tree_uri, &item.doc_id)?;
            let conteudo = saf::ler(&uri_sav)?;
            let uri_bak = match vizinho(&nome_bak) {
                Some(bak) => saf::uri_documento(&saf_rom.tree_uri, &bak.doc_id)?,
                None => saf::criar(
                    &saf_rom.tree_uri,
                    &saf_rom.parent_doc_id,
                    "application/octet-stream",
                    &nome_bak,
                )?,
            };
            saf::escrever(&uri_bak, &conteudo)
        })();
        if let Err(e) = backup_ok {
            s.aviso = format!("não consegui fazer backup do save ({e}); gravação adiada");
            return;
        }
    }
    // Temporário ao lado + conferência + cópia por cima.
    let nome_tmp = format!("{nome_sav}.tmp");
    let resultado = (|| -> Result<String, String> {
        if let Some(tmp) = vizinho(&nome_tmp) {
            let uri_tmp = saf::uri_documento(&saf_rom.tree_uri, &tmp.doc_id)?;
            let _ = saf::apagar(&uri_tmp);
        }
        let uri_tmp = saf::criar(
            &saf_rom.tree_uri,
            &saf_rom.parent_doc_id,
            "application/octet-stream",
            &nome_tmp,
        )?;
        saf::escrever(&uri_tmp, &dados)?;
        let relido = saf::ler(&uri_tmp)?;
        if relido != dados {
            let _ = saf::apagar(&uri_tmp);
            return Err("temporário do save não conferiu".into());
        }
        let uri_sav = match existente {
            Some(item) => saf::uri_documento(&saf_rom.tree_uri, &item.doc_id)?,
            None => saf::criar(
                &saf_rom.tree_uri,
                &saf_rom.parent_doc_id,
                "application/octet-stream",
                &nome_sav,
            )?,
        };
        saf::escrever(&uri_sav, &dados)?;
        let _ = saf::apagar(&uri_tmp);
        Ok(uri_sav)
    })();
    match resultado {
        Ok(uri_sav) => {
            s.sav_uri = Some(uri_sav);
            s.save_baseline = dados;
            s.ultimo_save = Instant::now();
        }
        Err(e) => s.aviso = format!("falha ao gravar o save: {e}"),
    }
}
