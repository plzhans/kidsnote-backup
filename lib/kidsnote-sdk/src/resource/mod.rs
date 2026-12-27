use chrono::{DateTime, Utc};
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
    tool::mp4_tool::Mp4Tool,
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
        // 처음 한 번 + 실패하면 3, 6, 9초 쉬고 다시 (목록 조회와 같다)
        for attempt in 0..4u64 {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_secs(3 * attempt)).await;
            }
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

    /// 동영상은 크기가 커서 메모리에 올리지 않고 `.part`에 바로 쓴다. 응답 크기(Content-Length)와 맞는지 본다
    /// (API의 file_size는 실제 파일과 다를 때가 있어서 쓰지 않는다)
    pub async fn download_video(
        &self,
        url: &str,
        file_time: FileTime,
        download_path: &str,
        meta: Option<(&XmpTags, DateTime<Utc>)>,
    ) -> Result<bool, AuthError> {
        let path = Path::new(download_path);
        if let Some(parent_dir) = path.parent() {
            fs::create_dir_all(parent_dir).map_err(|err| {
                AuthError::GeneralErrorStr(format!("Failed to create directory: {}", err))
            })?;
        }
        if fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false) {
            return Ok(false);
        }

        let part = part_path(path);
        let mut last_error = String::from("no call");
        // 처음 한 번 + 실패하면 3, 6, 9초 쉬고 다시 (목록 조회와 같다)
        for attempt in 0..4u64 {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_secs(3 * attempt)).await;
            }
            match Self::stream_to(url, &part).await {
                Ok((written, Some(expected))) if written != expected => {
                    log::warn!("video size mismatch and retry. expected={}, written={}", expected, written);
                    last_error = format!("size mismatch. expected={}, written={}", expected, written);
                }
                Ok(_) => {
                    if let Some((tags, created)) = meta {
                        if Mp4Tool::is_supported(path) {
                            if let Err(err) = Mp4Tool::apply_to_file(&part, tags, created) {
                                log::warn!("mp4 tag skip. path={}, {}", download_path, err);
                            }
                        }
                    }
                    filetime::set_file_times(&part, file_time, file_time).map_err(|err| {
                        AuthError::GeneralErrorStr(format!("set_file_times error. {}", err))
                    })?;
                    fs::rename(&part, path).map_err(|err| {
                        AuthError::GeneralErrorStr(format!("rename error. {}", err))
                    })?;
                    return Ok(true);
                }
                Err(err) => {
                    log::warn!("video download error and retry. {}", err);
                    last_error = err;
                }
            }
        }
        let _ = fs::remove_file(&part);
        Err(AuthError::GeneralErrorStr(format!("video download failed. {}", last_error)))
    }

    async fn stream_to(url: &str, part: &Path) -> Result<(u64, Option<u64>), String> {
        let client = crate::common::get_client();
        let mut response = client
            .get(url)
            .timeout(Duration::from_secs(30 * 60))
            .send()
            .await
            .map_err(|err| format!("{}", err))?;
        if !response.status().is_success() {
            return Err(format!("http status {}", response.status()));
        }
        let expected = response.content_length();
        let mut file = File::create(part).map_err(|err| format!("file open error. {}", err))?;
        let mut written = 0u64;
        while let Some(chunk) = response.chunk().await.map_err(|err| format!("{}", err))? {
            file.write_all(&chunk).map_err(|err| format!("write error. {}", err))?;
            written += chunk.len() as u64;
        }
        Ok((written, expected))
    }
}
