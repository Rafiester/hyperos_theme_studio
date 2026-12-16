//! Isolated development-only CLI harness for controlled Phase 3.2.2 BAK
//! reconstruction and single-PNG modification experiments.
//!
//! Compiled ONLY when `--features experimental-bak-harness` is explicitly
//! enabled. Never bundled into the production installer or portable ZIP.

use mi_theme_studio_lib::error::{AppError, AppResult};
use mi_theme_studio_lib::package::bak::{
    descriptor,
    modified::{self, ExportAuthorization, ModifiedSelection},
    rights,
    writer::{Companion, ExportMode},
    Backup,
};
use serde_json::json;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

fn usage() -> ! {
    eprintln!(
        "bak-experiment (isolated dev-only harness — NOT a production release tool)\n\
         Usage:\n\
         \x20 bak-experiment inspect-descriptor <bak> <descript.xml>\n\
         \x20 bak-experiment control-reconstruct <input-bak> <dest-dir> <report-json>\n\
         \x20 bak-experiment candidate-replace-png --input <bak> --source-sha256 <hex> \\\n\
         \x20   --theme <root-id> --code <code> --local-id <id> --archive <tar-mrc-path> \\\n\
         \x20   --entry <zip-entry-path> --replacement <png-path> --dest <dest-dir> \\\n\
         \x20   [--include-adjusted-descriptor] [--report <report-json>]\n\
         \x20 bak-experiment verify --source <bak> --modified <bak> --manifest <manifest.json> \\\n\
         \x20   --replacement <png-path> [--report <report-json>]\n\
         \x20 bak-experiment diagnostic-noop-zip --input <bak> --theme <root-id> --code <code> \\\n\
         \x20   --local-id <id> --archive <tar-mrc-path> --entry <zip-entry-path> \\\n\
         \x20   [--dest <dest-dir>] [--report <report-json>]\n\
         \x20 bak-experiment inspect-rights --input <bak> --code <code> --sha1 <40-hex>"
    );
    std::process::exit(2);
}

fn write_json_new(path: &Path, value: &serde_json::Value) -> AppResult<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|_| AppError::invalid("Could not encode JSON report."))?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(())
}

fn take_flag(args: &[String], name: &str) -> Option<String> {
    args.windows(2)
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1].clone())
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|arg| arg == name)
}

fn run() -> AppResult<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        usage();
    };
    match cmd {
        "inspect-descriptor" => {
            if args.len() != 3 {
                usage();
            }
            let backup = Backup::open(Path::new(&args[1]))?;
            let xml = fs::read(Path::new(&args[2]))?;
            let info = descriptor::inspect(
                &xml,
                backup.len() as u64,
                backup.header_ref().payload_offset,
                backup.terminator_len(),
            )?;
            println!(
                "{}",
                serde_json::to_string_pretty(&info).map_err(|_| AppError::invalid("JSON encode error"))?
            );
            Ok(())
        }
        "control-reconstruct" => {
            if args.len() != 4 {
                usage();
            }
            let input = PathBuf::from(&args[1]);
            let dest = PathBuf::from(&args[2]);
            let report = PathBuf::from(&args[3]);
            let backup = Backup::open(&input)?;
            let name = input
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| AppError::invalid("Invalid input backup filename."))?;
            let before_sha = backup.fingerprint()?;
            let companion = Companion::adjacent(&input);
            let companion_info = companion
                .bytes()
                .map(|b| {
                    descriptor::inspect(
                        b,
                        backup.len() as u64,
                        backup.header_ref().payload_offset,
                        backup.terminator_len(),
                    )
                })
                .transpose()?;
            let export = backup.export_unmodified(name, &dest, ExportMode::Reconstruct, &companion, true)?;
            let after_sha = backup.fingerprint()?;
            let out_backup = Backup::open(&dest.join(name))?;
            let out_sha = out_backup.fingerprint()?;
            let payload = json!({
                "ok": before_sha == after_sha && before_sha == out_sha && export.byte_identical,
                "harness": "bak-experiment (dev-only)",
                "mode": "control-reconstruct",
                "sourceSha256Before": before_sha,
                "sourceSha256After": after_sha,
                "outputSha256": out_sha,
                "export": export,
                "companion": companion_info,
            });
            write_json_new(&report, &payload)?;
            println!("{}", serde_json::to_string_pretty(&payload).unwrap());
            Ok(())
        }
        "candidate-replace-png" => {
            let input = PathBuf::from(take_flag(&args, "--input").unwrap_or_else(|| usage()));
            let source_sha = take_flag(&args, "--source-sha256").unwrap_or_else(|| usage());
            let theme = take_flag(&args, "--theme").unwrap_or_else(|| usage());
            let code = take_flag(&args, "--code").unwrap_or_else(|| usage());
            let local_id = take_flag(&args, "--local-id").unwrap_or_else(|| usage());
            let archive = take_flag(&args, "--archive").unwrap_or_else(|| usage());
            let entry = take_flag(&args, "--entry").unwrap_or_else(|| usage());
            let replacement_path = PathBuf::from(take_flag(&args, "--replacement").unwrap_or_else(|| usage()));
            let dest = PathBuf::from(take_flag(&args, "--dest").unwrap_or_else(|| usage()));
            let include_adjusted = has_flag(&args, "--include-adjusted-descriptor");
            let report_path = take_flag(&args, "--report").map(PathBuf::from);

            let backup = Backup::open(&input)?;
            let name = input
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| AppError::invalid("Invalid input backup filename."))?;
            let replacement_png = fs::read(&replacement_path)?;
            let companion = Companion::adjacent(&input);
            let sel = ModifiedSelection {
                theme_local_id: &theme,
                resource_code: &code,
                local_id: &local_id,
                archive_path: &archive,
                entry_path: &entry,
            };
            let result = modified::export_single_png(
                &backup,
                name,
                &source_sha,
                &sel,
                &replacement_png,
                &dest,
                &companion,
                include_adjusted,
                ExportAuthorization::ExperimentalHarness,
                |_, _, _| Ok(()),
            )?;
            let verify = modified::verify_modified_files(
                &input,
                &dest.join(&result.backup_filename),
                &result.manifest.changed_tar_entries,
                (&code, &local_id),
                &entry,
                &replacement_png,
            )?;
            let payload = json!({
                "ok": verify.ok,
                "harness": "bak-experiment (dev-only)",
                "result": result,
                "independentVerification": verify,
            });
            if let Some(rp) = report_path {
                write_json_new(&rp, &payload)?;
            }
            println!("{}", serde_json::to_string_pretty(&payload).unwrap());
            Ok(())
        }
        "verify" => {
            let source = PathBuf::from(take_flag(&args, "--source").unwrap_or_else(|| usage()));
            let modified_path = PathBuf::from(take_flag(&args, "--modified").unwrap_or_else(|| usage()));
            let manifest_path = PathBuf::from(take_flag(&args, "--manifest").unwrap_or_else(|| usage()));
            let replacement_path = PathBuf::from(take_flag(&args, "--replacement").unwrap_or_else(|| usage()));
            let report_path = take_flag(&args, "--report").map(PathBuf::from);

            let manifest: serde_json::Value = serde_json::from_slice(&fs::read(&manifest_path)?)
                .map_err(|_| AppError::invalid("Invalid change-manifest.json."))?;
            let changed = manifest["changedTarEntries"]
                .as_array()
                .filter(|arr| arr.len() == 2)
                .ok_or_else(|| AppError::invalid("Manifest missing changedTarEntries."))?;
            let changed_pair = [
                changed[0].as_str().ok_or_else(|| AppError::invalid("Invalid changedTarEntries[0]."))?.to_owned(),
                changed[1].as_str().ok_or_else(|| AppError::invalid("Invalid changedTarEntries[1]."))?.to_owned(),
            ];
            let code = manifest["resourceCode"].as_str().ok_or_else(|| AppError::invalid("Missing resourceCode."))?;
            let local_id = manifest["localId"].as_str().ok_or_else(|| AppError::invalid("Missing localId."))?;
            let entry = manifest["resourcePath"].as_str().ok_or_else(|| AppError::invalid("Missing resourcePath."))?;
            let replacement_png = fs::read(&replacement_path)?;

            let verify = modified::verify_modified_files(
                &source,
                &modified_path,
                &changed_pair,
                (code, local_id),
                entry,
                &replacement_png,
            )?;
            let payload = json!({
                "ok": verify.ok,
                "harness": "bak-experiment (dev-only)",
                "verification": verify,
            });
            if let Some(rp) = report_path {
                write_json_new(&rp, &payload)?;
            }
            println!("{}", serde_json::to_string_pretty(&payload).unwrap());
            Ok(())
        }
        "diagnostic-noop-zip" => {
            let input = PathBuf::from(take_flag(&args, "--input").unwrap_or_else(|| usage()));
            let theme = take_flag(&args, "--theme").unwrap_or_else(|| usage());
            let code = take_flag(&args, "--code").unwrap_or_else(|| usage());
            let local_id = take_flag(&args, "--local-id").unwrap_or_else(|| usage());
            let archive = take_flag(&args, "--archive").unwrap_or_else(|| usage());
            let entry = take_flag(&args, "--entry").unwrap_or_else(|| usage());
            let dest = take_flag(&args, "--dest").map(PathBuf::from);
            let report_path = take_flag(&args, "--report").map(PathBuf::from);

            let backup = Backup::open(&input)?;
            let name = input
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| AppError::invalid("Invalid input backup filename."))?;
            let companion = Companion::adjacent(&input);
            let sel = ModifiedSelection {
                theme_local_id: &theme,
                resource_code: &code,
                local_id: &local_id,
                archive_path: &archive,
                entry_path: &entry,
            };
            let diag = modified::diagnostic_noop_zip(&backup, name, &sel, dest.as_deref(), &companion)?;
            let payload = json!({
                "ok": true,
                "harness": "bak-experiment (dev-only)",
                "diagnostic": diag,
            });
            if let Some(rp) = report_path {
                write_json_new(&rp, &payload)?;
            }
            println!("{}", serde_json::to_string_pretty(&payload).unwrap());
            Ok(())
        }
        "inspect-rights" => {
            let input = PathBuf::from(take_flag(&args, "--input").unwrap_or_else(|| usage()));
            let code = take_flag(&args, "--code").unwrap_or_else(|| usage());
            let sha1_hex = take_flag(&args, "--sha1").unwrap_or_else(|| usage());
            let backup = Backup::open(&input)?;
            let info = rights::inspect_component_binding(&backup, &code, Some(&sha1_hex))?;
            println!("{}", serde_json::to_string_pretty(&info).unwrap());
            Ok(())
        }
        _ => usage(),
    }
}

fn main() {
    if let Err(err) = run() {
        eprintln!("ERROR [{}]: {}", err.code, err.message);
        std::process::exit(1);
    }
}
