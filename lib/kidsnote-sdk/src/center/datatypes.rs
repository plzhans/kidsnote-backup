use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::common::serde_util;
use crate::resource::datatypes::{ResourceImageResponse, ResourceVideoResponse};

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct GetNoticesResponse {
    #[serde(deserialize_with = "serde_util::null_default")]
    pub count: i32,
    pub next: Option<String>,
    pub previous: Option<String>,
    #[serde(deserialize_with = "serde_util::vec_skip_invalid")]
    pub results: Vec<CenterNoticeData>,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct CenterNoticeData {
    #[serde(deserialize_with = "serde_util::null_default")]
    pub id: u64,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub created: DateTime<Utc>,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub author_name: String,
    pub center: Option<u64>,
    pub cls: Option<u64>,
    pub class_name: Option<String>,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub is_center_notice: bool,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub is_always_on_top: bool,
    pub title: Option<String>,
    pub content: Option<String>,
    #[serde(deserialize_with = "serde_util::vec_skip_invalid")]
    pub attached_images: Vec<ResourceImageResponse>,
    #[serde(deserialize_with = "serde_util::opt_lenient")]
    pub attached_video: Option<ResourceVideoResponse>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GetNoticesParam {
    pub page: Option<String>,
    pub page_size: Option<i32>,
    pub cls: Option<u64>,
    /// 하루 조회 (YYYY-MM-DD). 기간 조회는 없다
    pub date: Option<String>,
    pub tz: Option<String>,
    /// true: 투표만, false: 공지만, 없으면 둘 다
    pub survey: Option<bool>,
}

impl GetNoticesParam {
    pub fn new() -> GetNoticesParam {
        Self {
            page: None,
            page_size: Some(10),
            cls: None,
            date: None,
            tz: None,
            survey: None,
        }
    }
}

impl Default for GetNoticesParam {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_notices() {
        let json = r#"{
            "count": 2, "next": "cD0x", "previous": null,
            "results": [
                {"id": 11, "created": "2024-02-28T01:02:03.000000Z", "author_name": "원장",
                 "center": 3, "cls": null, "is_center_notice": true,
                 "title": "공지", "content": "내용", "attached_images": [],
                 "unknown_field": 1},
                {"id": "broken"}
            ]
        }"#;
        let res: GetNoticesResponse = serde_json::from_str(json).unwrap();
        assert_eq!(res.next.as_deref(), Some("cD0x"));
        assert_eq!(res.results.len(), 1);
        assert_eq!(res.results[0].id, 11);
        assert_eq!(res.results[0].title.as_deref(), Some("공지"));
    }
}
