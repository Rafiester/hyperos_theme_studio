//! `themeres:` URI scheme serving package files and device screenshots to
//! `<img>` elements without sending bytes through IPC.
//!
//! URLs: `themeres://localhost/{main|ref}/{percent-encoded path}?v={rev}`
//! and `themeres://localhost/shot/{id}` (on Windows the webview uses
//! `http://themeres.localhost/...`).

use crate::project::classify::kind_of;
use crate::state::{lock, AppState};
use percent_encoding::percent_decode_str;
use std::sync::Arc;
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{AppHandle, Manager, Runtime};

fn mime(format: Option<&str>, kind: &str) -> &'static str {
    match format {
        Some("PNG") => "image/png",
        Some("JPEG") => "image/jpeg",
        Some("GIF") => "image/gif",
        Some("WEBP") => "image/webp",
        Some("BMP") => "image/bmp",
        Some("AVIF") => "image/avif",
        Some("OGG") => "audio/ogg",
        Some("MP3") => "audio/mpeg",
        Some("WAV") => "audio/wav",
        Some("MP4") => "video/mp4",
        _ if kind == "xml" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn respond(
    status: StatusCode,
    content_type: &str,
    body: Vec<u8>,
    cache: bool,
) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .header(
            header::CACHE_CONTROL,
            if cache {
                "max-age=31536000, immutable"
            } else {
                "no-store"
            },
        )
        .header("X-Content-Type-Options", "nosniff")
        // Fonts are always fetched in CORS mode, and the webview page lives on a
        // different origin than this scheme: without this header every font
        // preview silently falls back to the UI font.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(body)
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

pub fn handle<R: Runtime>(
    app: &AppHandle<R>,
    request: Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    let state = app.state::<AppState>();
    let raw_path = request.uri().path().trim_start_matches('/');
    let (slot, rest) = raw_path.split_once('/').unwrap_or((raw_path, ""));
    let decoded = percent_decode_str(rest).decode_utf8_lossy().into_owned();
    let not_found = || {
        respond(
            StatusCode::NOT_FOUND,
            "text/plain",
            b"not found".to_vec(),
            false,
        )
    };
    match slot {
        "main" | "ref" => {
            let guard = if slot == "main" {
                lock(&state.main)
            } else {
                lock(&state.reference)
            };
            let Some(project) = guard.as_ref() else {
                return not_found();
            };
            let has_flag = |flag| request.uri().query().is_some_and(|q| q.split('&').any(|part| part == flag));
            let explicit_original = has_flag("original=1");
            let status_bar = has_flag("statusbar=1");
            let control_center = has_flag("controlcenter=1");
            let screen_asset = has_flag("screenasset=1");
            let wallpaper = has_flag("wallpaper=1");
            let screen_font = has_flag("screenfont=1");
            let bounded_preview = status_bar || control_center || screen_asset || wallpaper || screen_font;
            let revision = request.uri().query().and_then(|query| query.split('&').find_map(|value| value.strip_prefix("v=")))
                .and_then(|value| value.parse::<u64>().ok());
            let effective = project.files.get(&decoded);
            let baseline = project.baseline.get(&decoded);
            let original = explicit_original || bounded_preview && effective.map(|blob| blob.rev) != revision
                && baseline.is_some_and(|blob| Some(blob.rev) == revision);
            let Some(blob) = (if original { baseline } else { effective }).cloned() else {
                return not_found();
            };
            let backup = project.backup.as_ref().map(|backup| backup.source.clone());
            let cache = backup.is_none();
            if (!cache || original || bounded_preview) && revision != Some(blob.rev) { return not_found(); }
            let limit = if wallpaper || screen_font { 8 * 1024 * 1024 }
                else if screen_asset { 2 * 1024 * 1024 }
                else if bounded_preview { 256 * 1024 }
                else { 64 * 1024 * 1024 };
            if bounded_preview && blob.len() as u64 > limit { return not_found(); }
            drop(guard);
            let data = if let Some(backup) = backup {
                if backup.check_source().is_err() { return not_found(); }
                let Ok(data) = blob.load(limit) else { return not_found() };
                let guard = if slot == "ref" { lock(&state.reference) } else { lock(&state.main) };
                let current = guard.as_ref().filter(|project| project.backup.as_ref().is_some_and(|current| Arc::ptr_eq(&current.source, &backup)))
                    .and_then(|project| if original { project.baseline.get(&decoded) } else { project.files.get(&decoded) });
                if current.is_none_or(|current| !Arc::ptr_eq(current, &blob)) { return not_found(); }
                data
            } else { blob };
            let probe = data.probe();
            if bounded_preview && !screen_font {
                let (Some(w), Some(h)) = (probe.width, probe.height) else { return not_found() };
                let (max_width, max_height, max_pixels) = if wallpaper { (6_000, 6_000, 12_000_000) }
                    else if screen_asset { (3_072, 3_072, 4_000_000) }
                    else { (512, if control_center { 512 } else { 6_000 }, 1_000_000) };
                if w == 0 || w > max_width || h == 0 || h > max_height || w * h > max_pixels {
                    return not_found();
                }
            }
            if screen_font && probe.format != Some("FONT") { return not_found(); }
            let content_type = mime(probe.format, kind_of(&decoded, probe));
            respond(StatusCode::OK, content_type, data.data.clone(), cache)
        }
        "bak-plan" => {
            let Some((id, row)) = decoded.split_once('/').and_then(|(id, row)| Some((id.parse::<u64>().ok()?, row.parse::<usize>().ok()?))) else { return not_found() };
            let guard = lock(&state.main);
            let Some(backup) = guard.as_ref().and_then(|project| project.backup.as_ref()) else { return not_found() };
            let Some(candidate) = backup.draft.plan.as_ref().filter(|plan| plan.id == id).and_then(|plan| plan.candidates.get(row)) else { return not_found() };
            let Some(blob) = &candidate.replacement else { return not_found() };
            if backup.source.check_source().is_err() { return not_found(); }
            let probe = blob.probe();
            respond(StatusCode::OK, mime(probe.format, kind_of(&candidate.path, probe)), blob.data.clone(), false)
        }
        "shot" => {
            let Ok(id) = decoded.parse::<u64>() else {
                return not_found();
            };
            let data: Option<Arc<Vec<u8>>> = lock(&state.screenshots)
                .iter()
                .find(|s| s.id == id)
                .map(|s| s.data.clone());
            match data {
                Some(data) => respond(StatusCode::OK, "image/png", data.as_ref().clone(), true),
                None => not_found(),
            }
        }
        _ => not_found(),
    }
}
