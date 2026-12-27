use serde::{Deserialize, Serialize};

use crate::common::serde_util;

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ResourceImageResponse {
    #[serde(deserialize_with = "serde_util::null_default")]
    pub id: u64,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub access_key: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub original_file_name: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub file_size: i32,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub width: i32,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub height: i32,
    /// original image url
    #[serde(deserialize_with = "serde_util::null_default")]
    pub original: String,
    /// large image url
    #[serde(deserialize_with = "serde_util::null_default")]
    pub large: String,
    /// small image url
    #[serde(deserialize_with = "serde_util::null_default")]
    pub small: String,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ResourceVideoResponse {
    #[serde(deserialize_with = "serde_util::null_default")]
    pub id: u64,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub original_file_name: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub file_size: u64,
    /// 고화질 mp4
    #[serde(deserialize_with = "serde_util::null_default")]
    pub high: String,
    /// 저화질 mp4
    #[serde(deserialize_with = "serde_util::null_default")]
    pub low: String,
    /// 원본 파일
    #[serde(deserialize_with = "serde_util::null_default")]
    pub download_url: String,
}

impl ResourceVideoResponse {
    /// 원본이 있으면 원본, 없으면 고화질, 저화질 순
    pub fn best_url(&self) -> Option<&str> {
        [&self.download_url, &self.high, &self.low]
            .into_iter()
            .map(|s| s.trim())
            .find(|s| !s.is_empty())
    }
}
