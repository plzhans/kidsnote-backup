pub mod datatypes;

use datatypes::GetNoticesResponse;
use std::sync::{Arc, Mutex};

use crate::{auth::error_types::AuthError, options::KidsnoteOptions};

use self::datatypes::GetNoticesParam;

pub struct KidsnoteCenterSdk {
    options: Arc<Mutex<KidsnoteOptions>>,
}

impl KidsnoteCenterSdk {
    pub fn new(config: Arc<Mutex<KidsnoteOptions>>) -> KidsnoteCenterSdk {
        Self { options: config }
    }

    /// 공지사항 조회
    pub async fn get_notices(
        &self,
        center_id: u64,
        param: Option<GetNoticesParam>,
    ) -> Result<GetNoticesResponse, AuthError> {
        let options = self.options.lock().unwrap();
        let access_token = options.get_access_token_or_error()?;

        let query = serde_urlencoded::to_string(&param).unwrap();
        let url = format!(
            "{}/v1/centers/{}/notices/?{}",
            options.get_host_ref(),
            center_id,
            query
        );

        let client = crate::common::get_client();
        let response = client
            .get(url)
            .header("Content-Type", "application/json")
            .header(
                "Authorization",
                format!("{} {}", access_token.r#type, access_token.token),
            )
            .send()
            .await;
        match response {
            Ok(response) => {
                if response.status().is_success() {
                    match response.json::<GetNoticesResponse>().await {
                        Ok(result) => Ok(result),
                        Err(err) => Err(AuthError::GeneralErrorStr(format!(
                            "parse error. {:?}",
                            err
                        ))),
                    }
                } else {
                    Err(AuthError::GeneralErrorStr(format!(
                        "status error. status={:?}",
                        response.status()
                    )))
                }
            }
            Err(err) => Err(AuthError::GeneralErrorStr(format!(
                "unknown error. {:?}",
                err
            ))),
        }
    }
}
