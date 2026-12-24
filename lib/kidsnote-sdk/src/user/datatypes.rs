use serde::{Deserialize, Serialize};

use crate::common::serde_util;

use crate::resource::datatypes::ResourceImageResponse;

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct MeInfoResponse {
    #[serde(deserialize_with = "serde_util::null_default")]
    pub user: MeInfoUserResponse,
    #[serde(deserialize_with = "serde_util::vec_skip_invalid")]
    pub children: Vec<MeInfoChildrenResponse>,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct MeInfoUserResponse {
    #[serde(deserialize_with = "serde_util::null_default")]
    pub id: u64,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub username: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub r#type: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub name: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub country_code: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub phone: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub email: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub description: String,
    pub picture: Option<String>,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub date_joined: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub subscription: bool,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub subscription_updated_at: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub third_party_consent: bool,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub date_store_allowed: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub is_staff: bool,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub show_change_password: bool,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub use_privacy: bool,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct MeInfoChildrenResponse {
    #[serde(deserialize_with = "serde_util::null_default")]
    pub id: u64,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub created: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub name: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub date_birth: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub gender: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub family_type: String,
    pub picture: Option<ResourceImageResponse>,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub parent: MeInfoChildParentResponse,
    #[serde(deserialize_with = "serde_util::vec_skip_invalid")]
    pub enrollment: Vec<MeInfoChildEnrollment>,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct MeInfoChildParentResponse {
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
pub struct MeInfoChildEnrollment {
    #[serde(deserialize_with = "serde_util::null_default")]
    pub id: u64,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub created: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub modified: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub child: u64,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub child_id: u64,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub child_name: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub child_birth: String,
    pub child_picture: Option<ResourceImageResponse>,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub parent_name: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub center_id: u64,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub center_name: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub belong_to_class: u64,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub class_name: String,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub is_approved: bool,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub removed_child: bool,
    #[serde(deserialize_with = "serde_util::null_default")]
    pub is_extra_parent: bool,
}
