# 🎵 YouTube Audio Cutter — Rust + Actix-Web

A fast backend API built in **Rust** using **Actix-Web** that downloads audio from YouTube and cuts it to a custom duration — returning a ready-to-download MP3 file.

---

## ⚙️ Tech Stack

| Tool | Purpose |
|---|---|
| **Rust + Actix-Web** | High-performance async HTTP server |
| **yt-dlp** | YouTube audio downloader |
| **FFmpeg** | Audio trimming & MP3 encoding |
| **Serde / serde_json** | JSON serialization |

---

## 📁 Project Structure

```
src/
├── handlers/
│   ├── mod.rs
│   └── user_handler.rs   # All endpoint logic (validate → download → cut → respond)
├── models/
│   ├── mod.rs
│   └── req_res.rs        # Request/Response structs
├── routes/
│   ├── mod.rs
│   └── routes.rs         # Route registration
└── main.rs               # Server entry point
bin/
├── ffmpeg.exe            # (not included — see Setup below)
└── yt-dlp.exe            # (not included — see Setup below)
```

---

## 🚀 API Endpoints

### `POST /api/download-cut`
Downloads audio from a YouTube URL and returns a trimmed MP3 file.

**Request Body:**
```json
{
  "youtube_url": "https://www.youtube.com/watch?v=xxxxx",
  "start_time": "00:30",
  "end_time": "01:15"
}
```

**Response:** `audio/mpeg` — binary MP3 file download

---

### `GET /api/health`
```json
"API is up and running!"
```

---

## 🛠️ Local Setup

### 1. Prerequisites
- [Rust](https://rustup.rs/) installed
- [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases) — place `yt-dlp.exe` in `/bin`
- [FFmpeg](https://ffmpeg.org/download.html) — place `ffmpeg.exe` in `/bin`

### 2. Clone & Configure
```bash
git clone https://github.com/YOUR_USERNAME/Utube_Cutter.git
cd Utube_Cutter

# Copy example config
cp config.example.json config.json

# Edit config.json and set your port
```

### 3. Run
```bash
cargo run
# Server starts at http://0.0.0.0:8080
```

### 4. Test with curl
```bash
curl -X POST http://localhost:8080/api/download-cut \
  -H "Content-Type: application/json" \
  -d '{"youtube_url":"https://youtube.com/watch?v=xxxxx","start_time":"00:30","end_time":"01:15"}' \
  --output cut.mp3
```

---

## 🧠 How It Works

```
POST /api/download-cut
        │
        ▼
  validate_input()       ← checks URL + timestamps
        │
        ▼
  download_audio()       ← spawns yt-dlp subprocess
        │
        ▼
  cut_audio()            ← spawns ffmpeg -ss -to
        │
        ▼
  read_output_file()     ← reads MP3 bytes into memory
        │
        ▼
  cleanup()              ← deletes temp files
        │
        ▼
  HttpResponse (audio/mpeg)
```

---

## 📌 Key Design Decisions

- Each step is an **isolated function** with a single responsibility
- **UUID-based temp files** prevent conflicts on concurrent requests
- **Cleanup always runs** — even when errors occur mid-pipeline
- Returns proper `Content-Disposition` header so browsers auto-download the file

---

## 📄 License
MIT
