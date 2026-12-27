use axum::{
    extract::{DefaultBodyLimit, Multipart, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use base64::Engine;
use luma_core::{
    DevelopmentConfig, OutputColorSpace, OutputFormat, Preset, Recipe, RenderingMode,
};
use luma_decode::{decode_raw_bytes, decode_raw_file, extract_embedded_preview, inspect_raw_file};
use luma_io::encode_image;
use luma_pipeline::{build_preview_cache, develop_from_cache, develop_raw, PipelineCache};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use walkdir::WalkDir;

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
struct WebAssets;

const RAW_EXTENSIONS: &[&str] = &[
    "dng", "arw", "cr2", "cr3", "nef", "nrw", "raf", "rw2", "orf", "pef", "srw", "raw", "tif",
    "tiff",
];

#[derive(Clone)]
pub struct ServerState {
    pub authorized_roots: Vec<PathBuf>,
    pub initial_file: Option<PathBuf>,
    pub upload_dir: PathBuf,
    pub caches: Arc<Mutex<HashMap<PathBuf, Arc<PipelineCache>>>>,
}

impl ServerState {
    /// Enforce strict path confinement within authorized roots or session upload directory.
    fn authorize_path(&self, raw_path: &str) -> std::result::Result<PathBuf, (StatusCode, String)> {
        let p = PathBuf::from(raw_path);
        let canon = p.canonicalize().map_err(|_| {
            (
                StatusCode::NOT_FOUND,
                format!("File not found: {}", p.display()),
            )
        })?;
        for root in &self.authorized_roots {
            if let Ok(rc) = root.canonicalize() {
                if canon.starts_with(&rc) {
                    return Ok(canon);
                }
            }
        }
        if let Ok(uc) = self.upload_dir.canonicalize() {
            if canon.starts_with(&uc) {
                return Ok(canon);
            }
        }
        Err((
            StatusCode::FORBIDDEN,
            "Access denied: path is outside authorized directories".to_string(),
        ))
    }

    fn get_or_build_cache(
        &self,
        path: &Path,
        max_edge: usize,
    ) -> std::result::Result<Arc<PipelineCache>, (StatusCode, String)> {
        {
            let guard = self.caches.lock().unwrap();
            if let Some(c) = guard.get(path) {
                if c.linear_rec2020.width.max(c.linear_rec2020.height) >= max_edge.min(c.raw_width.max(c.raw_height)) {
                    return Ok(Arc::clone(c));
                }
            }
        }
        let raw = decode_raw_file(path)
            .map_err(|e| (StatusCode::BAD_REQUEST, format!("Decode failed: {e}")))?;
        let cache = Arc::new(
            build_preview_cache(&raw, max_edge)
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Cache failed: {e}")))?,
        );
        let mut guard = self.caches.lock().unwrap();
        // Bound in-memory cache to 6 images so memory stays strictly controlled
        if guard.len() >= 6 {
            if let Some(first_key) = guard.keys().next().cloned() {
                guard.remove(&first_key);
            }
        }
        guard.insert(path.to_path_buf(), Arc::clone(&cache));
        Ok(cache)
    }
}

fn check_origin(headers: &HeaderMap) -> std::result::Result<(), (StatusCode, String)> {
    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        let ok = origin.starts_with("http://127.0.0.1")
            || origin.starts_with("http://localhost")
            || origin.starts_with("http://[::1]");
        if !ok {
            return Err((
                StatusCode::FORBIDDEN,
                format!("Blocked cross-origin request from {origin}"),
            ));
        }
    }
    Ok(())
}

#[derive(Serialize)]
struct FileEntry {
    name: String,
    path: String,
    size_bytes: u64,
    format: String,
}

#[derive(Serialize)]
struct FilesResponse {
    roots: Vec<String>,
    initial_file: Option<String>,
    files: Vec<FileEntry>,
}

async fn api_files(State(st): State<ServerState>) -> Json<FilesResponse> {
    let mut files = Vec::new();
    let mut seen = std::collections::HashSet::new();

    let mut scan_roots = st.authorized_roots.clone();
    scan_roots.push(st.upload_dir.clone());

    for root in scan_roots {
        if root.is_file() {
            if let Ok(canon) = root.canonicalize() {
                if seen.insert(canon.clone()) {
                    let ext = canon
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_uppercase();
                    let size = std::fs::metadata(&canon).map(|m| m.len()).unwrap_or(0);
                    files.push(FileEntry {
                        name: canon
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string(),
                        path: canon.to_string_lossy().to_string(),
                        size_bytes: size,
                        format: ext,
                    });
                }
            }
        } else if root.is_dir() {
            for entry in WalkDir::new(&root)
                .max_depth(4)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                if !entry.file_type().is_file() {
                    continue;
                }
                let ext = entry
                    .path()
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if RAW_EXTENSIONS.contains(&ext.as_str()) {
                    if let Ok(canon) = entry.path().canonicalize() {
                        if seen.insert(canon.clone()) {
                            let size = std::fs::metadata(&canon).map(|m| m.len()).unwrap_or(0);
                            files.push(FileEntry {
                                name: canon
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string(),
                                path: canon.to_string_lossy().to_string(),
                                size_bytes: size,
                                format: ext.to_ascii_uppercase(),
                            });
                        }
                    }
                }
            }
        }
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));

    Json(FilesResponse {
        roots: st
            .authorized_roots
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect(),
        initial_file: st
            .initial_file
            .as_ref()
            .and_then(|p| p.canonicalize().ok())
            .map(|p| p.to_string_lossy().to_string()),
        files,
    })
}

#[derive(Deserialize)]
struct PathQuery {
    path: String,
    #[serde(default)]
    max_edge: Option<usize>,
}

async fn api_info(
    State(st): State<ServerState>,
    Query(q): Query<PathQuery>,
) -> std::result::Result<Json<serde_json::Value>, (StatusCode, String)> {
    let path = st.authorize_path(&q.path)?;
    let (meta, layout) = inspect_raw_file(&path)
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("Inspect failed: {e}")))?;
    Ok(Json(serde_json::json!({
        "camera": meta.camera_display_name(),
        "sensor_layout": layout,
        "metadata": meta,
    })))
}

async fn api_embedded_preview(
    State(st): State<ServerState>,
    Query(q): Query<PathQuery>,
) -> std::result::Result<Response, (StatusCode, String)> {
    let path = st.authorize_path(&q.path)?;
    match extract_embedded_preview(&path, None) {
        Ok((bytes, _)) => Ok(([(header::CONTENT_TYPE, "image/jpeg")], bytes).into_response()),
        Err(_) => {
            // Fallback to a quick neutral fast-proxy thumbnail if the RAW has no embedded JPEG preview
            let max_e = q.max_edge.unwrap_or(480).clamp(128, 1200);
            let cache = st.get_or_build_cache(&path, max_e)?;
            let mut cfg = DevelopmentConfig::default();
            cfg.quality_mode = luma_core::QualityMode::Fast;
            cfg.output.quality = 82;
            let dev = develop_from_cache(&cache, &cfg)
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
            let jpg = encode_image(&dev.image, &cfg.output, None)
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
            Ok(([(header::CONTENT_TYPE, "image/jpeg")], jpg).into_response())
        }
    }
}

#[derive(Deserialize)]
struct PreviewRequest {
    path: String,
    #[serde(default = "default_preview_edge")]
    max_edge: usize,
    #[serde(default)]
    config: DevelopmentConfig,
}

fn default_preview_edge() -> usize {
    1440
}

#[derive(Serialize)]
struct HistogramData {
    r: Vec<u32>,
    g: Vec<u32>,
    b: Vec<u32>,
    luma: Vec<u32>,
    highlight_clip_pct: f32,
    shadow_clip_pct: f32,
}

#[derive(Serialize)]
struct PreviewResponse {
    image_data_url: String,
    histogram: HistogramData,
    report: luma_core::DevelopmentReport,
    cli_command: String,
    recipe_toml: String,
}

fn compute_display_histogram(img: &luma_core::ImageF32) -> HistogramData {
    let mut r = vec![0u32; 256];
    let mut g = vec![0u32; 256];
    let mut b = vec![0u32; 256];
    let mut luma = vec![0u32; 256];
    let mut hi = 0u32;
    let mut lo = 0u32;
    let total = (img.width * img.height).max(1) as f32;

    for px in img.data.chunks_exact(3) {
        let ri = (px[0].clamp(0.0, 1.0) * 255.0).round() as usize;
        let gi = (px[1].clamp(0.0, 1.0) * 255.0).round() as usize;
        let bi = (px[2].clamp(0.0, 1.0) * 255.0).round() as usize;
        let yi = ((0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2]).clamp(0.0, 1.0) * 255.0)
            .round() as usize;
        r[ri] += 1;
        g[gi] += 1;
        b[bi] += 1;
        luma[yi] += 1;
        if ri >= 254 || gi >= 254 || bi >= 254 {
            hi += 1;
        }
        if ri <= 1 && gi <= 1 && bi <= 1 {
            lo += 1;
        }
    }
    HistogramData {
        r,
        g,
        b,
        luma,
        highlight_clip_pct: 100.0 * hi as f32 / total,
        shadow_clip_pct: 100.0 * lo as f32 / total,
    }
}

pub fn format_cli_command(path: &Path, cfg: &DevelopmentConfig) -> String {
    let fname = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "photo.dng".to_string());
    let mut parts = vec!["luma".to_string(), format!("\"{fname}\"")];
    if cfg.mode != RenderingMode::Natural {
        parts.push(format!("--mode {}", cfg.mode.as_str()));
    }
    if (cfg.adjustments.strength - 100.0).abs() > 0.5 {
        parts.push(format!("--strength {:.0}", cfg.adjustments.strength));
    }
    if cfg.quality_mode != luma_core::QualityMode::Normal {
        parts.push(format!("--quality-mode {}", cfg.quality_mode.as_str()));
    }
    if !cfg.auto_enabled {
        parts.push("--no-auto".to_string());
    }
    if cfg.global_only {
        parts.push("--global-only".to_string());
    }
    let a = &cfg.adjustments;
    if a.exposure.abs() > 0.01 {
        parts.push(format!("--exposure {:+.2}", a.exposure));
    }
    if let Some(t) = a.temperature {
        parts.push(format!("--temperature {:.0}", t));
    }
    if let Some(t) = a.tint {
        parts.push(format!("--tint {:+.0}", t));
    }
    if a.warmth.abs() > 0.5 {
        parts.push(format!("--warmth {:+.0}", a.warmth));
    }
    if a.contrast.abs() > 0.5 {
        parts.push(format!("--contrast {:+.0}", a.contrast));
    }
    if a.highlights.abs() > 0.5 {
        parts.push(format!("--highlights {:+.0}", a.highlights));
    }
    if a.shadows.abs() > 0.5 {
        parts.push(format!("--shadows {:+.0}", a.shadows));
    }
    if a.whites.abs() > 0.5 {
        parts.push(format!("--whites {:+.0}", a.whites));
    }
    if a.blacks.abs() > 0.5 {
        parts.push(format!("--blacks {:+.0}", a.blacks));
    }
    if a.saturation.abs() > 0.5 {
        parts.push(format!("--saturation {:+.0}", a.saturation));
    }
    if a.vibrance.abs() > 0.5 {
        parts.push(format!("--vibrance {:+.0}", a.vibrance));
    }
    if a.clarity.abs() > 0.5 {
        parts.push(format!("--clarity {:+.0}", a.clarity));
    }
    if a.texture.abs() > 0.5 {
        parts.push(format!("--texture {:+.0}", a.texture));
    }
    if a.local_contrast.abs() > 0.5 {
        parts.push(format!("--local-contrast {:+.0}", a.local_contrast));
    }
    if a.dehaze.abs() > 0.5 {
        parts.push(format!("--dehaze {:+.0}", a.dehaze));
    }
    if let Some(s) = a.sharpen {
        if s <= 0.0 {
            parts.push("--sharpen off".to_string());
        } else {
            parts.push(format!("--sharpen {:.0}", s));
        }
    }
    if let Some(d) = a.denoise {
        if d <= 0.0 {
            parts.push("--denoise off".to_string());
        } else {
            parts.push(format!("--denoise {:.0}", d));
        }
    }
    if cfg.output.color_space != OutputColorSpace::Srgb {
        let cs = match cfg.output.color_space {
            OutputColorSpace::Srgb => "srgb",
            OutputColorSpace::DisplayP3 => "display-p3",
            OutputColorSpace::AdobeRgb => "adobe-rgb",
            OutputColorSpace::Rec2020 => "rec2020",
            OutputColorSpace::LinearRec2020 => "linear-rec2020",
            OutputColorSpace::LinearSrgb => "linear-srgb",
        };
        parts.push(format!("--colorspace {cs}"));
    }
    if cfg.output.format != OutputFormat::Jpeg {
        parts.push(format!("--format {}", cfg.output.format.extension()));
    }
    if cfg.output.quality != 95 {
        parts.push(format!("--quality {}", cfg.output.quality));
    }
    parts.join(" ")
}

async fn api_preview(
    headers: HeaderMap,
    State(st): State<ServerState>,
    Json(req): Json<PreviewRequest>,
) -> std::result::Result<Json<PreviewResponse>, (StatusCode, String)> {
    check_origin(&headers)?;
    let path = st.authorize_path(&req.path)?;
    let max_edge = req.max_edge.clamp(320, 2400);
    let cache = st.get_or_build_cache(&path, max_edge)?;
    let mut cfg = req.config.clone();
    cfg.output.format = OutputFormat::Jpeg;
    cfg.output.quality = 88;
    cfg.output.embed_icc = true;

    let dev = develop_from_cache(&cache, &cfg)
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("Preview failed: {e}")))?;
    let hist = compute_display_histogram(&dev.image);
    let jpg = encode_image(&dev.image, &cfg.output, None)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Encode failed: {e}")))?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&jpg);

    let recipe = Recipe::new(
        req.config.clone(),
        dev.report.decisions.clone(),
        dev.report.wb_multipliers,
        path.file_name().map(|s| s.to_string_lossy().to_string()),
        Some(dev.report.camera.clone()),
    );
    let recipe_toml = recipe.to_toml_string().unwrap_or_default();
    let cli_command = format_cli_command(&path, &req.config);

    Ok(Json(PreviewResponse {
        image_data_url: format!("data:image/jpeg;base64,{b64}"),
        histogram: hist,
        report: dev.report,
        cli_command,
        recipe_toml,
    }))
}

#[derive(Deserialize)]
struct ExportRequest {
    path: String,
    #[serde(default)]
    config: DevelopmentConfig,
}

async fn api_export(
    headers: HeaderMap,
    State(st): State<ServerState>,
    Json(req): Json<ExportRequest>,
) -> std::result::Result<Response, (StatusCode, String)> {
    check_origin(&headers)?;
    let path = st.authorize_path(&req.path)?;
    let t0 = std::time::Instant::now();
    let raw = decode_raw_file(&path)
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("Decode failed: {e}")))?;
    let decode_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let dev = develop_raw(&raw, &req.config, decode_ms)
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("Develop failed: {e}")))?;
    let bytes = encode_image(&dev.image, &req.config.output, Some(&raw.metadata))
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Encode failed: {e}")))?;
    let ext = req.config.output.format.extension();
    let mime = match req.config.output.format {
        OutputFormat::Jpeg => "image/jpeg",
        OutputFormat::Png => "image/png",
        OutputFormat::Tiff => "image/tiff",
        OutputFormat::Avif => "image/avif",
        OutputFormat::Webp => "image/webp",
    };
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "luma_export".to_string());
    let disp = format!("attachment; filename=\"{stem}.{ext}\"");
    Ok((
        [
            (header::CONTENT_TYPE, mime.to_string()),
            (header::CONTENT_DISPOSITION, disp),
        ],
        bytes,
    )
        .into_response())
}

async fn api_upload(
    headers: HeaderMap,
    State(st): State<ServerState>,
    mut multipart: Multipart,
) -> std::result::Result<Json<FileEntry>, (StatusCode, String)> {
    check_origin(&headers)?;
    std::fs::create_dir_all(&st.upload_dir)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?
    {
        let raw_name = field.file_name().unwrap_or("upload.dng").to_string();
        // Sanitize filename (prevent path traversal!)
        let safe_name = Path::new(&raw_name)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("upload.dng")
            .replace(['/', '\\', '\0'], "_");
        let bytes = field
            .bytes()
            .await
            .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
        // Validate file decodes before accepting into workspace
        let dest = st.upload_dir.join(&safe_name);
        decode_raw_bytes(&bytes, &dest)
            .map_err(|e| (StatusCode::BAD_REQUEST, format!("Invalid RAW file: {e}")))?;
        std::fs::write(&dest, &bytes)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        let canon = dest.canonicalize().unwrap_or(dest);
        let ext = canon
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("DNG")
            .to_ascii_uppercase();
        return Ok(Json(FileEntry {
            name: safe_name,
            path: canon.to_string_lossy().to_string(),
            size_bytes: bytes.len() as u64,
            format: ext,
        }));
    }
    Err((StatusCode::BAD_REQUEST, "No file uploaded".to_string()))
}

async fn api_presets() -> Json<Vec<Preset>> {
    Json(Preset::all_presets())
}

#[derive(Deserialize)]
struct ParseRecipeReq {
    toml_text: String,
}

async fn api_parse_recipe(
    headers: HeaderMap,
    Json(req): Json<ParseRecipeReq>,
) -> std::result::Result<Json<Recipe>, (StatusCode, String)> {
    check_origin(&headers)?;
    let recipe: Recipe = toml::from_str(&req.toml_text)
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("Invalid recipe TOML: {e}")))?;
    Ok(Json(recipe))
}

async fn serve_static(uri: axum::http::Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let target = if path.is_empty() { "index.html" } else { path };
    if let Some(asset) = WebAssets::get(target) {
        let mime = mime_guess::from_path(target).first_or_octet_stream();
        return ([(header::CONTENT_TYPE, mime.as_ref())], asset.data).into_response();
    }
    if let Some(index) = WebAssets::get("index.html") {
        return ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], index.data).into_response();
    }
    (StatusCode::NOT_FOUND, "Not found").into_response()
}

pub fn build_router(state: ServerState) -> Router {
    Router::new()
        .route("/api/files", get(api_files))
        .route("/api/info", get(api_info))
        .route("/api/preview-embedded", get(api_embedded_preview))
        .route("/api/preview", post(api_preview))
        .route("/api/export", post(api_export))
        .route(
            "/api/upload",
            post(api_upload).layer(DefaultBodyLimit::max(250 * 1024 * 1024)),
        )
        .route("/api/presets", get(api_presets))
        .route("/api/recipe/parse", post(api_parse_recipe))
        .fallback(serve_static)
        .with_state(state)
}

fn try_open_browser(url: &str) {
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
}

pub async fn run_server(
    host: &str,
    port: u16,
    roots: Vec<PathBuf>,
    initial_file: Option<PathBuf>,
    open_browser: bool,
) -> luma_core::Result<()> {
    let upload_dir = std::env::temp_dir().join(format!("luma-serve-uploads-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&upload_dir);
    let state = ServerState {
        authorized_roots: roots,
        initial_file,
        upload_dir: upload_dir.clone(),
        caches: Arc::new(Mutex::new(HashMap::new())),
    };
    let app = build_router(state);
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .map_err(|e| luma_core::LumaError::InvalidParameter(format!("Invalid bind address: {e}")))?;

    let listener = tokio::net::TcpListener::bind(addr).await?;
    let actual_addr = listener.local_addr()?;
    let url = format!("http://{actual_addr}");
    eprintln!("Luma Web UI listening on {url}");
    eprintln!("Press Ctrl+C to stop.");
    if open_browser {
        try_open_browser(&url);
    }

    let shutdown = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await?;
    let _ = std::fs::remove_dir_all(&upload_dir);
    Ok(())
}
