use actix_web::{HttpResponse, web};
use serde_json::json;
use std::process::Command;
use std::path::PathBuf;
use uuid::Uuid;
use chrono::Local;

use crate::models::req_res::{OneSongModel, MergeSongsModel};

#[derive(Debug)]
struct AppError(String);

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
impl From<String> for AppError { fn from(s: String) -> Self { AppError(s) } }
impl From<&str>   for AppError { fn from(s: &str)   -> Self { AppError(s.to_string()) } }

// ════════════════════════════════════════════════════════════════════════════════
// SHARED UTILITIES
// ════════════════════════════════════════════════════════════════════════════════

fn resolve_ytdlp() -> String {
    if let Some(p) = std::env::current_exe().ok()
        .and_then(|p| p.parent().map(|d| d.join("bin/yt-dlp.exe")))
    { if p.exists() { return p.to_str().unwrap().to_string(); } }
    let cwd = PathBuf::from("bin/yt-dlp.exe");
    if cwd.exists() { return cwd.to_str().unwrap().to_string(); }
    "yt-dlp".to_string()
}

fn resolve_ffmpeg() -> String {
    if let Some(p) = std::env::current_exe().ok()
        .and_then(|p| p.parent().map(|d| d.join("bin/ffmpeg.exe")))
    { if p.exists() { return p.to_str().unwrap().to_string(); } }
    let cwd = PathBuf::from("bin/ffmpeg.exe");
    if cwd.exists() { return cwd.to_str().unwrap().to_string(); }
    "ffmpeg".to_string()
}

fn find_downloaded_file(tmp_dir: &str, job_id: &str) -> Option<PathBuf> {
    std::fs::read_dir(tmp_dir).ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| p.file_stem().and_then(|s| s.to_str()).map(|s| s == job_id).unwrap_or(false))
}

fn cleanup(paths: &[PathBuf], job_id: &str) {
    for path in paths {
        match std::fs::remove_file(path) {
            Ok(_)  => log::info!("[{}] CLEANUP_OK  | deleted={:?}", job_id, path),
            Err(e) => log::warn!("[{}] CLEANUP_FAIL | path={:?} | reason={}", job_id, path, e),
        }
    }
}

// ════════════════════════════════════════════════════════════════════════════════
// CORE OPERATIONS
// ════════════════════════════════════════════════════════════════════════════════

fn download_audio(youtube_url: &str, job_id: &str, tmp_dir: &str) -> Result<PathBuf, AppError> {
    let ytdlp_bin       = resolve_ytdlp();
    let output_template = format!("{}/{}.%(ext)s", tmp_dir, job_id);
    let t_start         = std::time::Instant::now();

    log::info!("[{}] DOWNLOAD_START | url={} | binary={}", job_id, youtube_url, ytdlp_bin);

    let output = Command::new(&ytdlp_bin)
        .args(["--format", "bestaudio", "--no-playlist", "--output", &output_template, youtube_url])
        .output()
        .map_err(|e| AppError(format!("Failed to spawn yt-dlp at '{}': {}", ytdlp_bin, e)))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        log::error!("[{}] DOWNLOAD_FAILED | elapsed={:.2?} | stderr={}", job_id, t_start.elapsed(), stderr.trim());
        return Err(AppError(format!("yt-dlp error: {}", stderr.trim())));
    }

    let file = find_downloaded_file(tmp_dir, job_id)
        .ok_or_else(|| AppError::from("Downloaded file not found after yt-dlp finished"))?;

    let size_mb = std::fs::metadata(&file).map(|m| m.len() as f64 / 1_048_576.0).unwrap_or(0.0);
    log::info!("[{}] DOWNLOAD_DONE | elapsed={:.2?} | file={:?} | size={:.2}MB", job_id, t_start.elapsed(), file, size_mb);

    Ok(file)
}

fn cut_audio(
    input_path:  &PathBuf,
    start_time:  &str,
    end_time:    &str,
    output_path: &PathBuf,
    job_id:      &str,
    label:       &str,
) -> Result<(), AppError> {
    let ffmpeg_bin = resolve_ffmpeg();
    let t_start    = std::time::Instant::now();

    // Normalize dots to colons just in case frontend sends "00.01.00"
    let start = start_time.replace('.', ":");
    let end   = end_time.replace('.', ":");

    // Guard: start must be strictly less than end
    if start >= end {
        return Err(AppError(format!(
            "start_time ({}) must be less than end_time ({})", start, end
        )));
    }

    log::info!("[{}] CUT_START [{}] | start={} | end={} | output={:?}",
        job_id, label, start, end, output_path);

    let output = Command::new(&ffmpeg_bin)
        .args([
            "-y",
            "-ss",       &start,        // seek BEFORE -i = fast seek
            "-i",        input_path.to_str().unwrap(),
            "-to",       &end,          // absolute end timestamp
            "-vn",
            "-codec:a",  "libmp3lame",
            "-qscale:a", "2",
            output_path.to_str().unwrap(),
        ])
        .output()
        .map_err(|e| AppError(format!("Failed to spawn ffmpeg: {}", e)))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        log::error!("[{}] CUT_FAILED [{}] | elapsed={:.2?} | stderr={}",
            job_id, label, t_start.elapsed(), stderr.trim());
        return Err(AppError(format!("ffmpeg cut error [{}]: {}", label, stderr.trim())));
    }

    let size_mb = std::fs::metadata(output_path)
        .map(|m| m.len() as f64 / 1_048_576.0).unwrap_or(0.0);
    log::info!("[{}] CUT_DONE [{}] | elapsed={:.2?} | size={:.2}MB",
        job_id, label, t_start.elapsed(), size_mb);

    Ok(())
}

fn merge_audio(
    cut_paths:   &[PathBuf],
    output_path: &PathBuf,
    job_id:      &str,
) -> Result<(), AppError> {
    let ffmpeg_bin = resolve_ffmpeg();
    let t_start    = std::time::Instant::now();

    let list_path    = output_path.with_extension("txt");
    let list_content = cut_paths
        .iter()
        .map(|p| format!("file '{}'", p.to_str().unwrap().replace('\'', "'\\''")))
        .collect::<Vec<_>>()
        .join("\n");

    std::fs::write(&list_path, &list_content)
        .map_err(|e| AppError(format!("Failed to write concat list: {}", e)))?;

    log::info!("[{}] MERGE_START | songs={} | output={:?}", job_id, cut_paths.len(), output_path);

    let output = Command::new(&ffmpeg_bin)
        .args([
            "-y",
            "-f",        "concat",
            "-safe",     "0",
            "-i",        list_path.to_str().unwrap(),
            "-vn",
            "-codec:a",  "libmp3lame",
            "-qscale:a", "2",
            output_path.to_str().unwrap(),
        ])
        .output()
        .map_err(|e| AppError(format!("Failed to spawn ffmpeg for merge: {}", e)))?;

    let _ = std::fs::remove_file(&list_path);

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        log::error!("[{}] MERGE_FAILED | elapsed={:.2?} | stderr={}", job_id, t_start.elapsed(), stderr.trim());
        return Err(AppError(format!("ffmpeg merge error: {}", stderr.trim())));
    }

    let size_mb = std::fs::metadata(output_path).map(|m| m.len() as f64 / 1_048_576.0).unwrap_or(0.0);
    log::info!("[{}] MERGE_DONE | elapsed={:.2?} | size={:.2}MB", job_id, t_start.elapsed(), size_mb);

    Ok(())
}

fn read_file(path: &PathBuf, job_id: &str) -> Result<Vec<u8>, AppError> {
    log::info!("[{}] READ_START | path={:?}", job_id, path);
    let bytes = std::fs::read(path)
        .map_err(|e| AppError(format!("Could not read output file: {}", e)))?;
    log::info!("[{}] READ_DONE | bytes={} | size={:.2}MB", job_id, bytes.len(), bytes.len() as f64 / 1_048_576.0);
    Ok(bytes)
}

fn mp3_response(bytes: Vec<u8>) -> HttpResponse {
    HttpResponse::Ok()
        .content_type("audio/mpeg")
        .append_header(("Content-Disposition", "attachment; filename=\"output.mp3\""))
        .body(bytes)
}

// ════════════════════════════════════════════════════════════════════════════════
// HANDLERS
// ════════════════════════════════════════════════════════════════════════════════

pub async fn health_check() -> HttpResponse {
    log::info!("HEALTH_CHECK | status=ok");
    HttpResponse::Ok().json("API is up and running!")
}

// ─── POST /api/download_cut ───────────────────────────────────────────────────

pub async fn single_song(payload: web::Json<OneSongModel>) -> HttpResponse {
    let tmp_dir     = std::env::temp_dir();
    let tmp_str     = tmp_dir.to_str().unwrap_or("/tmp");
    let job_id      = Uuid::new_v4().to_string();
    let total_start = std::time::Instant::now();

    log::info!("[{}] REQUEST_IN | url={} | start={} | end={}", job_id, payload.youtube_url, payload.start_time, payload.end_time);

    // Validate
    if payload.youtube_url.is_empty() || !payload.youtube_url.starts_with("http") {
        return HttpResponse::BadRequest().json(json!({ "error": "invalid youtube_url" }));
    }
    if payload.start_time.is_empty() || payload.end_time.is_empty() {
        return HttpResponse::BadRequest().json(json!({ "error": "start_time and end_time are required" }));
    }

    // Download
    let raw_path = match download_audio(&payload.youtube_url, &job_id, tmp_str) {
        Ok(p)  => p,
        Err(e) => return HttpResponse::InternalServerError().json(json!({ "error": e.0 })),
    };

    // Cut
    let cut_path = tmp_dir.join(format!("{}_cut.mp3", job_id));
    if let Err(e) = cut_audio(&raw_path, &payload.start_time, &payload.end_time, &cut_path, &job_id, "song") {
        cleanup(&[raw_path], &job_id);
        return HttpResponse::InternalServerError().json(json!({ "error": e.0 }));
    }
    cleanup(&[raw_path], &job_id);

    // Read + respond
    let bytes = match read_file(&cut_path, &job_id) {
        Ok(b)  => b,
        Err(e) => { cleanup(&[cut_path], &job_id); return HttpResponse::InternalServerError().json(json!({ "error": e.0 })); }
    };
    cleanup(&[cut_path], &job_id);

    log::info!("[{}] REQUEST_DONE | elapsed={:.2?} | size={:.2}MB", job_id, total_start.elapsed(), bytes.len() as f64 / 1_048_576.0);
    mp3_response(bytes)
}

// ─── POST /api/merge_audio ────────────────────────────────────────────────────

pub async fn merge_songs(payload: web::Json<MergeSongsModel>) -> HttpResponse {
    let tmp_dir     = std::env::temp_dir();
    let tmp_str     = tmp_dir.to_str().unwrap_or("/tmp");
    let job_id      = Uuid::new_v4().to_string();
    let total_start = std::time::Instant::now();
    let song_count  = payload.songs.len();

    log::info!("[{}] MERGE_REQUEST_IN | song_count={}", job_id, song_count);

    // Validate
    if song_count < 2 {
        return HttpResponse::BadRequest().json(json!({ "error": "songs must have at least 2 entries" }));
    }
    for (i, song) in payload.songs.iter().enumerate() {
        if song.url.is_empty() || !song.url.starts_with("http") {
            return HttpResponse::BadRequest().json(json!({ "error": format!("songs[{}].url is invalid", i) }));
        }
        if song.start_time.is_empty() || song.end_time.is_empty() {
            return HttpResponse::BadRequest().json(json!({ "error": format!("songs[{}] start_time/end_time required", i) }));
        }
        if song.start_time >= song.end_time {
        return HttpResponse::BadRequest().json(json!({ "error": format!("songs[{}] start_time must be less than end_time", i) }));
    }
    }

    // Download + Cut each song
    let mut cut_paths: Vec<PathBuf> = Vec::with_capacity(song_count);

    for (i, song) in payload.songs.iter().enumerate() {
        let label    = format!("song{}", i + 1);
        let raw_id   = format!("{}_s{}_raw", job_id, i);
        let cut_path = tmp_dir.join(format!("{}_s{}_cut.mp3", job_id, i));

        let raw_path = match download_audio(&song.url, &raw_id, tmp_str) {
            Ok(p)  => p,
            Err(e) => { cleanup(&cut_paths, &job_id); return HttpResponse::InternalServerError().json(json!({ "error": e.0 })); }
        };

        if let Err(e) = cut_audio(&raw_path, &song.start_time, &song.end_time, &cut_path, &job_id, &label) {
            cleanup(&[vec![raw_path], cut_paths].concat(), &job_id);
            return HttpResponse::InternalServerError().json(json!({ "error": e.0 }));
        }

        cleanup(&[raw_path], &job_id);
        cut_paths.push(cut_path);
    }

    // Merge
    let merged_path = tmp_dir.join(format!("{}_merged.mp3", job_id));
    if let Err(e) = merge_audio(&cut_paths, &merged_path, &job_id) {
        cleanup(&cut_paths, &job_id);
        return HttpResponse::InternalServerError().json(json!({ "error": e.0 }));
    }
    cleanup(&cut_paths, &job_id);

    // Read + respond
    let bytes = match read_file(&merged_path, &job_id) {
        Ok(b)  => b,
        Err(e) => { cleanup(&[merged_path], &job_id); return HttpResponse::InternalServerError().json(json!({ "error": e.0 })); }
    };
    cleanup(&[merged_path], &job_id);

    log::info!("[{}] MERGE_DONE | elapsed={:.2?} | songs={} | size={:.2}MB", job_id, total_start.elapsed(), song_count, bytes.len() as f64 / 1_048_576.0);
    mp3_response(bytes)
}