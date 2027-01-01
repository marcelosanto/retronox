fn main() -> eframe::Result {
    let mut forcar_touch = false;
    for arg in std::env::args_os().skip(1) {
        match arg.to_str() {
            Some("--version" | "-V") => {
                println!("capixaba-emu {}", capixaba_emu::VERSION);
                return Ok(());
            }
            Some("--touch") => forcar_touch = true,
            _ => {}
        }
    }
    capixaba_eframe_teste::rodar_com_touch(forcar_touch)
}
