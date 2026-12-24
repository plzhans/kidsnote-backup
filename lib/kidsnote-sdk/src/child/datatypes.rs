use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::common::serde_util;

use crate::resource::datatypes::ResourceImageResponse;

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
    //pub attached_files: Vec<String>,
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
