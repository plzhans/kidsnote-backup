use chrono::{DateTime, Utc};
use clap::Parser;
use filetime::FileTime;
use kidsnote_sdk::{
    auth::error_types::AuthError, child::datatypes::GetReportsParam, options::KidsnoteOptions,
    resource::datatypes::ResourceImageResponse,
    tool::{image_tool::ImageTool, xmp_tool::{XmpTags, XmpTool}},
    user::datatypes::MeInfoResponse, KidsnoteSdk,
};

use std::{
    collections::HashMap, path::{Path, PathBuf}, time::Duration
};

use crate::kidsnote::{expand_home, KidsnoteConfigProfile, KnBackupConfig, DEFAULT_OUTPUT_DIR, DEFAULT_OUTPUT_PATH};
use crate::layout::{self, PathVars};

#[derive(Parser, Debug, Clone)]
pub struct DownloadArgs {
    /// Client ID
    #[arg(
        short = 'c',
        long = "client_id",
        env = "KNB_CLIENT_ID",
        value_name = "Client id"
    )]
    pub client_id: Option<String>,

    /// UserID of the Account to greet
    #[arg(
        short = 'u',
        long = "user",
        env = "KNB_USER_ID",
        value_name = "User ID"
    )]
    pub user_id: Option<String>,

    /// Password of the Account to greet
    #[arg(
        short = 'p',
        long = "pass",
        env = "KNB_USER_PASS",
        value_name = "User Password"
    )]
    pub user_pass: Option<String>,

    /// RefreshToken of the Account to greet
    #[arg(short = 'r', long = "refresh-token")]
    pub refresh_token: Option<String>,

    // Sets a custom config file
    #[arg(
        long = "config",
        value_name = "Config File Path",
        default_value = "~/.knbackup/config.toml"
    )]
    pub config_path: String,

    /// Backup start date
    #[arg(long, alias = "ds", value_name = "Start Date")]
    pub date_start: Option<String>,

    /// Backup end date
    #[arg(long, alias = "de", value_name = "End Date")]
    pub date_end: Option<String>,

    /// 저장 경로. 설정 파일의 아이별 path가 있으면 그쪽이 우선 (기본 ./output)
    #[arg(short = 'o', long = "output-path", value_name = "Output Path")]
    pub output_dir: Option<String>,

    #[arg(short = 't', long = "test")]
    pub test: bool,

    /// 이미 받은 사진에도 태그를 넣는다
    #[arg(long = "retag")]
    pub retag: bool,

    /// 폴더 규칙이 바뀐 뒤 기존 파일을 새 위치로 옮긴다 (저장 경로 전체를 훑는다)
    #[arg(long = "migrate")]
    pub migrate: bool,
}

impl DownloadArgs {
    pub fn new() -> Self {
        Self {
            client_id: None,
            user_id: None,
            user_pass: None,
            refresh_token: None,
            config_path: "~/.knbackup/config.toml".to_string(),
            date_start: None,
            date_end: None,
            output_dir: None,
            test: false,
            retag: false,
            migrate: false,
        }
    }

    ///
    fn update_profile(&mut self, profile: &KidsnoteConfigProfile) {
        if self.refresh_token.is_none() && profile.refresh_token.is_some() {
            self.refresh_token = profile.refresh_token.clone();
        }
        if self.user_id.is_none() && profile.user_id.is_some() {
            self.user_id = profile.user_id.clone();
        }
    }
}

impl Default for DownloadArgs {
    fn default() -> Self {
        Self::new()
    }
}

/// 태그 값 정리: 특수문자 제거, 제외 단어 제거
const TAG_EXCLUDE_WORDS: [&str; 2] = ["선생님", "교사"];

fn normalize_tag(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    cleaned
        .split_whitespace()
        .filter(|word| !TAG_EXCLUDE_WORDS.contains(word))
        .collect::<Vec<_>>()
        .join(" ")
}

pub struct DownloadSource {
    pub source_type: String,
    pub source_id: u64,
    pub report_date: DateTime<Utc>,
    pub report_content: Option<String>,
    pub author_name: String,
    pub center_name: Option<String>,
    pub class_id: Option<u64>,
    pub class_name: String,
    pub child_id: u64,
    pub child_name: String,
    pub attached_images: Vec<ResourceImageResponse>,
}

impl DownloadSource {
    fn xmp_tags(&self) -> XmpTags {
        let local_date = layout::kst(&self.report_date);
        let mut keywords = vec![
            String::from("키즈노트"),
            self.source_type.clone(),
            self.child_name.clone(),
            self.class_name.clone(),
        ];
        if let Some(center_name) = &self.center_name {
            keywords.push(center_name.clone());
        }
        keywords.push(format!("{}년", local_date.format("%Y")));
        let keywords = keywords.iter().map(|k| normalize_tag(k)).collect();
        XmpTags {
            keywords,
            // 작성자(교사 이름)는 개인정보라 넣지 않음
            description: Some(if self.class_name.trim().is_empty() {
                format!("{} {}", local_date.format("%Y년 %-m월 %-e일"), self.source_type)
            } else {
                format!(
                    "{} {} · {}",
                    local_date.format("%Y년 %-m월 %-e일"),
                    self.source_type,
                    self.class_name
                )
            }),
        }
    }
}

pub struct DownloadCommand {
    args: DownloadArgs,
    config: KnBackupConfig,
    kidsnote_sdk: KidsnoteSdk,
    index: Option<layout::FileIndex>,
}

impl DownloadCommand {
    pub async fn run(args: &DownloadArgs) {
        let mut args = args.clone();
        let config_path = args.config_path.clone();
        let config = match KnBackupConfig::from_file(&config_path) {
            Ok(config) => config,
            Err(err) => {
                log::error!(target:"config", "{}", err);
                return;
            }
        };
        if let Some(profile) = &config.default {
            args.update_profile(profile);
        }

        let kidsnote_options = KidsnoteOptions::new(args.client_id.clone());
        let kidsnote_sdk = KidsnoteSdk::new(kidsnote_options);
        if let Some(refresh_token) = args.refresh_token.clone() {
            kidsnote_sdk.set_refresh_token(refresh_token, args.user_id.clone());
        }

        let mut inst = Self {
            args,
            config,
            kidsnote_sdk,
            index: None,
        };
        let errors = inst.check_output();
        if !errors.is_empty() {
            for err in errors {
                log::error!(target:"config", "{}", err);
            }
            log::error!(target:"config", "output config check failed. path={}", config_path);
            std::process::exit(2);
        }
        inst.next().await;
    }

    /// 받기 전에 저장 경로와 폴더 템플릿을 검사한다
    fn check_output(&self) -> Vec<String> {
        let write_test = !self.args.test;
        let mut errors = Vec::new();
        if let Err(err) = layout::check_template(&self.dir_template()) {
            errors.push(err);
        }
        let global_name = if self.args.output_dir.is_some() { "-o" } else { "output.path" };
        if let Err(err) = layout::check_output_dir(global_name, &self.global_base(), write_test) {
            errors.push(err);
        }
        for (name, child) in &self.config.children {
            if let Some(path) = &child.path {
                let key = format!("children.\"{}\".path", name);
                if let Err(err) = layout::check_output_dir(&key, &expand_home(path), write_test) {
                    errors.push(err);
                }
            }
        }
        errors
    }

    fn global_base(&self) -> PathBuf {
        let path = self.args.output_dir.clone()
            .or_else(|| self.config.output.path.clone())
            .unwrap_or_else(|| DEFAULT_OUTPUT_PATH.to_string());
        expand_home(&path)
    }

    fn child_base(&self, child_name: &str) -> PathBuf {
        match self.config.children.get(child_name).and_then(|c| c.path.clone()) {
            Some(path) => expand_home(&path),
            None => self.global_base(),
        }
    }

    fn dir_template(&self) -> String {
        self.config.output.dir.clone()
            .unwrap_or_else(|| DEFAULT_OUTPUT_DIR.to_string())
    }

    ///
    async fn next(&mut self) {
        log::info!(target:"login","kidsnote user refresh_token checking..");
        let auth_result = if let Some(refresh_token) = self.args.refresh_token.clone() {
            log::info!(target:"login","kidsnote user refresh_token login mode start.");
            match self
                .kidsnote_sdk
                .auth()
                .refresh_token(refresh_token.as_str())
                .await
            {
                Ok(result) => {
                    log::info!(target:"login","kidsnote user refresh_token succeeded.");
                    Some(result)
                }
                Err(err) => {
                    log::error!(target:"login","kidsnote user refresh_token fail. {}", err);
                    None
                }
            }
        } else if let (Some(user_id), Some(user_pass)) =
            (self.args.user_id.clone(), self.args.user_pass.clone())
        {
            log::info!(target:"login","kidsnote user password login mode start.");
            match self
                .kidsnote_sdk
                .auth()
                .login(user_id.as_str(), user_pass.as_str())
                .await
            {
                Ok(result) => {
                    log::info!(target:"login","kidsnote user password login succeeded.");
                    Some(result)
                }
                Err(err) => {
                    log::error!(target:"login","kidsnote user password login fail. {}", err);
                    None
                }
            }
        } else {
            None
        };

        if let Some(auth_result) = auth_result {
            if let Ok(me) = self.step_myinfo().await {
                self.config
                    .set_default(me.user.username, auth_result.refresh_token.clone());
                self.config.save(self.args.config_path.clone());

                for name in self.config.children.keys() {
                    if !me.children.iter().any(|c| &c.name == name) {
                        log::warn!(target:"config", "children.\"{}\" does not match any child in kidsnote.", name);
                    }
                }

                if self.args.migrate {
                    let mut bases = vec![self.global_base()];
                    for child in self.config.children.values() {
                        if let Some(path) = &child.path {
                            let path = expand_home(path);
                            if !bases.contains(&path) {
                                bases.push(path);
                            }
                        }
                    }
                    bases.retain(|b| b.is_dir());
                    log::info!(target: "migrate", "scan start. bases={:?}", bases);
                    let index = layout::FileIndex::scan(&bases);
                    log::info!(target: "migrate", "scan end. files={}", index.len());
                    self.index = Some(index);
                }

                for child in me.children {
                    if child.id == 0 {
                        log::warn!(target:"myinfo", "child without id skipped.");
                        continue;
                    }
                    log::info!(target:"myinfo", "[child][{}] center look up.", child.name);
                    let mut center_map = HashMap::new();
                    for enroll in child.enrollment {
                        center_map.entry(enroll.center_id)
                            .or_insert(enroll.center_name);
                    }
                    
                    if let Err(err) = self.step_child_report_download(child.id, child.name.clone(), center_map)
                        .await
                    {
                        log::error!(target:"myinfo","step_child_report_download error. {}", err);
                    }
                }
            }
        } else {
            log::error!(target:"login","Error. Invalid args");
        }
    }

    /// 내정보
    async fn step_myinfo(&mut self) -> Result<MeInfoResponse, AuthError> {
        log::info!(target:"myinfo","kidsnote user info look up start.");
        match self.kidsnote_sdk.user().get_myinfo().await {
            Ok(result) => {
                log::info!(target:"myinfo","kidsnote user info look up succeeded. username={}", result.user.username);
                log::info!(target:"myinfo", "child look up");
                for child in &result.children {
                    if child.enrollment.is_empty() {
                        log::info!(target:"myinfo","child. name={}", child.name);
                    } else {
                        for enroll in &child.enrollment {
                            log::info!(target:"myinfo","name={}, enrollment={} - {}", child.name, enroll.center_name, enroll.class_name);
                        }
                    }
                }
                Ok(result)
            }
            Err(err) => {
                log::error!(target:"myinfo","kidsnote user info look up fail.");
                log::error!("{}", err);
                Err(err)
            }
        }
    }

    /// 알림장
    async fn step_child_report_download(
        &mut self,
        child_id: u64,
        child_name: String,
        center_map: HashMap<u64, String>,
    ) -> Result<i32, AuthError> {
        log::info!(target:"report","Child:[{}]:Start", child_id);

        let mut result = 0;

        // cls로는 필터링 되는데 center로는 필터가 안된다.

        // 날짜 필터링
        let mut report_options = GetReportsParam::new();
        if self.args.date_start.is_some() && self.args.date_end.is_some() {
            report_options.date_start = self.args.date_start.clone();
            report_options.date_end = self.args.date_end.clone();
            report_options.tz = Some("Asia/Seoul".to_string());
        } else if self.args.date_start.is_some() {
            report_options.date_start = self.args.date_start.clone();
            report_options.date_end = self.args.date_start.clone();
            report_options.tz = Some("Asia/Seoul".to_string());
        } else if self.args.date_end.is_some() {
            report_options.date_start = self.args.date_end.clone();
            report_options.date_end = self.args.date_end.clone();
            report_options.tz = Some("Asia/Seoul".to_string());
        }

        let mut loop_count = 0;
        loop {
            loop_count += 1;

            log::info!(target: "report", "[Child][{}][report] look up. page={:?}, ds={:?}, de={:?}", child_name, report_options.page, report_options.date_start, report_options.date_end);
            // 일시적인 오류는 몇 번 다시 시도한다
            let mut reports = self
                .kidsnote_sdk
                .child()
                .get_reports(child_id, Some(report_options.clone()))
                .await;
            for retry in 1..=3 {
                if reports.is_ok() {
                    break;
                }
                log::warn!(target: "report", "[Child][{}][report] look up retry {}.", child_name, retry);
                tokio::time::sleep(Duration::from_secs(3 * retry)).await;
                reports = self
                    .kidsnote_sdk
                    .child()
                    .get_reports(child_id, Some(report_options.clone()))
                    .await;
            }
            match reports {
                Ok(report_result) => {
                    report_options.page = report_result.next.clone();

                    if !report_result.results.is_empty() {
                        let mut download_sources = Vec::new();
                        for report in report_result.results {
                            if report.id == 0 {
                                log::warn!(target: "report", "[Child][{}][report] report without id skipped.", child_name);
                                continue;
                            }
                            let center_name = report.center
                                .and_then(|f| center_map.get(&f).cloned())
                                .filter(|c| !c.trim().is_empty());

                            download_sources.push(DownloadSource {
                                source_type: String::from("알림장"),
                                source_id: report.id,
                                report_date: report.created,
                                report_content: report.content,
                                author_name: report.author_name,
                                center_name: center_name,
                                class_id: report.cls,
                                class_name: normalize_tag(&report.class_name.clone().unwrap_or_default()),
                                child_id,
                                child_name: child_name.clone(),
                                attached_images: report.attached_images,
                            });
                            result += 1;
                        }
                        self.step_child_report_sourece_download(download_sources)
                            .await;
                    } else {
                        report_options.page = None;
                    }
                }
                Err(err) => {
                    report_options.page = None;
                    log::error!(target: "report", "[Child][{}][report] look up error. {}", child_name, err);
                    return Err(err);
                }
            }

            if report_options.page.is_none() {
                break;
            }

            tokio::time::sleep(Duration::from_secs(1)).await;

            if loop_count > 10000 {
                log::error!("The loop count is excessive. loop={}", loop_count);
                break;
            } 
        }

        log::info!("[child][{}][report] End.", child_id);

        Ok(result)
    }

    async fn step_child_report_sourece_download(&mut self, sources: Vec<DownloadSource>) {
        for source in sources {
            let tags = source.xmp_tags();

            // 알림장 텍스트 변환해서 저장
            let local_date = layout::kst(&source.report_date);
            let title = format!(
                "제목 : {} {}",
                local_date.format("%Y년 %-m월 %-e일"),
                source.source_type
            );

            let child_base = self.child_base(&source.child_name);
            let center = source.center_name.clone().unwrap_or_default();
            let output_base_path = child_base.join(layout::render_dir(
                &self.dir_template(),
                &PathVars {
                    child: &source.child_name,
                    kind: &source.source_type,
                    center: &center,
                    class: &source.class_name,
                    date: local_date,
                },
            ));
            let stem = layout::file_stem(&local_date, &source.child_name, &source.source_type, source.source_id);

            // --migrate: 새 위치에 없으면 다른 곳에 있는 같은 이름(예전 UTC 이름 포함)을 옮겨 온다
            let legacy_stem = layout::legacy_stem(&source.report_date, &source.child_name, &source.source_type, source.source_id);
            let index = if self.args.test { None } else { self.index.as_ref() };
            let mut moved_from: Vec<PathBuf> = Vec::new();
            let mut adopt = |target: &Path, suffix: &str| {
                let Some(index) = index else { return };
                if target.exists() {
                    return;
                }
                let names = [format!("{}{}", stem, suffix), format!("{}{}", legacy_stem, suffix)];
                let found = index.find(&names, target);
                let Some(from) = found.first() else { return };
                if found.len() > 1 {
                    log::warn!(target: "migrate", "duplicate files. {:?}", found);
                }
                match layout::move_file(from, target) {
                    Ok(()) => {
                        log::info!(target: "migrate", "moved. {} -> {}", from.display(), target.display());
                        if let Some(parent) = from.parent() {
                            moved_from.push(parent.to_path_buf());
                        }
                    }
                    Err(err) => log::warn!(target: "migrate", "{}", err),
                }
            };

            let text_file = output_base_path.join(format!("{}.txt", stem));
            let image_file = output_base_path.join(format!("{}.jpg", stem));
            adopt(&text_file, ".txt");
            adopt(&image_file, ".jpg");
            if !self.args.test {
                if let Err(err) = std::fs::create_dir_all(&output_base_path) {
                    log::error!(target: "report", "dir create fail. path={} {}", output_base_path.display(), err);
                }
            }

            if let Some(contents) = source.report_content {
                if !contents.trim().is_empty() {
                    let new_contents = contents.replace("  ", " ");
                    let new_contents: Vec<&str> = new_contents.lines()
                        .map(|s| s.trim())
                        .collect();
                    if !new_contents.is_empty() {
                        if !self.args.test {
                            if let Some(output_file) = text_file.to_str() {
                                match ImageTool::text_to_txt_file(
                                    title.as_str(),
                                    &source.center_name,
                                    &source.author_name,
                                    &new_contents,
                                    output_file,
                                    source.report_date,
                                ) {
                                    Ok(_) => {
                                        log::info!(target: "report", "[Child][{}][report][{}][Content] text save.", source.child_name, source.source_id);
                                    }
                                    Err(err) => {
                                        log::error!(target: "report", "[Child][{}][report][{}][Content] text save error. {}", source.child_name, source.source_id, err);
                                    }
                                }
                            }
                            if let Some(output_file) = image_file.to_str() {
                                match ImageTool::text_to_image_file(
                                    title.as_str(),
                                    &source.center_name,
                                    &source.author_name,
                                    &new_contents,
                                    output_file,
                                    source.report_date,
                                    Some(&tags),
                                ) {
                                    Ok(_) => {
                                        log::info!(target: "report", "[Child][{}][report][{}][Content] Convert text to image and save.", source.child_name, source.source_id);
                                    }
                                    Err(err) => {
                                        log::error!(target: "report", "[Child][{}][report][{}][Content] Convert text to image and save error. {}", source.child_name, source.source_id, err);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            
            // 이미지 다운로드 받기
            let file_time = FileTime::from_unix_time(source.report_date.timestamp(), 0);
            for image in source.attached_images {
                if image.id == 0 || image.original.trim().is_empty() {
                    log::warn!(target: "report", "[Child][{}][report][{}] image without id or url skipped.", source.child_name, source.source_id);
                    continue;
                }
                // 기존 파일 이름과 같아야 해서 예전 규칙(없으면 png)을 유지한다
                let extension = Path::new(&image.original_file_name)
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("png");
                let output_file = output_base_path.join(format!("{}_{}.{}", stem, image.id, extension));
                adopt(&output_file, &format!("_{}.{}", image.id, extension));
                if let Some(output_file) = output_file.to_str() {
                    if !self.args.test {
                        match self
                            .kidsnote_sdk
                            .resource()
                            .download_image(
                                &image.original,
                                file_time,
                                output_file,
                                Some(&tags),
                            )
                            .await
                        {
                            Ok(download_result) => {
                                if download_result {
                                    log::info!(target: "report", "[Child][{}][report][{}][Image][{}] download.", source.child_name, source.source_id, image.id);
                                    log::debug!(target: "report", "File created. path={}", output_file);
                                } else if self.args.retag && XmpTool::is_supported(Path::new(output_file)) {
                                    match XmpTool::apply_to_file(Path::new(output_file), &tags) {
                                        Ok(true) => log::info!(target: "report", "[Child][{}][report][{}][Image][{}] retag.", source.child_name, source.source_id, image.id),
                                        Ok(false) => log::info!(target: "report", "[Child][{}][report][{}][Image][{}] retag skip (same).", source.child_name, source.source_id, image.id),
                                        Err(err) => log::error!(target: "report", "[Child][{}][report][{}][Image][{}] retag error. {}", source.child_name, source.source_id, image.id, err),
                                    }
                                } else {
                                    log::info!(target: "report", "[Child][{}][report][{}][Image][{:?}] download skip.", source.child_name, source.source_id, image.id);
                                    log::debug!(target: "report", "File skip. path={}", output_file);
                                }
                            }
                            Err(err) => {
                                log::error!(target: "report", "[Child][{}][report][{}][Image][{}] download error. {}", source.child_name, source.source_id, image.id, err);
                            }
                        }
                    } else {
                        log::info!(target: "report", "[Test][Child][{}][report][{}][Image][{}] download.", source.child_name, source.source_id, image.id);
                        log::error!(target: "report", "Download error. path={}", output_file);
                    }
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            }

            if let Some(index) = index {
                moved_from.sort();
                moved_from.dedup();
                for dir in &moved_from {
                    if let Some(base) = index.base_of(dir) {
                        layout::remove_empty_dirs(dir, base);
                    }
                }
            }

            // (미구현) 비디오 다운로드 받기
            // (미구현) 첨부파일 다운로드 받기
            // (미구현) 알림장 텍스트 다운로드 받기
            // (미구현) 댓글 다운로드 받기
        }
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_tag;

    #[test]
    fn normalize_tag_cleans_class_names() {
        assert_eq!(normalize_tag("(해바라기반)"), "해바라기반");
        assert_eq!(normalize_tag("0세반 선생님"), "0세반");
        assert_eq!(normalize_tag("[해바라기반] 교사"), "해바라기반");
        assert_eq!(normalize_tag("  꽃잎  1반 "), "꽃잎 1반");
        assert_eq!(normalize_tag("달님1"), "달님1");
        assert_eq!(normalize_tag("2024년"), "2024년");
        assert_eq!(normalize_tag("선생님"), "");
        assert_eq!(normalize_tag("()"), "");
    }
}
