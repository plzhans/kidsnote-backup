use filetime::FileTime;
use std::{
    fs::{self, File},
    io::Write,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use crate::{
    auth::error_types::AuthError,
    options::KidsnoteOptions,
    tool::xmp_tool::{part_path, XmpTags, XmpTool},
};

pub mod datatypes;

pub struct KidsnoteResourceSdk {
    //options: Arc<Mutex<KidsnoteOptions>>,
}

impl KidsnoteResourceSdk {
    pub fn new(_options: Arc<Mutex<KidsnoteOptions>>) -> KidsnoteResourceSdk {
        Self {
            //options
        }
    }

    /// `.part`로 받은 뒤 이름을 바꾸므로, 최종 파일이 있으면 다 받은 것으로 보고 건너뛴다.
    pub async fn download_image(
        &self,
        url: &str,
        file_time: FileTime,
        download_path: &str,
        tags: Option<&XmpTags>,
    ) -> Result<bool, AuthError> {
        let path = Path::new(download_path);
        if let Some(parent_dir) = path.parent() {
            if !parent_dir.exists() {
                fs::create_dir_all(parent_dir).map_err(|err| {
                    AuthError::GeneralErrorStr(format!("Failed to create directory: {}", err))
                })?;
            }
        }

        match fs::metadata(path) {
            Ok(metadata) if metadata.len() > 0 => return Ok(false),
            Ok(_) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(AuthError::GeneralErrorStr(format!(
                    "file metadata error. {:?}",
                    err
                )));
            }
        }

        let mut last_error = String::from("no call");
        for _ in 0..3 {
            let client = crate::common::get_client();
            let response = match client.get(url).timeout(Duration::from_secs(30)).send().await {
                Ok(response) => response,
                Err(err) => {
                    log::warn!("An error occurred and retry. {}", err);
                    last_error = format!("{}", err);
                    continue;
                }
            };
            if !response.status().is_success() {
                log::warn!("http status {} and retry. url={}", response.status(), url);
                last_error = format!("http status {}", response.status());
                continue;
            }
            let bytes = match response.bytes().await {
                Ok(bytes) => bytes,
                Err(err) => {
                    log::warn!("An error occurred while reading body and retry. {}", err);
                    last_error = format!("{}", err);
                    continue;
                }
            };

            let mut data = bytes.to_vec();
            if let Some(tags) = tags {
                if XmpTool::is_supported(path) {
                    match XmpTool::apply(&data, tags) {
                        Ok(tagged) => data = tagged,
                        Err(err) => log::warn!("xmp tag skip. path={}, {}", download_path, err),
                    }
                }
            }

            let part = part_path(path);
            let mut output_file = File::create(&part).map_err(|err| {
                AuthError::GeneralErrorStr(format!(
                    "File open error. path={}, {}",
                    part.display(),
                    err
                ))
            })?;
            output_file.write_all(&data).map_err(|err| {
                AuthError::GeneralErrorStr(format!("Error writing to file: {}", err))
            })?;
            drop(output_file);
            filetime::set_file_times(&part, file_time, file_time).map_err(|err| {
                AuthError::GeneralErrorStr(format!("set_file_times error. {}", err))
            })?;
            fs::rename(&part, path).map_err(|err| {
                AuthError::GeneralErrorStr(format!("rename error. {}", err))
            })?;
            return Ok(true);
        }
        Err(AuthError::GeneralErrorStr(format!(
            "download failed. {}",
            last_error
        )))
    }
}
