// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    use mi_theme_studio_lib::package::bak::{self, writer::ExportMode};
    let mut args = std::env::args_os().skip(1);
    let flag = args.next();
    if flag.as_deref().and_then(|arg| arg.to_str()) == Some("--export-bak") {
        let (Some(mode), Some(input), Some(destination), Some(output), None) =
            (args.next(), args.next(), args.next(), args.next(), args.next()) else {
                std::process::exit(2);
            };
        let mode = match mode.to_str() {
            Some("original") => ExportMode::Original,
            Some("reconstruct") => ExportMode::Reconstruct,
            _ => std::process::exit(2),
        };
        let result = bak::writer::export_file(input.as_ref(), destination.as_ref(), output.as_ref(), mode);
        std::process::exit(if matches!(result, Ok(true)) { 0 } else { 1 });
    }
    if flag.as_deref().and_then(|arg| arg.to_str()) == Some("--inspect-bak") {
        let (Some(input), Some(output), None) = (args.next(), args.next(), args.next()) else {
            std::process::exit(2);
        };
        let result = bak::inspect_file(input.as_ref(), output.as_ref());
        std::process::exit(if matches!(result, Ok(true)) { 0 } else { 1 });
    }
    mi_theme_studio_lib::run()
}
