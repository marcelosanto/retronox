# RetroNox — GB, GBC e GBA no Android e no desktop

Emulador de Game Boy, Game Boy Color e Game Boy Advance para
Android, Linux e Windows, com menu em português, biblioteca com
capas, saves, savestates, cheats, rewind e filtros de vídeo.
Sem RetroArch.

O núcleo de emulação é o
[capixaba-emu](https://github.com/marcelosanto/capixaba-emu)
(core GB/GBC/GBA em Rust + lógica compartilhada de frontend),
importado como biblioteca. Este repositório é só o aplicativo
Android/desktop (eframe/egui). No R36S, o RetroNox usa o
frontend SDL que vive no repo do core.

## Recursos

- **GB/GBC**: CPU, MBC1, MBC3 com RTC, MBC5, vídeo com paletas
  DMG e CGB, som completo e double-speed do GBC.
- **GBA**: ARM7TDMI (ARM e Thumb), BIOS emulada (HLE), vídeo
  nos modos 0–5, som PSG e DirectSound, saves SRAM, Flash e
  EEPROM detectados automaticamente.
- **ROMs** `.gb`, `.gbc` e `.gba`, inclusive dentro de `.zip`
  e `.7z`.
- **Save de bateria** automático ao lado da ROM, com backup da
  versão anterior e importação protegida de `.srm` do
  RetroArch, sem alterar o arquivo original.
- **Savestates** em 8 slots, com carregamento automático
  opcional ao abrir o jogo.
- **Cheats** com nomes legíveis, do banco incluído ou de
  arquivo manual por jogo.
- **Vídeo**: escala inteira, preencher, original ou esticar;
  suavização, filtro LCD, scanlines, ghosting, xBR/hqx 2x,
  correção de cor e paletas do GB.
- **Android**: biblioteca com capas automáticas, continuar
  jogando, favoritos e busca; paisagem e retrato, controles
  touch com direcional em cruz ou analógico, skins, molduras,
  vibração nos botões e suporte a gamepad. A pasta de jogos é
  escolhida pelo seletor do sistema (SAF) e fica lembrada.
- **PC (Linux e Windows)**: mesma interface em janela
  redimensionável, teclado remapeável e controle físico.

## Instalação

### Android

Instale o APK e, na primeira abertura, escolha a pasta de ROMs
pelo seletor do sistema. Os saves ficam junto dos jogos e
continuam portáveis entre plataformas.

### Windows

Baixe o zip portátil da release, extraia e abra o executável.
Sem ROM, ele abre o navegador de ROMs.

### Linux

Baixe o AppImage da release, dê permissão de execução e abra:

```sh
chmod +x retronox-*.AppImage
./retronox-*.AppImage
```

## Uso básico

- No Android, a tela inferior do jogo é tocável e os botões
  ficam na tela; com um controle físico conectado, os botões
  touch somem.
- Select+R salva e Select+L carrega o savestate do slot atual;
  Select+Start abre o menu.
- Os ajustes podem valer só para o jogo atual ou para todos.

## Compilar

Os dois repositórios ficam lado a lado, porque o core é uma
dependência por caminho (`../capixaba-emu`):

```sh
git clone https://github.com/marcelosanto/capixaba-emu
git clone https://github.com/marcelosanto/retronox
cd retronox
cargo test --locked --lib   # testes do app (desktop)
sh build-linux.sh           # zip desktop Linux
sh build-windows.sh         # zip desktop Windows (cross, mingw-w64)
sh build-apk.sh             # APK debug Android
sh build-apk.sh --bundle    # AAB sem assinatura
```

## Licença e créditos

MIT © Marcelo Santos — veja [LICENSE](LICENSE).

O banco de cheats incluído é derivado do
[libretro-database](https://github.com/libretro/libretro-database),
sob CC BY-SA 4.0, com atribuição no pacote. O banco mora no
repo do core e é incluído no APK/AppImage na compilação.
