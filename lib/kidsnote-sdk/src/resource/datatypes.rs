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
