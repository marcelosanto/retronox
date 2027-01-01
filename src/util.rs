//! Utilitários sem estado: volume, hash de chave, data/hora,
//! miniatura PNG e exportação de backup.

use std::path::Path;

/// Volume/mudo/mono direto nas amostras estéreo i16, antes do
/// AAudio. Volume 100 sem mono/mudo não toca em nada.
pub fn aplicar_volume(amostras: &mut [i16], volume: u8, mudo: bool, mono: bool) {
    if mudo || volume == 0 {
        amostras.fill(0);
        return;
    }
    if mono {
        for par in amostras.chunks_exact_mut(2) {
            let m = ((i32::from(par[0]) + i32::from(par[1])) / 2) as i16;
            par[0] = m;
            par[1] = m;
        }
    }
    if volume != 100 {
        let v = i32::from(volume.min(100));
        for a in amostras.iter_mut() {
            *a = (i32::from(*a) * v / 100) as i16;
        }
    }
}

/// Hash estável da chave da ROM pra nomes de arquivo no cache
/// (config por jogo, estados do SAF, cheats ligados do SAF).
pub fn hash_chave(chave: &str) -> String {
    let h = chave.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("{h:016x}")
}

/// "20/12/2026 às 21:43" no fuso local (offset do core).
pub fn formatar_data_hora(unix: u64) -> String {
    let local = unix as i64 + capixaba_emu::local_offset_secs();
    let dias = local.div_euclid(86_400);
    let resto = local.rem_euclid(86_400);
    let (hora, minuto) = (resto / 3600, (resto % 3600) / 60);
    // Civil a partir de dias desde 1970-01-01 (algoritmo de
    // Howard Hinnant, domínio público).
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let ano = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = if mes <= 2 { ano + 1 } else { ano };
    format!("{dia:02}/{mes:02}/{ano} às {hora:02}:{minuto:02}")
}

/// Miniatura do savestate: PNG RGB do framebuffer nativo.
pub fn escrever_png(caminho: &Path, largura: usize, altura: usize, pixels: &[u32]) -> bool {
    if pixels.len() < largura * altura {
        return false;
    }
    if let Some(pai) = caminho.parent() {
        let _ = std::fs::create_dir_all(pai);
    }
    let tmp = caminho.with_extension("png.tmp");
    let ok = {
        let arquivo = match std::fs::File::create(&tmp) {
            Ok(f) => f,
            Err(_) => return false,
        };
        let mut encoder = png::Encoder::new(
            std::io::BufWriter::new(arquivo),
            largura as u32,
            altura as u32,
        );
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let Ok(mut writer) = encoder.write_header() else {
            let _ = std::fs::remove_file(&tmp);
            return false;
        };
        let mut rgb = Vec::with_capacity(largura * altura * 3);
        for &px in &pixels[..largura * altura] {
            rgb.extend_from_slice(&[(px >> 16) as u8, (px >> 8) as u8, px as u8]);
        }
        writer.write_image_data(&rgb).is_ok()
    };
    if ok && std::fs::rename(&tmp, caminho).is_ok() {
        true
    } else {
        let _ = std::fs::remove_file(&tmp);
        false
    }
}


/// Exporta backup .zip (método store, sem crate nova) com
/// ajustes, favoritos/recentes/layout, estados do cache e
/// config por jogo. Saves ao lado das ROMs não são copiados
/// (ficam na pasta do usuário); devolve nº de arquivos.
pub fn exportar_backup(cache: &Path, destino: &Path) -> Result<usize, String> {
    fn coletar(dir: &Path, base: &Path, destino: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(itens) = std::fs::read_dir(dir) else { return };
        for item in itens.flatten() {
            let caminho = item.path();
            if caminho.is_symlink() || caminho == destino { continue; }
            if caminho.is_dir() {
                let nome = caminho.file_name().unwrap_or_default().to_string_lossy();
                if nome != "capas" && nome != "roms" { coletar(&caminho, base, destino, out); }
            } else if let Ok(dados) = std::fs::read(&caminho) {
                if dados.len() <= 64 * 1024 * 1024 {
                    let rel = caminho.strip_prefix(base).unwrap_or(&caminho)
                        .to_string_lossy().replace('\\', "/");
                    out.push((rel, dados));
                }
            }
        }
    }
    fn crc32(dados: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in dados {
            crc ^= u32::from(b);
            for _ in 0..8 { crc = (crc >> 1) ^ (0xEDB8_8320 & (0u32.wrapping_sub(crc & 1))); }
        }
        !crc
    }
    let mut arquivos = Vec::new();
    coletar(cache, cache, destino, &mut arquivos);
    arquivos.retain(|(n, _)| !n.ends_with(".tmp") && n != "backup-capixaba.zip");
    if arquivos.is_empty() { return Err("nada pra exportar ainda".into()); }
    let mut zip = Vec::new();
    let mut central = Vec::new();
    for (nome, dados) in &arquivos {
        let crc = crc32(dados);
        let offset = zip.len() as u32;
        let n = nome.as_bytes();
        let mut local = Vec::new();
        local.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        local.extend_from_slice(&20u16.to_le_bytes());
        local.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8
        local.extend_from_slice(&0u16.to_le_bytes()); // store
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0x21u16.to_le_bytes()); // 1980-01-01
        local.extend_from_slice(&crc.to_le_bytes());
        local.extend_from_slice(&(dados.len() as u32).to_le_bytes());
        local.extend_from_slice(&(dados.len() as u32).to_le_bytes());
        local.extend_from_slice(&(n.len() as u16).to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(n);
        zip.extend_from_slice(&local);
        zip.extend_from_slice(dados);
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&local[6..30]);
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(n);
    }
    let inicio_central = zip.len() as u32;
    zip.extend_from_slice(&central);
    zip.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&(arquivos.len() as u16).to_le_bytes());
    zip.extend_from_slice(&(arquivos.len() as u16).to_le_bytes());
    zip.extend_from_slice(&(central.len() as u32).to_le_bytes());
    zip.extend_from_slice(&inicio_central.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    if let Some(pai) = destino.parent() { let _ = std::fs::create_dir_all(pai); }
    capixaba_frontend::write_atomic(destino, &zip).map_err(|e| e.to_string())?;
    Ok(arquivos.len())
}

/// Restaura backup .zip (método store) para dentro do `cache`,
/// validando caminhos contra zip-slip e ignorando arquivos `.sav`.
pub fn importar_backup(origem: &Path, cache: &Path) -> Result<usize, String> {
    fn u16_le(b: &[u8], i: usize) -> Option<u16> {
        b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]]))
    }
    fn u32_le(b: &[u8], i: usize) -> Option<u32> {
        b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    let zip = std::fs::read(origem).map_err(|e| format!("não li o backup: {e}"))?;
    let eocd = (0..=zip.len().saturating_sub(22))
        .rev()
        .find(|&i| zip.get(i..i + 4) == Some(&0x0605_4b50u32.to_le_bytes()))
        .ok_or("arquivo não parece um ZIP válido")?;
    let total = u16_le(&zip, eocd + 10).ok_or("cabeçalho ZIP truncado")? as usize;
    let cd_size = u32_le(&zip, eocd + 12).ok_or("cabeçalho ZIP truncado")? as usize;
    let cd_off = u32_le(&zip, eocd + 16).ok_or("cabeçalho ZIP truncado")? as usize;
    if cd_off.checked_add(cd_size).is_none_or(|fim| fim > zip.len()) {
        return Err("diretório central do ZIP inválido".into());
    }
    let mut pos = cd_off;
    let mut restaurados = 0usize;
    for _ in 0..total {
        if zip.get(pos..pos + 4) != Some(&0x0201_4b50u32.to_le_bytes()) {
            return Err("entrada inválida no ZIP".into());
        }
        let metodo = u16_le(&zip, pos + 10).ok_or("entrada truncada")?;
        let tam_comp = u32_le(&zip, pos + 20).ok_or("entrada truncada")? as usize;
        let tam_orig = u32_le(&zip, pos + 24).ok_or("entrada truncada")? as usize;
        let n_len = u16_le(&zip, pos + 28).ok_or("entrada truncada")? as usize;
        let ex_len = u16_le(&zip, pos + 30).ok_or("entrada truncada")? as usize;
        let cm_len = u16_le(&zip, pos + 32).ok_or("entrada truncada")? as usize;
        let loc_off = u32_le(&zip, pos + 42).ok_or("entrada truncada")? as usize;
        let nome_bytes = zip.get(pos + 46..pos + 46 + n_len).ok_or("nome truncado")?;
        let nome = std::str::from_utf8(nome_bytes).map_err(|_| "nome inválido no ZIP")?;
        pos += 46 + n_len + ex_len + cm_len;
        if nome.ends_with('/') {
            continue;
        }
        if nome.is_empty()
            || nome.starts_with('/')
            || nome.contains('\\')
            || nome.contains('\0')
            || nome.contains(':')
            || nome.split('/').any(|c| c.is_empty() || c == "." || c == "..")
        {
            return Err(format!("caminho inseguro no backup: {nome}"));
        }
        if nome.ends_with(".sav") || nome.contains(".sav.") {
            continue;
        }
        if metodo != 0 || tam_comp != tam_orig {
            return Err(format!("backup usa compressão não suportada em {nome}"));
        }
        if zip.get(loc_off..loc_off + 4) != Some(&0x0403_4b50u32.to_le_bytes()) {
            return Err("cabeçalho local inválido no ZIP".into());
        }
        let loc_n = u16_le(&zip, loc_off + 26).ok_or("cabeçalho local truncado")? as usize;
        let loc_ex = u16_le(&zip, loc_off + 28).ok_or("cabeçalho local truncado")? as usize;
        let dados_ini = loc_off + 30 + loc_n + loc_ex;
        let dados = zip
            .get(dados_ini..dados_ini + tam_orig)
            .ok_or("dados truncados no ZIP")?;
        let destino = cache.join(nome);
        if let Some(pai) = destino.parent() {
            std::fs::create_dir_all(pai).map_err(|e| e.to_string())?;
        }
        capixaba_frontend::write_atomic(&destino, dados).map_err(|e| e.to_string())?;
        restaurados += 1;
    }
    Ok(restaurados)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_mudo_mono() {
        let mut s = [1000i16, -1000, 2000, 0];
        aplicar_volume(&mut s, 50, false, false);
        assert_eq!(s, [500, -500, 1000, 0]);
        aplicar_volume(&mut s, 100, false, true);
        assert_eq!(s, [0, 0, 500, 500]);
        aplicar_volume(&mut s, 100, true, false);
        assert_eq!(s, [0, 0, 0, 0]);
    }

    #[test]
    fn data_hora_formata() {
        // 2026-12-20T00:00:00Z = 1797724800; o dia pode variar
        // com o fuso da máquina, mas o formato é fixo.
        let texto = formatar_data_hora(1_797_724_800);
        assert_eq!(texto.len(), "20/12/2026 às 00:00".len(), "{texto}");
        assert!(texto.contains("/2026 às "), "{texto}");
    }

    #[test]
    fn backup_exporta_e_importa_com_seguranca() {
        let base = std::env::temp_dir().join(format!("nox-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let origem = base.join("orig");
        let destino = base.join("dest");
        std::fs::create_dir_all(origem.join("sub")).unwrap();
        std::fs::write(origem.join("configuracoes.txt"), b"tema=escuro\n").unwrap();
        std::fs::write(origem.join("sub/estado.txt"), b"dados").unwrap();
        let zip = base.join("backup.zip");
        assert_eq!(exportar_backup(&origem, &zip).unwrap(), 2);
        assert_eq!(importar_backup(&zip, &destino).unwrap(), 2);
        assert_eq!(
            std::fs::read(destino.join("configuracoes.txt")).unwrap(),
            b"tema=escuro\n"
        );
        assert_eq!(std::fs::read(destino.join("sub/estado.txt")).unwrap(), b"dados");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn backup_rejeita_zip_slip() {
        let base = std::env::temp_dir().join(format!("nox-zipslip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let nome = b"../fora.txt";
        let dados = b"x";
        let mut zip = Vec::new();
        zip.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        zip.extend_from_slice(&20u16.to_le_bytes());
        zip.extend_from_slice(&[0u8; 12]);
        zip.extend_from_slice(&(dados.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(dados.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(nome.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(nome);
        zip.extend_from_slice(dados);
        let cd_off = zip.len() as u32;
        let mut cd = Vec::new();
        cd.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&[0u8; 12]);
        cd.extend_from_slice(&(dados.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(dados.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(nome.len() as u16).to_le_bytes());
        cd.extend_from_slice(&[0u8; 12]);
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(nome);
        zip.extend_from_slice(&cd);
        zip.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        zip.extend_from_slice(&[0u8; 4]);
        zip.extend_from_slice(&1u16.to_le_bytes());
        zip.extend_from_slice(&1u16.to_le_bytes());
        zip.extend_from_slice(&(cd.len() as u32).to_le_bytes());
        zip.extend_from_slice(&cd_off.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        let caminho = base.join("mal.zip");
        std::fs::write(&caminho, zip).unwrap();
        let err = importar_backup(&caminho, &base.join("cache")).unwrap_err();
        assert!(err.contains("inseguro"), "{err}");
        let _ = std::fs::remove_dir_all(&base);
    }
}
