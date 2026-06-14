use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Debug)]
pub struct JsonData {
    pub port: String,
    pub log_control:i32,
    pub log_path:String
}
#[derive(Deserialize, Serialize, Debug)]
pub struct OneSongModel {
    pub youtube_url: String,
    pub start_time:String,
    pub end_time:String
}
#[derive(Deserialize, Serialize, Debug)]
pub struct SongSegment {
    pub url:        String,
    pub start_time: String,
    pub end_time:   String,
}

#[derive(Deserialize, Serialize, Debug)]
pub struct MergeSongsModel {
    pub songs: Vec<SongSegment>,
}