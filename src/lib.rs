//! RetroNox em eframe/egui: Android e desktop sobre o core capixaba-emu.
//!
//! Módulos por componente; fronteiras de plataforma em `saf`,
//! `audio_android`, `audio_desktop` e `controle_desktop`.

mod app;
#[cfg(not(target_os = "android"))]
mod audio_desktop;
#[cfg(target_os = "android")]
mod audio_android;
#[cfg(target_os = "android")]
mod banco_android;
mod biblioteca;
mod capas_locais;
#[cfg(not(target_os = "android"))]
mod controle_desktop;
mod controles;
mod desenho;
mod paineis;
mod persistencia;
mod saf;
mod sessao;
mod sincronia;
mod tela_ajustes;
mod tela_jogo;
mod tema;
mod util;

pub mod ajustes;

pub use app::App;
pub(crate) use app::{Aba, Confirmacao, Filtro, PainelJogo};
pub(crate) use controles::{desenhar_controles, desenhar_corpo, salvar_layouts, vetor_analogico, Layout};
pub(crate) use sessao::{caminho_miniatura, chave_rom, gravar_save, RomInfo, RomSaf};

use desenho::ECLIPSE_PNG;
use std::path::PathBuf;
use std::time::Duration;

use eframe::egui;

const FRAME: Duration = Duration::from_micros(16_743); // ~59,73 Hz

#[cfg(target_os = "android")]
mod audio {
    pub use crate::audio_android::Saida;
}

#[cfg(not(target_os = "android"))]
mod audio {
    pub use crate::audio_desktop::Saida;
}

fn pastas_desktop() -> (PathBuf, PathBuf) {
    let roms = std::env::var_os("CAPIXABA_ROMS").map(PathBuf::from).unwrap_or_else(|| {
        // Ao lado do executável primeiro (portátil), senão ~/roms.
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let ao_lado = dir.join("roms");
                if ao_lado.is_dir() { return ao_lado; }
            }
        }
        std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
            .map(|h| PathBuf::from(h).join("roms"))
            .unwrap_or_else(|| PathBuf::from("roms"))
    });
    let cache = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(|h| PathBuf::from(h).join("capixaba-emu"))
    } else {
        std::env::var_os("XDG_CACHE_HOME").map(|h| PathBuf::from(h).join("capixaba-eframe"))
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache/capixaba-eframe")))
    }.unwrap_or_else(|| PathBuf::from(".cache-capixaba-eframe"));
    (roms, cache)
}

pub fn rodar() -> eframe::Result {
    rodar_com_touch(false)
}

pub fn rodar_com_touch(forcar_touch: bool) -> eframe::Result {
    let (roms, cache) = pastas_desktop();
    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([720.0, 520.0])
            .with_title("RetroNox")
            .with_icon(eframe::icon_data::from_png_bytes(ECLIPSE_PNG)
                .expect("ícone Eclipse inválido")),
        ..Default::default()
    };
    eframe::run_native(
        "capixaba-eframe",
        opcoes,
        Box::new(move |_cc| Ok(Box::new(App::novo(roms, cache).com_touch(forcar_touch)))),
    )
}

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    // Pasta de jogos: seletor do Android (SAF) é o caminho
    // principal; a pasta externa do app
    // (Android/data/<pkg>/files/roms) é o fallback.
    // internal_data_path = filesDir, onde a MainActivity grava
    // o resultado do seletor (saf-pasta.txt) e onde fica o cache.
    // SAF via JNI: guarda VM + Activity pra chamar a
    // MainActivity (seletor de pasta do Android, ContentResolver).
    saf::registrar(app.vm_as_ptr(), app.activity_as_ptr());
    let externo = app.external_data_path();
    let interno = app.internal_data_path();
    let base = externo.or_else(|| interno.clone()).unwrap_or_else(|| PathBuf::from("."));
    let roms = base.join("roms");
    let cache = interno.unwrap_or_else(|| base.clone());
    let opcoes = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "capixaba-eframe",
        opcoes,
        Box::new(move |_cc| Ok(Box::new(App::novo(roms, cache)))),
    );
}

