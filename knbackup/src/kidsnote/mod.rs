use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Write,
    path::PathBuf,
};

use serde::{Deserialize, Serialize};

pub const DEFAULT_OUTPUT_PATH: &str = "./output";
pub const DEFAULT_OUTPUT_DIR: &str = "키즈노트 {child}/{type}/{yyyy}/{mm}";

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct KnBackupConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<KidsnoteConfigProfile>,
    #[serde(skip_serializing_if = "OutputConfig::is_empty")]
    pub output: OutputConfig,
    /// 아이별 설정. 키는 키즈노트의 아이 이름
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub children: BTreeMap<String, ChildConfig>,
    /// 키즈노트 반 이름 → 쓸 반 이름
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub class_alias: BTreeMap<String, String>,
    /// 반 이름 → 원 이름. API가 원 정보를 주지 않을 때 쓴다
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub class_center: BTreeMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct KidsnoteConfigProfile {
    pub user_id: Option<String>,
    pub refresh_token: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct OutputConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
}

impl OutputConfig {
    fn is_empty(&self) -> bool {
        self.path.is_none() && self.dir.is_none()
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct ChildConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

pub fn expand_home(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        dirs::home_dir().unwrap_or(PathBuf::from("./")).join(rest)
    } else {
        PathBuf::from(path)
    }
}

impl KnBackupConfig {
    /// 파일이 없으면 빈 설정, 형식이 틀리면 에러
    pub fn from_file(config_path: &str) -> Result<KnBackupConfig, String> {
        let path = expand_home(config_path);
        if !path.exists() {
            return Ok(KnBackupConfig::default());
        }
        let toml_string = fs::read_to_string(&path)
            .map_err(|err| format!("config file read fail. path={} {}", config_path, err))?;
        toml::from_str(&toml_string)
            .map_err(|err| format!("config file parse fail. path={} {}", config_path, err))
    }

    pub fn set_default(&mut self, user_id: String, refresh_token: String) {
        self.default = Some(KidsnoteConfigProfile {
            user_id: Some(user_id),
            refresh_token: Some(refresh_token),
        });
    }

    pub fn save(&self, save_path: String) {
        let config_path = expand_home(&save_path);
        if let Some(parent_dir) = config_path.parent() {
            if !parent_dir.exists() {
                if let Err(err) = fs::create_dir_all(parent_dir) {
                    log::info!(target:"config", "config file dir create fail. {}", err);
                }
            }
        }

        let toml_string = match toml::to_string(&self) {
            Ok(s) => s,
            Err(err) => {
                log::error!(target:"config", "config serialize fail. {}", err);
                return;
            }
        };
        match File::create(config_path) {
            Ok(mut file) => {
                if let Err(err) = file.write_all(toml_string.as_bytes()) {
                    log::error!(target:"config", "config file save fail. {}", err);
                } else {
                    log::info!(target:"config", "config file save. path={}", save_path);
                }
            }
            Err(err) => {
                log::error!(target:"config", "config file create fail. {}", err);
            }
        }
    }

    pub fn class_name(&self, raw: &str) -> String {
        let raw = raw.trim();
        self.class_alias
            .get(raw)
            .cloned()
            .unwrap_or_else(|| raw.to_string())
    }

    pub fn center_of_class(&self, class_name: &str) -> Option<String> {
        self.class_center.get(class_name).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_roundtrip() {
        let src = r#"
[default]
user_id = "user"
refresh_token = "token"

[output]
path = "/data/photo"
dir = "{child}/{yyyy}/{mm}"

[children."홍길동"]
path = "/data/photo/홍길동"

[class_alias]
"(해바라기반)" = "해바라기반"

[class_center]
"해바라기반" = "새싹어린이집"
"#;
        let config: KnBackupConfig = toml::from_str(src).unwrap();
        assert_eq!(config.output.path.as_deref(), Some("/data/photo"));
        assert_eq!(config.children["홍길동"].path.as_deref(), Some("/data/photo/홍길동"));
        assert_eq!(config.class_name(" (해바라기반) "), "해바라기반");
        assert_eq!(config.class_name("달님반"), "달님반");
        assert_eq!(config.center_of_class("해바라기반").as_deref(), Some("새싹어린이집"));

        let again: KnBackupConfig = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
        assert_eq!(again.class_center, config.class_center);
        assert_eq!(again.children["홍길동"].path, config.children["홍길동"].path);
    }

    #[test]
    fn old_config_still_parses() {
        let config: KnBackupConfig =
            toml::from_str("[default]\nuser_id = \"user\"\nrefresh_token = \"token\"\n").unwrap();
        assert!(config.output.is_empty());
        let saved = toml::to_string(&config).unwrap();
        assert!(!saved.contains("[output]"));
    }

    #[test]
    fn broken_config_is_error() {
        let dir = std::env::temp_dir().join("knb-config-test");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("broken.toml");
        fs::write(&path, "[default\n").unwrap();
        assert!(KnBackupConfig::from_file(path.to_str().unwrap()).is_err());
        assert!(KnBackupConfig::from_file(dir.join("none.toml").to_str().unwrap()).unwrap().default.is_none());
    }
}
