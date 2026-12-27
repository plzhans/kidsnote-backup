use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use chrono::{DateTime, FixedOffset, Utc};

pub fn kst(date: &DateTime<Utc>) -> DateTime<FixedOffset> {
    date.with_timezone(&FixedOffset::east_opt(9 * 3600).unwrap())
}

/// 저장 경로 바로 아래 첫 폴더(폴더 구조의 첫 단계)를 어떻게 만들지
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RootDir<'a> {
    /// 폴더 구조대로 (기본 `키즈노트 {child}`)
    Template,
    /// 이 이름으로 만든다. `{child}` 등 폴더 구조와 같은 변수를 쓸 수 있다
    Name(&'a str),
    /// 만들지 않는다
    Omit,
}

pub struct PathVars<'a> {
    pub child: &'a str,
    pub root_dir: RootDir<'a>,
    pub kind: &'a str,
    pub center: &'a str,
    pub class: &'a str,
    pub date: DateTime<FixedOffset>,
}

fn clean(value: &str) -> String {
    value.trim().replace(['/', '\\'], "_")
}

/// 폴더 템플릿을 채운다. 비어 있는 단계와 `.`, `..`는 버린다
pub fn render_dir(template: &str, vars: &PathVars) -> PathBuf {
    let yyyy = vars.date.format("%Y").to_string();
    let mm = vars.date.format("%m").to_string();
    let dd = vars.date.format("%d").to_string();
    let mut path = PathBuf::new();
    for (i, part) in template.split(['/', '\\']).enumerate() {
        let part = if i == 0 {
            match vars.root_dir {
                RootDir::Template => part.to_string(),
                RootDir::Name(name) => clean(name),  // 변수는 아래에서 채운다
                RootDir::Omit => continue,
            }
        } else {
            part.to_string()
        };
        let part = part
            .replace("{child}", &clean(vars.child))
            .replace("{type}", &clean(vars.kind))
            .replace("{center}", &clean(vars.center))
            .replace("{class}", &clean(vars.class))
            .replace("{yyyy}", &yyyy)
            .replace("{mm}", &mm)
            .replace("{dd}", &dd);
        let part = part.trim();
        if part.is_empty() || part == "." || part == ".." {
            continue;
        }
        path.push(part);
    }
    path
}

const PLACEHOLDERS: [&str; 7] = ["{child}", "{type}", "{center}", "{class}", "{yyyy}", "{mm}", "{dd}"];

/// --root-dir 검사: 비었거나 모르는 변수가 있으면 에러
pub fn check_root_dir(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("--root-dir is empty. use --no-root-dir".to_string());
    }
    let mut rest = name.to_string();
    for p in PLACEHOLDERS {
        rest = rest.replace(p, "");
    }
    if rest.contains(['{', '}']) {
        return Err(format!("--root-dir has unknown placeholder. value={}", name));
    }
    Ok(())
}

/// 폴더 템플릿 검사: 비었거나, 절대 경로거나, `..`나 모르는 값이 있으면 에러
pub fn check_template(template: &str) -> Result<(), String> {
    let t = template.trim();
    if t.is_empty() {
        return Err("output.dir is empty".to_string());
    }
    if t.starts_with(['/', '\\']) || t.chars().nth(1) == Some(':') {
        return Err(format!("output.dir must be relative. dir={}", template));
    }
    if t.split(['/', '\\']).any(|p| p.trim() == "..") {
        return Err(format!("output.dir must not contain '..'. dir={}", template));
    }
    let mut rest = t.to_string();
    for p in PLACEHOLDERS {
        rest = rest.replace(p, "");
    }
    if rest.contains(['{', '}']) {
        return Err(format!(
            "output.dir has unknown value. dir={} (allowed: {})",
            template,
            PLACEHOLDERS.join(" ")
        ));
    }
    Ok(())
}

/// 저장 경로 검사: 있으면 쓸 수 있는 폴더여야 하고, 없으면 상위 폴더가 있어야 한다
pub fn check_output_dir(name: &str, path: &Path, write_test: bool) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err(format!("{} is empty", name));
    }
    if path.exists() {
        if !path.is_dir() {
            return Err(format!("{} is not a directory. path={}", name, path.display()));
        }
        if write_test {
            let probe = path.join(".knbackup_write_test");
            fs::write(&probe, b"")
                .map_err(|err| format!("{} is not writable. path={} {}", name, path.display(), err))?;
            let _ = fs::remove_file(&probe);
        }
        return Ok(());
    }
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    if !parent.is_dir() {
        return Err(format!(
            "{} parent directory not found. path={} (check the path)",
            name,
            path.display()
        ));
    }
    Ok(())
}

pub fn file_stem(date: &DateTime<FixedOffset>, child: &str, kind: &str, id: u64) -> String {
    format!("{}_{}_{}_{}", date.format("%Y%m%d"), clean(child), clean(kind), id)
}

/// 0.0.5까지 쓰던 파일 이름 (날짜가 UTC)
pub fn legacy_stem(date: &DateTime<Utc>, child: &str, kind: &str, id: u64) -> String {
    format!("{}_{}_{}_{}", date.format("%Y%m%d"), child, kind, id)
}

/// 저장 경로 아래 파일을 이름으로 찾는 목록. --migrate 때만 만든다
pub struct FileIndex {
    bases: Vec<PathBuf>,
    files: HashMap<String, Vec<PathBuf>>,
}

impl FileIndex {
    pub fn scan(bases: &[PathBuf]) -> FileIndex {
        let mut index = FileIndex { bases: bases.to_vec(), files: HashMap::new() };
        for base in bases {
            index.walk(base);
        }
        index
    }

    fn walk(&mut self, dir: &Path) {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(err) => {
                log::warn!(target: "migrate", "dir read fail. path={} {}", dir.display(), err);
                return;
            }
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            // Synology 썸네일(@eaDir), 휴지통(#recycle), 숨김 폴더는 건너뛴다
            if name.starts_with(['@', '#', '.']) {
                continue;
            }
            let path = entry.path();
            match entry.file_type() {
                Ok(t) if t.is_dir() => self.walk(&path),
                Ok(t) if t.is_file() && !name.ends_with(".part") => {
                    self.files.entry(name).or_default().push(path);
                }
                _ => {}
            }
        }
    }

    pub fn len(&self) -> usize {
        self.files.values().map(|v| v.len()).sum()
    }

    /// 이름이 같은 파일들 (target 자신은 뺀다)
    pub fn find(&self, names: &[String], target: &Path) -> Vec<PathBuf> {
        names
            .iter()
            .filter_map(|n| self.files.get(n))
            .flatten()
            .filter(|p| p.as_path() != target && p.is_file())
            .fold(Vec::new(), |mut found: Vec<PathBuf>, p| {
                if !found.contains(p) {
                    found.push(p.clone());
                }
                found
            })
    }

    pub fn base_of(&self, path: &Path) -> Option<&Path> {
        self.bases.iter().find(|b| path.starts_with(b)).map(|b| b.as_path())
    }
}

pub fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("dir create fail. path={} {}", parent.display(), err))?;
    }
    fs::rename(from, to)
        .map_err(|err| format!("move fail. {} -> {} {}", from.display(), to.display(), err))
}

/// 비어 있는 예전 폴더를 base 아래까지 지운다
pub fn remove_empty_dirs(dir: &Path, base: &Path) {
    let mut current = Some(dir);
    while let Some(d) = current {
        if d == base || !d.starts_with(base) || fs::remove_dir(d).is_err() {
            break;
        }
        current = d.parent();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn root_dir_check() {
        assert!(check_root_dir("키즈노트 {child}").is_ok());
        assert!(check_root_dir("키즈노트").is_ok());
        assert!(check_root_dir(" ").is_err());
        assert!(check_root_dir("키즈노트 {name}").is_err());
    }

    #[test]
    fn render_root_dir_options() {
        let date = kst(&Utc.with_ymd_and_hms(2026, 12, 24, 3, 0, 0).unwrap());
        let t = crate::kidsnote::DEFAULT_OUTPUT_DIR;
        let v = |root_dir| PathVars { child: "홍길동", root_dir, kind: "알림장", center: "", class: "", date };
        assert_eq!(render_dir(t, &v(RootDir::Template)), PathBuf::from("키즈노트 홍길동/2026/12/알림장"));
        assert_eq!(render_dir(t, &v(RootDir::Name("키즈노트"))), PathBuf::from("키즈노트/2026/12/알림장"));
        assert_eq!(render_dir(t, &v(RootDir::Name("a/b"))), PathBuf::from("a_b/2026/12/알림장"));
        assert_eq!(render_dir(t, &v(RootDir::Name("키즈노트 {child}"))), PathBuf::from("키즈노트 홍길동/2026/12/알림장"));
        assert_eq!(render_dir(t, &v(RootDir::Name("{child} 키즈노트"))), PathBuf::from("홍길동 키즈노트/2026/12/알림장"));
        assert_eq!(render_dir(t, &v(RootDir::Omit)), PathBuf::from("2026/12/알림장"));
        // 첫 단계에 적용된다
        assert_eq!(render_dir("사진/{yyyy}/{type}", &v(RootDir::Omit)), PathBuf::from("2026/알림장"));
        assert_eq!(render_dir("사진/{yyyy}/{type}", &v(RootDir::Name("{child}"))), PathBuf::from("홍길동/2026/알림장"));
    }

    #[test]
    fn render_uses_kst() {
        // UTC 2024-02-29 20:00 = KST 2024-03-01 05:00
        let date = Utc.with_ymd_and_hms(2024, 2, 29, 20, 0, 0).unwrap();
        let local = kst(&date);
        let v = PathVars { child: "홍길동", root_dir: RootDir::Template, kind: "알림장", center: "", class: "해바라기반", date: local };
        assert_eq!(
            render_dir("키즈노트 {child}/{type}/{yyyy}/{mm}", &v),
            PathBuf::from("키즈노트 홍길동/알림장/2024/03")
        );
        assert_eq!(file_stem(&local, "홍길동", "알림장", 7), "20240301_홍길동_알림장_7");
        assert_eq!(legacy_stem(&date, "홍길동", "알림장", 7), "20240229_홍길동_알림장_7");
    }

    #[test]
    fn render_drops_empty_and_unsafe_parts() {
        let date = kst(&Utc.with_ymd_and_hms(2024, 5, 1, 3, 0, 0).unwrap());
        let v = PathVars { child: "홍/길동", root_dir: RootDir::Template, kind: "알림장", center: "", class: "..", date };
        assert_eq!(
            render_dir("{center}/../{class}/{child}/{yyyy}-{mm}-{dd}", &v),
            PathBuf::from("홍_길동/2024-05-01")
        );
    }

    #[test]
    fn template_check() {
        assert!(check_template("키즈노트 {child}/{type}/{yyyy}/{mm}").is_ok());
        assert!(check_template("{child}/{yyyy}-{mm}-{dd}/{center}/{class}").is_ok());
        assert!(check_template("  ").is_err());
        assert!(check_template("/abs/{yyyy}").is_err());
        assert!(check_template("C:/x/{yyyy}").is_err());
        assert!(check_template("../{yyyy}").is_err());
        assert!(check_template("{year}/{mm}").is_err());
        assert!(check_template("{child/{mm}").is_err());
    }

    #[test]
    fn output_dir_check() {
        let dir = std::env::temp_dir().join(format!("knb-check-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("file");
        fs::write(&file, b"x").unwrap();

        assert!(check_output_dir("p", &dir, true).is_ok());
        assert!(!dir.join(".knbackup_write_test").exists());
        assert!(check_output_dir("p", &dir.join("new"), true).is_ok());
        assert!(check_output_dir("p", &dir.join("typo/new"), true).is_err());
        assert!(check_output_dir("p", &file, true).is_err());
        assert!(check_output_dir("p", Path::new(""), true).is_err());
        assert!(check_output_dir("p", Path::new("output"), true).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn index_finds_and_moves() {
        let dir = std::env::temp_dir().join(format!("knb-index-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let old_dir = dir.join("키즈노트 홍길동/알림장/2024-02");
        fs::create_dir_all(&old_dir).unwrap();
        fs::create_dir_all(dir.join("@eaDir/a.jpg")).unwrap();
        fs::write(dir.join("@eaDir/a.jpg/thumb.jpg"), b"t").unwrap();
        let old = old_dir.join("a.jpg");
        fs::write(&old, b"x").unwrap();
        fs::write(old_dir.join("b.jpg.part"), b"x").unwrap();

        let index = FileIndex::scan(&[dir.clone()]);
        assert_eq!(index.len(), 1);
        let target = dir.join("키즈노트 홍길동/알림장/2024/03/a.jpg");
        let found = index.find(&["a.jpg".to_string(), "none.jpg".to_string()], &target);
        assert_eq!(found, vec![old.clone()]);
        // 새 이름과 예전 이름이 같으면 한 번만 나온다
        assert_eq!(index.find(&["a.jpg".to_string(), "a.jpg".to_string()], &target), vec![old.clone()]);
        assert_eq!(index.base_of(&old), Some(dir.as_path()));

        move_file(&found[0], &target).unwrap();
        assert!(target.is_file() && !old.exists());
        assert!(index.find(&["a.jpg".to_string()], &target).is_empty());

        fs::remove_file(old_dir.join("b.jpg.part")).unwrap();
        remove_empty_dirs(&old_dir, &dir);
        assert!(!old_dir.exists());
        assert!(dir.join("키즈노트 홍길동/알림장").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
