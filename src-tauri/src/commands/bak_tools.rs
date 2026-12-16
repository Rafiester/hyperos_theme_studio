//! Explicit draft planning and persistence commands. Original archives are read-only.
use super::*;
use crate::package::bak::ThemeFiles;
use bak_draft::{persistence, Candidate, DRAFT_LIMIT};
use std::collections::BTreeMap;

const MAX_PLAN: usize = 32;
const PAGE_SIZE: usize = 100;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Input {
    File { file: String },
    Theme { theme: usize, path: String, rev: u64 },
    Reference { path: String, rev: u64 },
    Transform { file: Option<String>, operation: Transform },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase", deny_unknown_fields)]
pub(crate) enum Transform {
    Resize { width: u32, height: u32 },
    Crop { x: u32, y: u32, width: u32, height: u32, target_width: u32, target_height: u32 },
    Recolor { red: u8, green: u8, blue: u8 },
    Opacity { percent: u8 },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    path: String,
    rev: u64,
    input: Input,
}

#[derive(Serialize)]
pub struct Row {
    path: String,
    identity: Option<Identity>,
    original: Option<FileInfo>,
    proposed: Option<FileInfo>,
    error: Option<AppError>,
}

#[derive(Serialize)]
pub struct Review { id: Option<u64>, rows: Vec<Row> }

fn local_image(path: &str) -> AppResult<Vec<u8>> {
    let file = std::fs::File::open(path)?;
    if !file.metadata()?.is_file() { return Err(AppError::invalid("Choose a regular image file.")); }
    let mut bytes = Vec::new();
    file.take(bak_draft::ASSET_LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > bak_draft::ASSET_LIMIT { return Err(AppError::new("limit", "The image exceeds 8 MiB.")); }
    Ok(bytes)
}

fn bounded_dimensions(width: u32, height: u32) -> AppResult<()> {
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 4 * 1024 * 1024 {
        return Err(AppError::new("limit", "Enter positive dimensions within four megapixels."));
    }
    Ok(())
}

fn transform_image(data: &[u8], operation: Transform, original_format: &str) -> AppResult<Vec<u8>> {
    use image::{codecs::{jpeg::JpegEncoder, png::PngEncoder}, imageops, ExtendedColorType, ImageEncoder, ImageFormat, ImageReader, Limits};
    use std::io::Cursor;
    let format = image::guess_format(data).map_err(|_| AppError::invalid("Invalid source image."))?;
    let mut rgba = match format {
        ImageFormat::Png => {
            let (w, h, pixels) = crate::package::ninepatch::inspect_experimental_png(data)?;
            image::RgbaImage::from_raw(w, h, pixels).ok_or_else(|| AppError::invalid("Invalid PNG pixels."))?
        }
        ImageFormat::Jpeg => {
            let (w, h) = ImageReader::with_format(Cursor::new(data), format).into_dimensions().map_err(|_| AppError::invalid("Invalid JPEG header."))?;
            bounded_dimensions(w, h)?;
            let mut reader = ImageReader::with_format(Cursor::new(data), format);
            let mut limits = Limits::default();
            limits.max_image_width = Some(w);
            limits.max_image_height = Some(h);
            limits.max_alloc = Some(64 * 1024 * 1024);
            reader.limits(limits);
            reader.decode().map_err(|_| AppError::invalid("Invalid JPEG pixels."))?.into_rgba8()
        }
        _ => return Err(AppError::invalid("Only ordinary PNG and JPEG sources are supported.")),
    };
    match operation {
        Transform::Resize { width, height } => {
            bounded_dimensions(width, height)?;
            rgba = imageops::resize(&rgba, width, height, imageops::FilterType::Lanczos3);
        }
        Transform::Crop { x, y, width, height, target_width, target_height } => {
            bounded_dimensions(width, height)?;
            bounded_dimensions(target_width, target_height)?;
            if x.checked_add(width).is_none_or(|end| end > rgba.width()) || y.checked_add(height).is_none_or(|end| end > rgba.height()) {
                return Err(AppError::invalid("The crop must fit in the source image."));
            }
            let cropped = imageops::crop_imm(&rgba, x, y, width, height).to_image();
            rgba = if (width, height) == (target_width, target_height) { cropped }
                else { imageops::resize(&cropped, target_width, target_height, imageops::FilterType::Lanczos3) };
        }
        Transform::Recolor { red, green, blue } => for pixel in rgba.pixels_mut() {
            let shade = (54 * u16::from(pixel[0]) + 183 * u16::from(pixel[1]) + 19 * u16::from(pixel[2])) >> 8;
            for (channel, color) in pixel.0[..3].iter_mut().zip([red, green, blue]) { *channel = (shade * u16::from(color) / 255) as u8; }
        },
        Transform::Opacity { percent } => {
            if percent > 100 || original_format == "JPEG" { return Err(AppError::invalid("Opacity adjustment requires PNG and a value from 0 to 100 percent.")); }
            for pixel in rgba.pixels_mut() { pixel[3] = (u16::from(pixel[3]) * u16::from(percent) / 100) as u8; }
        }
    }
    let mut encoded = Vec::new();
    let (width, height) = rgba.dimensions();
    match original_format {
        "PNG" => PngEncoder::new(&mut encoded).write_image(rgba.as_raw(), width, height, ExtendedColorType::Rgba8),
        "JPEG" if rgba.pixels().all(|pixel| pixel[3] == 255) => {
            let rgb = image::DynamicImage::ImageRgba8(rgba).into_rgb8();
            JpegEncoder::new_with_quality(&mut encoded, 93).write_image(rgb.as_raw(), width, height, ExtendedColorType::Rgb8)
        }
        _ => return Err(AppError::invalid("The image cannot be encoded in the destination format without losing transparency.")),
    }.map_err(|e| AppError::invalid(format!("Could not encode the image: {e}")))?;
    Ok(encoded)
}

fn source_allowed(path: &str, bak: bool) -> bool {
    let (outer, entry) = paths::split_nested(path);
    let name = entry.unwrap_or(outer);
    bak_draft::safe_member(name) && bak_draft::safe_member(outer)
        && !outer.starts_with("metadata/") && !outer.starts_with("preview/")
        && !matches!(outer, "description.xml" | "descript.xml")
        && matches!(paths::extension(name).as_str(), "png" | "jpg" | "jpeg" | "xml" | "maml")
        && !name.to_ascii_lowercase().ends_with(".9.png") && (!bak || entry.is_some() || !name.ends_with(".xml"))
}

#[derive(Serialize)]
pub struct Page { files: Vec<FileInfo>, total: usize }

#[tauri::command]
pub async fn bak_mix_catalog(app: AppHandle, theme: Option<usize>, query: String, offset: usize) -> AppResult<Page> {
    blocking(app, move |state, _| {
        let matches = |files: &BTreeMap<String, BlobRef>, bak: bool| {
            let query = query.trim().to_lowercase();
            let filtered = files.iter().filter(|(path, _)| source_allowed(path, bak) && path.to_lowercase().contains(&query));
            let total = filtered.clone().count();
            Page { total, files: filtered.skip(offset).take(PAGE_SIZE).map(|(path, blob)| file_info(path, blob, blob.rev, "original")).collect() }
        };
        if let Some(theme) = theme {
            let source = lock(&state.main).as_ref().and_then(|p| p.backup.as_ref()).map(|b| b.source.clone()).ok_or_else(AppError::no_project)?;
            Ok(matches(&source.theme_files(theme)?.files, true))
        } else {
            let reference = lock(&state.reference);
            let reference = reference.as_ref().ok_or_else(|| AppError::invalid("Open a local MTZ or ZIP reference package first."))?;
            Ok(matches(&reference.files, false))
        }
    }).await
}

fn validate_input(input: Input, state: &AppState, source: &crate::package::bak::Backup, active_theme: usize,
    path: &str, identity: &Identity, original: &BlobRef, current: &BlobRef,
    cached_theme: &mut Option<(usize, ThemeFiles)>) -> AppResult<Option<BlobRef>> {
    let copied = match input {
        Input::File { file } => return bak_draft::replace_image(path, original, local_image(&file)?),
        Input::Transform { file, operation } => {
            let original = original.load(bak_draft::ASSET_LIMIT as u64)?;
            let format = original.probe().format.ok_or_else(|| AppError::invalid("The destination image format is unsupported."))?;
            // Validate the current and original formats before decoding an external input.
            let current = current.load(bak_draft::ASSET_LIMIT as u64)?;
            let bytes = file.as_deref().map(local_image).transpose()?;
            return bak_draft::replace_image(path, &original, transform_image(bytes.as_deref().unwrap_or(&current.data), operation, format)?);
        }
        Input::Theme { theme, path, rev } => {
            if theme == active_theme || !source_allowed(&path, true) { return Err(AppError::invalid("Choose a resource from a different theme.")); }
            if cached_theme.as_ref().is_none_or(|(index, _)| *index != theme) {
                *cached_theme = Some((theme, source.theme_files(theme)?));
            }
            let (_, view) = cached_theme.as_ref().unwrap();
            view.files.get(&path).filter(|blob| blob.rev == rev).cloned().ok_or_else(bak_draft::stale)?
        }
        Input::Reference { path, rev } => {
            if !source_allowed(&path, false) { return Err(AppError::invalid("This reference resource cannot be mixed.")); }
            lock(&state.reference).as_ref().and_then(|p| p.files.get(&path)).filter(|b| b.rev == rev).cloned().ok_or_else(bak_draft::stale)?
        }
    };
    if bak_draft::editable_xml(identity) {
        let copied = copied.load(bak_draft::XML_LIMIT as u64)?;
        let text = std::str::from_utf8(&copied.data).map_err(|_| AppError::invalid("The source must be UTF-8 XML."))?;
        bak_draft::replace_xml(identity, original, text.to_owned())
    } else {
        let copied = copied.load(bak_draft::ASSET_LIMIT as u64)?;
        bak_draft::replace_image(path, original, copied.data.clone())
    }
}

#[tauri::command]
pub async fn bak_review_plan(app: AppHandle, session: u64, requests: Vec<Request>) -> AppResult<Review> {
    if requests.is_empty() || requests.len() > MAX_PLAN { return Err(AppError::invalid("A plan must contain 1 to 32 resources.")); }
    blocking(app, move |state, _| {
        let (source, theme, targets) = {
            let mut guard = lock(&state.main);
            let project = guard.as_mut().ok_or_else(AppError::no_project)?;
            let backup = project.backup.as_mut().filter(|b| b.draft.session == session).ok_or_else(bak_draft::stale)?;
            backup.draft.plan = None;
            let (source, theme) = (backup.source.clone(), backup.theme);
            let mut seen = BTreeSet::new();
            let targets = requests.iter().map(|request| {
                if !seen.insert(&request.path) { return Err(AppError::invalid("The plan repeats this destination.")); }
                project.draft_target(&request.path, request.rev).map(|(identity, original)| (identity, original, project.files[&request.path].clone()))
            }).collect::<Vec<_>>();
            (source, theme, targets)
        };
        let mut candidates = Vec::new();
        let mut rows = Vec::new();
        let mut pending_bytes = 0usize;
        let mut cached_theme = None;
        for (request, target) in requests.into_iter().zip(targets) {
            let mut row = Row { path: request.path.clone(), identity: None, original: None, proposed: None, error: None };
            let result = target.and_then(|(identity, original, current)| {
                row.identity = Some(identity.clone());
                let replacement = validate_input(request.input, state, &source, theme, &request.path, &identity, &original, &current, &mut cached_theme)?;
                let revision = original.rev;
                let original = original.load(bak_draft::ASSET_LIMIT as u64)?;
                let proposed = replacement.as_ref().unwrap_or(&original);
                pending_bytes += replacement.as_ref().map_or(0, |blob| blob.data.capacity());
                if pending_bytes > DRAFT_LIMIT { return Err(AppError::new("limit", "The proposed changes exceed 32 MiB.")); }
                row.original = Some(file_info(&row.path, &original, revision, "original"));
                row.proposed = Some(file_info(&row.path, proposed, replacement.as_ref().map_or(revision, |blob| blob.rev), "modified"));
                Ok(Candidate { path: request.path, rev: request.rev, identity, replacement })
            });
            match result { Ok(candidate) => candidates.push(candidate), Err(error) => row.error = Some(error) }
            rows.push(row);
        }
        if rows.iter().any(|row| row.error.is_some()) { return Ok(Review { id: None, rows }); }
        let mut guard = lock(&state.main);
        let project = guard.as_mut().filter(|p| p.backup.as_ref().is_some_and(|b| b.draft.session == session && b.theme == theme)).ok_or_else(bak_draft::stale)?;
        Ok(Review { id: Some(project.stage_candidates(candidates)?), rows })
    }).await
}

#[tauri::command]
pub async fn bak_apply_plan(app: AppHandle, id: u64, base: Option<DraftAnchor>) -> AppResult<DraftReply> {
    blocking(app, move |state, _| {
        let mut guard = lock(&state.main);
        let project = guard.as_mut().ok_or_else(AppError::no_project)?;
        let before = DraftBefore::capture(project, base);
        let draft = &mut project.backup.as_mut().ok_or_else(bak_draft::stale)?.draft;
        if draft.plan.as_ref().is_none_or(|plan| plan.id != id) { return Err(bak_draft::stale()); }
        let plan = draft.plan.take().unwrap();
        project.apply_candidates(&plan.candidates)?;
        Ok(draft_reply(project, before))
    }).await
}

#[tauri::command]
pub async fn bak_cancel_plan(app: AppHandle, id: u64) -> AppResult<()> {
    blocking(app, move |state, _| {
        if let Some(backup) = lock(&state.main).as_mut().and_then(|p| p.backup.as_mut()) {
            if backup.draft.plan.as_ref().is_some_and(|plan| plan.id == id) { backup.draft.plan = None; }
        }
        Ok(())
    }).await
}

#[tauri::command]
pub async fn bak_save_draft(app: AppHandle, destination: String) -> AppResult<ProjectSnapshot> {
    blocking(app, move |state, _| {
        let save = persistence::SaveDraft::capture(lock(&state.main).as_ref().ok_or_else(AppError::no_project)?)?;
        save.write(Path::new(&destination))?;
        let mut guard = lock(&state.main);
        let project = guard.as_mut().ok_or_else(AppError::no_project)?;
        save.mark_saved(project);
        Ok(snapshot(project, "main"))
    }).await
}

#[tauri::command]
pub async fn bak_open_draft(app: AppHandle, path: String, source: String) -> AppResult<ProjectSnapshot> {
    blocking(app, move |state, _| {
        let project = persistence::open(Path::new(&path), PathBuf::from(source))?;
        let snap = snapshot(&project, "main");
        *lock(&state.main) = Some(project);
        *lock(&state.last_autosave) = None;
        Ok(snap)
    }).await
}

#[cfg(test)]
#[test]
fn transforms_still_require_original_dimensions_and_transparency() {
    use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder};
    let mut source = Vec::new();
    PngEncoder::new(&mut source).write_image(&[20, 30, 40, 128].repeat(4), 2, 2, ExtendedColorType::Rgba8).unwrap();
    let original = crate::package::blob::Blob::new(source.clone(), crate::package::blob::Compression::Stored);
    let cropped = transform_image(&source, Transform::Crop { x: 0, y: 0, width: 1, height: 1, target_width: 2, target_height: 2 }, "PNG").unwrap();
    assert!(bak_draft::replace_image("icon.png", &original, cropped).is_ok());
    assert!(transform_image(&source, Transform::Crop { x: u32::MAX, y: 0, width: 2, height: 1, target_width: 2, target_height: 2 }, "PNG").is_err());
    let recolored = transform_image(&source, Transform::Recolor { red: 255, green: 0, blue: 0 }, "PNG").unwrap();
    assert!(bak_draft::replace_image("icon.png", &original, recolored).unwrap().is_some());
    let resized = transform_image(&source, Transform::Resize { width: 3, height: 3 }, "PNG").unwrap();
    assert_eq!(bak_draft::replace_image("icon.png", &original, resized).unwrap_err().code, "bak_dimensions");
    let faded = transform_image(&source, Transform::Opacity { percent: 0 }, "PNG").unwrap();
    assert_eq!(bak_draft::replace_image("icon.png", &original, faded).unwrap_err().code, "bak_transparency");
}
