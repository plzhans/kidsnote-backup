use chrono::{DateTime, Utc};
use clap::Parser;
use filetime::FileTime;
use kidsnote_sdk::{
    auth::error_types::AuthError, center::datatypes::GetNoticesParam, child::datatypes::{GetAlbumsParam, GetReportsParam}, options::KidsnoteOptions,
    resource::datatypes::{ResourceImageResponse, ResourceVideoResponse},
    tool::{image_tool::ImageTool, mp4_tool::{self, Mp4Tool}, xmp_tool::{XmpTags, XmpTool}},
    user::datatypes::MeInfoResponse, KidsnoteSdk,
};

use std::{
    collections::HashMap, path::{Path, PathBuf}, time::Duration
};

use crate::kidsnote::{expand_home, KidsnoteConfigProfile, KnBackupConfig, DEFAULT_OUTPUT_DIR, DEFAULT_OUTPUT_PATH};
use crate::layout::{self, PathVars, RootDir};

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

    /// 이 이름의 아이만 받는다 (키즈노트에 등록된 이름). 없으면 모든 아이
    #[arg(long = "child", value_name = "Child Name")]
    pub child: Option<String>,

    /// 저장 경로 바로 아래 첫 폴더 이름. {child}(아이 이름) 등 변수를 쓸 수 있다 (기본 "키즈노트 {child}")
    #[arg(long = "root-dir", value_name = "Dir Name", conflicts_with = "no_root_dir")]
    pub root_dir: Option<String>,

    /// 첫 폴더를 만들지 않고 저장 경로 바로 아래에 연도 폴더부터 만든다
    #[arg(long = "no-root-dir")]
    pub no_root_dir: bool,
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
            child: None,
            root_dir: None,
            no_root_dir: false,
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

pub struct Enrollment {
    pub center_id: u64,
    pub center_name: String,
    pub class_id: Option<u64>,
    pub class_name: String,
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
    pub attached_videos: Vec<ResourceVideoResponse>,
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
        if let Some(name) = self.args.root_dir.as_deref() {
            if let Err(err) = layout::check_root_dir(name) {
                errors.push(err);
            }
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

                if let Some(name) = self.args.child.as_deref() {
                    if !me.children.iter().any(|c| child_selected(Some(name), &c.name)) {
                        let names: Vec<&str> = me.children.iter().map(|c| c.name.as_str()).collect();
                        log::error!(target:"myinfo", "--child \"{}\" does not match any child. children={:?}", name, names);
                        std::process::exit(2);
                    }
                }

                for child in me.children {
                    if !child_selected(self.args.child.as_deref(), &child.name) {
                        log::info!(target:"myinfo", "[child][{}] skipped by --child.", child.name);
                        continue;
                    }
                    if child.id == 0 {
                        log::warn!(target:"myinfo", "child without id skipped.");
                        continue;
                    }
                    log::info!(target:"myinfo", "[child][{}] center look up.", child.name);
                    let mut center_map = HashMap::new();
                    let mut enrollments = Vec::new();
                    for enroll in child.enrollment {
                        center_map.entry(enroll.center_id)
                            .or_insert(enroll.center_name.clone());
                        if enroll.center_id != 0 {
                            enrollments.push(Enrollment {
                                center_id: enroll.center_id,
                                center_name: enroll.center_name,
                                class_id: (enroll.belong_to_class != 0).then_some(enroll.belong_to_class),
                                class_name: enroll.class_name,
                            });
                        }
                    }
                    
                    if let Err(err) = self.step_child_report_download(child.id, child.name.clone(), center_map.clone())
                        .await
                    {
                        log::error!(target:"myinfo","step_child_report_download error. {}", err);
                    }

                    for enroll in &enrollments {
                        if let Err(err) = self.step_center_notice_download(child.id, child.name.clone(), enroll)
                            .await
                        {
                            log::error!(target:"notice","step_center_notice_download error. {}", err);
                        }
                    }

                    if let Err(err) = self.step_child_album_download(child.id, child.name.clone(), &center_map, &enrollments)
                        .await
                    {
                        log::error!(target:"album","step_child_album_download error. {}", err);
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

    /// 날짜 조건 (YYYY-MM-DD). 하나만 주면 그날 하루
    fn date_range(&self) -> Option<(String, String)> {
        match (&self.args.date_start, &self.args.date_end) {
            (Some(s), Some(e)) => Some((s.clone(), e.clone())),
            (Some(d), None) | (None, Some(d)) => Some((d.clone(), d.clone())),
            (None, None) => None,
        }
    }

    /// 날짜별 조회 목록. 기간이 없으면 [None] (전체)
    fn query_days(&self) -> Vec<Option<String>> {
        match self.date_range() {
            Some((start, end)) => match days_between(&start, &end) {
                Some(days) => days.into_iter().map(Some).collect(),
                None => {
                    log::warn!(target: "report", "invalid date range. start={}, end={}. look up all and filter.", start, end);
                    vec![None]
                }
            },
            None => vec![None],
        }
    }

    /// 공지사항. 원 단위라 지금 다니는 원만 조회된다
    async fn step_center_notice_download(
        &mut self,
        child_id: u64,
        child_name: String,
        enroll: &Enrollment,
    ) -> Result<i32, AuthError> {
        let center_id = enroll.center_id;
        let center_name = enroll.center_name.clone();
        log::info!(target: "notice", "[Child][{}][notice] center={} start.", child_name, center_name);
        let range = self.date_range();
        let mut result = 0;
        // 하루 조회(date)만 있어서 기간이면 날짜마다 조회한다
        for (i, day) in self.query_days().into_iter().enumerate() {
            if i > 0 {
                // 날짜별로 연달아 부르지 않게 조금 쉰다
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        let mut param = GetNoticesParam::new();
        param.cls = enroll.class_id;
        param.tz = Some("Asia/Seoul".to_string());
        param.date = day;
        // 투표는 끝나면 지워지는 글이라 남기지 않는다
        param.survey = Some(false);
        let mut loop_count = 0;
        loop {
            loop_count += 1;
            log::info!(target: "notice", "[Child][{}][notice] look up. page={:?}", child_name, param.page);
            let mut notices = self.kidsnote_sdk.center().get_notices(center_id, Some(param.clone())).await;
            for retry in 1..=3 {
                if notices.is_ok() {
                    break;
                }
                log::warn!(target: "notice", "[Child][{}][notice] look up retry {}.", child_name, retry);
                tokio::time::sleep(Duration::from_secs(3 * retry)).await;
                notices = self.kidsnote_sdk.center().get_notices(center_id, Some(param.clone())).await;
            }
            let notices = match notices {
                Ok(notices) => notices,
                Err(err) => {
                    log::error!(target: "notice", "[Child][{}][notice] look up error. {}", child_name, err);
                    return Err(err);
                }
            };

            let mut sources = Vec::new();
            for notice in notices.results {
                if notice.id == 0 {
                    log::warn!(target: "notice", "[Child][{}][notice] notice without id skipped.", child_name);
                    continue;
                }
                // 고정 공지처럼 다른 날 글이 섞여 와도 기간 밖은 받지 않는다
                if let Some((start, end)) = &range {
                    let day = layout::kst(&notice.created).format("%Y-%m-%d").to_string();
                    if &day < start || &day > end {
                        continue;
                    }
                }
                let title = notice.title.clone().unwrap_or_default();
                let content = notice.content.clone().unwrap_or_default();
                let body = match (title.trim().is_empty(), content.trim().is_empty()) {
                    (true, _) => content,
                    (false, true) => title,
                    (false, false) => format!("{}\n\n{}", title.trim(), content),
                };
                sources.push(DownloadSource {
                    source_type: String::from("공지사항"),
                    source_id: notice.id,
                    report_date: notice.created,
                    report_content: Some(body),
                    author_name: notice.author_name,
                    center_name: Some(center_name.clone()),
                    class_id: notice.cls,
                    class_name: normalize_tag(&notice.class_name.clone().unwrap_or_default()),
                    child_id,
                    child_name: child_name.clone(),
                    attached_images: notice.attached_images,
                    attached_videos: notice.attached_video.into_iter().collect(),
                });
                result += 1;
            }
            if !sources.is_empty() {
                self.step_child_report_sourece_download(sources).await;
            }

            param.page = next_page(&notices.next);
            if param.page.is_none() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
            if loop_count > 10000 {
                log::error!(target: "notice", "The loop count is excessive. loop={}", loop_count);
                break;
            }
        }
        }
        log::info!(target: "notice", "[Child][{}][notice] center={} end. count={}", child_name, center_name, result);
        Ok(result)
    }

    /// 앨범. 알림장처럼 아이 기준으로 전체를 조회하고, 안 되면 지금 원/반 조건으로 조회한다
    async fn step_child_album_download(
        &mut self,
        child_id: u64,
        child_name: String,
        center_map: &HashMap<u64, String>,
        enrollments: &[Enrollment],
    ) -> Result<i32, AuthError> {
        let mut total = 0;
        // 하루 조회(date)만 있어서 기간이면 날짜마다 조회한다
        for (i, day) in self.query_days().into_iter().enumerate() {
            if i > 0 {
                // 날짜별로 연달아 부르지 않게 조금 쉰다
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            let mut base = GetAlbumsParam::new();
            base.child = Some(child_id);
            base.date = day;
            match self.album_pages(child_id, &child_name, base.clone(), center_map).await {
                Ok(count) => total += count,
                Err((true, err)) => {
                    log::warn!(target: "album", "[Child][{}][album] look up without center failed, retry by enrollment. {}", child_name, err);
                    for enroll in enrollments {
                        let mut param = base.clone();
                        param.center = Some(enroll.center_id);
                        param.cls = enroll.class_id;
                        total += self.album_pages(child_id, &child_name, param, center_map).await.map_err(|(_, e)| e)?;
                    }
                }
                Err((false, err)) => return Err(err),
            }
        }
        log::info!(target: "album", "[Child][{}][album] end. count={}", child_name, total);
        Ok(total)
    }

    /// 앨범 페이지를 끝까지 받는다. 에러면 (첫 페이지였는지, 에러)
    async fn album_pages(
        &mut self,
        child_id: u64,
        child_name: &str,
        mut param: GetAlbumsParam,
        center_map: &HashMap<u64, String>,
    ) -> Result<i32, (bool, AuthError)> {
        let range = self.date_range();
        let mut result = 0;
        let mut loop_count = 0;
        loop {
            loop_count += 1;
            log::info!(target: "album", "[Child][{}][album] look up. page={:?}, center={:?}, cls={:?}", child_name, param.page, param.center, param.cls);
            let mut items = self.kidsnote_sdk.child().get_albums(child_id, Some(param.clone())).await;
            for retry in 1..=3 {
                if items.is_ok() {
                    break;
                }
                log::warn!(target: "album", "[Child][{}][album] look up retry {}.", child_name, retry);
                tokio::time::sleep(Duration::from_secs(3 * retry)).await;
                items = self.kidsnote_sdk.child().get_albums(child_id, Some(param.clone())).await;
            }
            let items = match items {
                Ok(items) => items,
                Err(err) => {
                    log::error!(target: "album", "[Child][{}][album] look up error. {}", child_name, err);
                    return Err((loop_count == 1, err));
                }
            };

            let mut sources = Vec::new();
            for item in items.results {
                if item.id == 0 {
                    log::warn!(target: "album", "[Child][{}][album] album without id skipped.", child_name);
                    continue;
                }
                // 다른 날 글이 섞여 와도 기간 밖은 받지 않는다
                if let Some((start, end)) = &range {
                    let day = layout::kst(&item.created).format("%Y-%m-%d").to_string();
                    if &day < start || &day > end {
                        continue;
                    }
                }
                let title = item.title.clone().unwrap_or_default();
                let content = item.content.clone().unwrap_or_default();
                let body = match (title.trim().is_empty(), content.trim().is_empty()) {
                    (true, _) => content,
                    (false, true) => title,
                    (false, false) => format!("{}\n\n{}", title.trim(), content),
                };
                let center_name = item.center
                    .and_then(|c| center_map.get(&c).cloned())
                    .filter(|c| !c.trim().is_empty());
                sources.push(DownloadSource {
                    source_type: String::from("앨범"),
                    source_id: item.id,
                    report_date: item.created,
                    report_content: Some(body),
                    author_name: item.author_name,
                    center_name,
                    class_id: item.cls,
                    class_name: normalize_tag(&item.class_name.clone().unwrap_or_default()),
                    child_id,
                    child_name: child_name.to_string(),
                    attached_images: item.attached_images,
                    attached_videos: item.attached_videos,
                });
                result += 1;
            }
            if !sources.is_empty() {
                self.step_child_report_sourece_download(sources).await;
            }

            param.page = next_page(&items.next);
            if param.page.is_none() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
            if loop_count > 10000 {
                log::error!(target: "album", "The loop count is excessive. loop={}", loop_count);
                break;
            }
        }
        log::debug!(target: "album", "[Child][{}][album] page end. count={}", child_name, result);
        Ok(result)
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
                                attached_videos: report.attached_video.into_iter().collect(),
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

            tokio::time::sleep(Duration::from_millis(100)).await;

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
                    root_dir: if self.args.no_root_dir {
                        RootDir::Omit
                    } else if let Some(name) = self.args.root_dir.as_deref() {
                        RootDir::Name(name)
                    } else {
                        RootDir::Template
                    },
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
                        log::debug!(target: "report", "Test mode, not saved. path={}", output_file);
                    }
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            }

            for video in &source.attached_videos {
                // 연달아 받지 않게 조금 쉰다
                tokio::time::sleep(Duration::from_millis(100)).await;
                let Some(url) = video.best_url() else {
                    log::warn!(target: "report", "[Child][{}][{}][{}] video without url skipped.", source.child_name, source.source_type, source.source_id);
                    continue;
                };
                if video.id == 0 {
                    log::warn!(target: "report", "[Child][{}][{}][{}] video without id skipped.", source.child_name, source.source_type, source.source_id);
                    continue;
                }
                let extension = video_extension(&video.original_file_name, url);
                let output_file = output_base_path.join(format!("{}_{}.{}", stem, video.id, extension));
                adopt(&output_file, &format!("_{}.{}", video.id, extension));
                let Some(output_file) = output_file.to_str() else { continue };
                if self.args.test {
                    log::info!(target: "report", "[Test][Child][{}][{}][{}][Video][{}] download. size={}", source.child_name, source.source_type, source.source_id, video.id, video.file_size);
                    continue;
                }
                // 촬영 시각: 원본 파일 이름에 있으면 그것, 없으면 글 작성 시각
                let created = mp4_tool::time_from_file_name(&video.original_file_name).unwrap_or(source.report_date);
                match self.kidsnote_sdk.resource().download_video(url, file_time, output_file, Some((&tags, created))).await {
                    Ok(true) => log::info!(target: "report", "[Child][{}][{}][{}][Video][{}] download.", source.child_name, source.source_type, source.source_id, video.id),
                    Ok(false) if self.args.retag && Mp4Tool::is_supported(Path::new(output_file)) => {
                        let path = Path::new(output_file);
                        match Mp4Tool::apply_to_file(path, &tags, created) {
                            Ok(true) => {
                                let _ = filetime::set_file_times(path, file_time, file_time);
                                log::info!(target: "report", "[Child][{}][{}][{}][Video][{}] retag.", source.child_name, source.source_type, source.source_id, video.id);
                            }
                            Ok(false) => log::info!(target: "report", "[Child][{}][{}][{}][Video][{}] retag skip (same).", source.child_name, source.source_type, source.source_id, video.id),
                            Err(err) => log::error!(target: "report", "[Child][{}][{}][{}][Video][{}] retag error. {}", source.child_name, source.source_type, source.source_id, video.id, err),
                        }
                    }
                    Ok(false) => log::info!(target: "report", "[Child][{}][{}][{}][Video][{}] download skip.", source.child_name, source.source_type, source.source_id, video.id),
                    Err(err) => log::error!(target: "report", "[Child][{}][{}][{}][Video][{}] download error. {}", source.child_name, source.source_type, source.source_id, video.id, err),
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

            // (미구현) 첨부파일 다운로드 받기
            // (미구현) 알림장 텍스트 다운로드 받기
            // (미구현) 댓글 다운로드 받기
        }
    }
}

/// start~end 날짜 목록 (YYYY-MM-DD). 형식이 틀리거나 순서가 거꾸로면 None
fn days_between(start: &str, end: &str) -> Option<Vec<String>> {
    let s = chrono::NaiveDate::parse_from_str(start, "%Y-%m-%d").ok()?;
    let e = chrono::NaiveDate::parse_from_str(end, "%Y-%m-%d").ok()?;
    if s > e {
        return None;
    }
    Some(s.iter_days().take_while(|d| *d <= e).map(|d| d.format("%Y-%m-%d").to_string()).collect())
}

/// 동영상으로 인정하는 확장자
const VIDEO_EXTENSIONS: &[&str] = &["mp4", "mov", "m4v", "3gp", "avi", "mkv", "webm", "wmv"];

/// 동영상 확장자: 원본 파일 이름, 없으면 URL 경로, 그것도 없으면 mp4.
/// 동영상 확장자가 아니면(예: .data) 다음 후보로 넘어간다
fn video_extension(original_file_name: &str, url: &str) -> String {
    let known = |e: &str| {
        let e = e.to_ascii_lowercase();
        VIDEO_EXTENSIONS.contains(&e.as_str()).then_some(e)
    };
    let from_name = Path::new(original_file_name).extension().and_then(|e| e.to_str()).and_then(known);
    let from_url = || {
        reqwest::Url::parse(url)
            .ok()
            .and_then(|u| Path::new(u.path()).extension().and_then(|e| e.to_str()).and_then(known))
    };
    from_name.or_else(from_url).unwrap_or_else(|| "mp4".to_string())
}

/// 다음 페이지 값. 커서 그대로 오거나 URL로 오면 page 값을 꺼낸다
fn next_page(next: &Option<String>) -> Option<String> {
    let next = next.as_ref()?.trim();
    if next.is_empty() {
        return None;
    }
    if next.starts_with("http") {
        return reqwest::Url::parse(next)
            .ok()?
            .query_pairs()
            .find(|(k, _)| k == "page")
            .map(|(_, v)| v.to_string());
    }
    Some(next.to_string())
}

/// --child가 없으면 모든 아이, 있으면 이름이 같은 아이만
fn child_selected(filter: Option<&str>, name: &str) -> bool {
    match filter {
        Some(f) => f.trim() == name.trim(),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::child_selected;

    #[test]
    fn child_filter_rules() {
        assert!(child_selected(None, "홍길동"));
        assert!(child_selected(Some("홍길동"), "홍길동"));
        assert!(child_selected(Some(" 홍길동 "), "홍길동"));
        assert!(!child_selected(Some("홍길순"), "홍길동"));
    }

    use super::{days_between, next_page, normalize_tag, video_extension};

    #[test]
    fn days_between_rules() {
        assert_eq!(days_between("2026-12-30", "2027-01-02").unwrap(), vec!["2026-12-30", "2026-12-31", "2027-01-01", "2027-01-02"]);
        assert_eq!(days_between("2026-12-24", "2026-12-24").unwrap(), vec!["2026-12-24"]);
        assert_eq!(days_between("2026-12-25", "2026-12-24"), None);
        assert_eq!(days_between("2026/12/24", "2026-12-24"), None);
    }

    #[test]
    fn video_extension_rules() {
        assert_eq!(video_extension("20261224_0.MOV", "https://example.com/a/b.mp4"), "mov");
        assert_eq!(video_extension("", "https://example.com/a/b.mp4?x=1"), "mp4");
        assert_eq!(video_extension("noext", "https://example.com/a/b"), "mp4");
        assert_eq!(video_extension("a.data", "https://example.com/a/b.data"), "mp4");
        assert_eq!(video_extension("a.data", "https://example.com/a/b.MOV"), "mov");
        assert_eq!(video_extension("a.AVI", "https://example.com/a/b.mp4"), "avi");
    }

    #[test]
    fn next_page_cursor_or_url() {
        assert_eq!(next_page(&None), None);
        assert_eq!(next_page(&Some("".into())), None);
        assert_eq!(next_page(&Some("cD0x".into())), Some("cD0x".into()));
        assert_eq!(
            next_page(&Some("https://kapi.kidsnote.com/v1/centers/1/notices/?page=cD0y&page_size=10".into())),
            Some("cD0y".into())
        );
        assert_eq!(next_page(&Some("https://kapi.kidsnote.com/v1/centers/1/notices/".into())), None);
    }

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
