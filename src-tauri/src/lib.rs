use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex};
use tauri::{
    Manager, Runtime,
    http::{Request, Response, StatusCode}
};
use tauri_plugin_log::{
    RotationStrategy, Target, TargetKind,
    log::{LevelFilter, error, info, warn}
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum CullState {
    Pending,
    Keep,
    Delete
}

#[derive(Serialize)]
struct UndoResult {
    index: usize,
    status: CullState
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageInfo {
    pub basename: String,
    pub status: CullState
}

/// The currently opened directory and its images.
struct Session {
    dir: PathBuf,
    images: Vec<ImageInfo>,
    history: Vec<(usize, CullState)> // (index, previous state)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionInfo {
    dir: PathBuf,
    images: Vec<ImageInfo>,
    can_undo: bool // for undo button disabling
}

struct AppState {
    /// Replaced as a whole whenever a new directory is chosen, so the directory
    /// and its images are always read consistently. `None` until then.
    session: Mutex<Option<Session>>
}

#[tauri::command]
fn get_session<R: Runtime>(app: tauri::AppHandle<R>) -> Option<SessionInfo> {
    let state = app.state::<AppState>();
    let session = state.session.lock().unwrap();

    session.as_ref().map(|s| SessionInfo {
        dir: s.dir.clone(),
        images: s.images.clone(),
        can_undo: !s.history.is_empty()
    })
}

fn generate_image_response<R: Runtime>(
    app: tauri::AppHandle<R>,
    request: Request<Vec<u8>>
) -> Response<Vec<u8>> {
    let path_str = request.uri().path();
    let index = match path_str.trim_start_matches('/').parse::<usize>() {
        Ok(i) => i,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .header("Access-Control-Allow-Origin", "*")
                .body(b"Invalid image index".to_vec())
                .unwrap();
        }
    };

    let state = app.state::<AppState>();

    let (path, basename) = {
        let session = state.session.lock().unwrap();
        let Some((dir, image)) =
            session.as_ref().and_then(|s| Some((&s.dir, s.images.get(index)?)))
        else {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .header("Cache-Control", "no-store")
                .body(b"Image index out of bounds".to_vec())
                .unwrap();
        };
        (dir.join(&image.basename), image.basename.clone())
    };

    match std::fs::read(&path) {
        Ok(bytes) => {
            // Update window title to the currently open image.
            if let Some(window) = app.get_webview_window("main") {
                let title = format!("KullFlow - {basename}");

                if let Err(e) = window.set_title(&title) {
                    warn!("Failed to update window title on image load: {e}");
                }
            }

            Response::builder()
                .status(StatusCode::OK)
                .header(
                    "Content-Type",
                    mime_guess::from_path(&path).first_or_octet_stream().as_ref()
                )
                // Indices are reused when a different directory is selected.
                .header("Cache-Control", "no-store")
                .header("Access-Control-Allow-Origin", "*")
                .body(bytes)
                .unwrap()
        }
        Err(e) => {
            error!("Failed to read image {}: {e}", path.display());

            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .header("Cache-Control", "no-store")
                .header("Access-Control-Allow-Origin", "*")
                .body(e.to_string().into_bytes())
                .unwrap()
        }
    }
}

#[tauri::command]
fn init_images<R: Runtime>(app: tauri::AppHandle<R>, dir: PathBuf) -> Result<usize, String> {
    let mut entries = std::fs::read_dir(&dir).map_err(|e| {
        error!("Failed to read directory: {e}");
        e.to_string()
    })?;
    let mut images = Vec::new();

    while let Some(entry) = entries.next() {
        let path = entry
            .map_err(|e| {
                error!("Failed to read directory entry: {e}");
                e.to_string()
            })?
            .path();

        // Ignore non-image files.
        let mime = mime_guess::from_path(&path).first_or_octet_stream();
        if mime.type_() != mime::IMAGE {
            continue;
        }

        // Only accept valid UTF-8 filenames to ensure they can be opened later.
        if path.is_file()
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
        {
            images.push(ImageInfo { basename: name.to_owned(), status: CullState::Pending });
        }
    }

    // Sort images; compare them for case-insensitive differences, if indeterminate (equal), compare basenames as is.
    // Lowercase all names once, to avoid re-lowercasing, and consequently cluttering memory.
    let mut lowercase_names: Vec<(String, ImageInfo)> =
        images.into_iter().map(|img| (img.basename.to_lowercase(), img)).collect();

    lowercase_names.sort_by(|(lc_a, a), (lc_b, b)| {
        alphanumeric_sort::compare_str(lc_a, lc_b)
            .then_with(|| alphanumeric_sort::compare_str(&a.basename, &b.basename))
    });

    let images: Vec<ImageInfo> = lowercase_names.into_iter().map(|(_, img)| img).collect();

    let state = app.state::<AppState>();
    let images_len = images.len();
    *state.session.lock().unwrap() = Some(Session { dir, images, history: Vec::new() });

    info!("Initialized app state with {images_len} images");

    Ok(images_len)
}

#[tauri::command]
fn set_image_status<R: Runtime>(
    app: tauri::AppHandle<R>,
    index: usize,
    status: CullState
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut session = state.session.lock().unwrap();

    let Some(session) = session.as_mut().filter(|s| index < s.images.len()) else {
        return Err("Image index out of bounds".into());
    };

    let image = &mut session.images[index];

    if image.status != status {
        let previous = std::mem::replace(&mut image.status, status);
        session.history.push((index, previous));
    }

    Ok(())
}

#[tauri::command]
fn undo<R: Runtime>(app: tauri::AppHandle<R>) -> Result<Option<UndoResult>, String> {
    let state = app.state::<AppState>();
    let mut session = state.session.lock().unwrap();

    let Some(session) = session.as_mut() else {
        return Err("No session is open".into());
    };

    let Some((index, previous)) = session.history.pop() else {
        return Ok(None);
    };

    session.images[index].status = previous;

    Ok(Some(UndoResult { index, status: previous }))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if let Err(e) = tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(if cfg!(debug_assertions) { LevelFilter::Trace } else { LevelFilter::Info })
                // Disable tao's warnings, as they clutter the logs.
                .level_for("tao", LevelFilter::Error)
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::LogDir { file_name: Some("kullflow.log".into()) })
                ])
                .rotation_strategy(RotationStrategy::KeepSome(5))
                .max_file_size(1_000_000)
                .build()
        )
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("image", |ctx, request| {
            let app = ctx.app_handle().clone();
            generate_image_response(app, request)
        })
        .setup(|app| {
            app.manage(AppState { session: Mutex::new(None) });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_session, init_images, set_image_status, undo])
        .run(tauri::generate_context!())
    {
        error!("Failed to start KullFlow: {e}");
    }
}
