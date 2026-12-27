use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::common::serde_util;

use crate::resource::datatypes::{ResourceImageResponse, ResourceVideoResponse};

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ChildReportResponse {
    #[serde(deserialize_with = "serde_util::null_default")]
    pub count: i32,
    pub next: Option<String>,
    pub previous: Option<String>,
    #[serde(deserialize_with = "serde_util::vec_skip_invalid")]
    pub results: Vec<ChildReportDataResponse>,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ChildReportDataResponse {
    #[serde(deserialize_with = "serde_util::null_default")]
    pub id: u64,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub created: DateTime<Utc>,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub modified: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub date_written: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub author: ChildReportAuthorResponse,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub author_name: String,
    pub center: Option<u64>,
    pub cls: Option<u64>,
    pub class_name: Option<String>,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub child: u64,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub child_name: String,
    pub child_picture: Option<ResourceImageResponse>,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub is_sent_from_center: bool,
    pub content: Option<String>,
    pub weather: Option<String>,
    //pub attached_video: Vec<String>,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub num_comments: i32,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub read_by_me: bool,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub read_by_parent: ChildReportReadByParentResponse,
    #[serde(deserialize_with = "serde_util::vec_skip_invalid")]
    pub attached_images: Vec<ResourceImageResponse>,
    #[serde(deserialize_with = "serde_util::opt_lenient")]
    pub attached_video: Option<ResourceVideoResponse>,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ChildReportAuthorResponse {
    #[serde(deserialize_with = "serde_util::null_default")]
    pub id: u64,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub r#type: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub name: String,
    pub picture: Option<ResourceImageResponse>,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub username: String,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ChildReportReadByParentResponse {
    #[serde(deserialize_with = "serde_util::null_default")]
    pub date_read: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GetReportsParam {
    pub page: Option<String>,
    pub page_size: Option<i32>,
    pub center_id: Option<u64>,
    pub cls: Option<u64>,
    pub date_start: Option<String>,
    pub date_end: Option<String>, 
    pub tz: Option<String>,
}

impl GetReportsParam {
    pub fn new() -> GetReportsParam {
        Self {
            page: None,
            page_size: Some(10),
            center_id: None,
            cls: None,
            date_start: None,
            date_end: None,
            tz: None
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ChildAlbumResponse {
    #[serde(deserialize_with = "serde_util::null_default")]
    pub count: i32,
    pub next: Option<String>,
    pub previous: Option<String>,
    #[serde(deserialize_with = "serde_util::vec_skip_invalid")]
    pub results: Vec<ChildAlbumDataResponse>,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ChildAlbumDataResponse {
    #[serde(deserialize_with = "serde_util::null_default")]
    pub id: u64,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub created: DateTime<Utc>,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub author_name: String,
    pub center: Option<u64>,
    pub cls: Option<u64>,
    pub class_name: Option<String>,
    pub title: Option<String>,
    pub content: Option<String>,
    #[serde(deserialize_with = "serde_util::vec_skip_invalid")]
    pub attached_images: Vec<ResourceImageResponse>,
    #[serde(deserialize_with = "serde_util::vec_skip_invalid")]
    pub attached_videos: Vec<ResourceVideoResponse>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GetAlbumsParam {
    pub page: Option<String>,
    pub page_size: Option<i32>,
    pub tz: Option<String>,
    pub center: Option<u64>,
    pub cls: Option<u64>,
    pub child: Option<u64>,
    /// 하루 조회 (YYYY-MM-DD). 기간 조회는 없다
    pub date: Option<String>,
}

impl GetAlbumsParam {
    pub fn new() -> GetAlbumsParam {
        Self {
            page: None,
            page_size: Some(10),
            tz: Some("Asia/Seoul".to_string()),
            center: None,
            cls: None,
            child: None,
            date: None,
        }
    }
}

impl Default for GetAlbumsParam {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod album_tests {
    use super::*;

    #[test]
    fn parse_report_video() {
        let json = r#"{"count": 1, "next": null, "previous": null, "results": [
            {"id": 9, "created": "2026-12-24T10:11:55.207192Z", "center": 1, "cls": 2, "class_name": "해바라기반",
             "child": 3, "child_name": "홍길동", "content": "본문", "attached_images": [],
             "attached_video": {"id": 5, "access_key": "k", "original_file_name": "clip_0.mov", "file_size": 67345970,
                "source_type": "kage", "high": "https://example.com/video_high.mp4", "low": "https://example.com/video_low.mp4",
                "preview": "https://example.com/pre1.jpg", "download_url": "https://example.com/clip_0.mov?attach=1"},
             "attached_files": []},
            {"id": 10, "created": "2026-12-24T10:11:55Z", "attached_video": null},
            {"id": 11, "created": "2026-12-24T10:11:55Z", "attached_video": "broken"}
        ]}"#;
        let res: ChildReportResponse = serde_json::from_str(json).unwrap();
        assert_eq!(res.results.len(), 3);
        let video = res.results[0].attached_video.as_ref().unwrap();
        assert_eq!(video.id, 5);
        assert_eq!(video.file_size, 67345970);
        assert_eq!(video.best_url(), Some("https://example.com/clip_0.mov?attach=1"));
        assert!(res.results[1].attached_video.is_none());
        assert!(res.results[2].attached_video.is_none());
    }

    #[test]
    fn parse_albums() {
        let json = r#"{"count": 1, "next": null, "previous": null, "results": [
            {"id": 7, "created": "2026-06-01T05:14:03.000000Z", "modified": "2026-09-22T13:37:58.000000Z",
             "author": {"id": 1, "type": "admin", "name": "교사", "picture": null, "username": "teacher"},
             "author_name": "해바라기어린이집 원감", "center": 1,
             "title": "봄 소풍", "content": "안녕하세요", "read_by_me": true,
             "num_comments": 7, "reaction_count": 11,
             "attached_images": [
                {"id": 100, "access_key": "k", "original_file_name": "사진 (1).jpg", "file_size": 1,
                 "width": 1600, "height": 901, "original": "https://example.com/img.jpg",
                 "large": "https://example.com/img_l.jpg", "small": "https://example.com/img_s.jpg",
                 "download_url": "https://example.com/d.jpg"}
             ],
             "attached_videos": []}
        ]}"#;
        let res: ChildAlbumResponse = serde_json::from_str(json).unwrap();
        assert_eq!(res.results.len(), 1);
        let album = &res.results[0];
        assert_eq!(album.title.as_deref(), Some("봄 소풍"));
        assert_eq!(album.center, Some(1));
        assert_eq!(album.cls, None);
        assert_eq!(album.attached_images.len(), 1);
        assert_eq!(album.attached_images[0].id, 100);
        assert_eq!(album.attached_images[0].original, "https://example.com/img.jpg");
    }
}
