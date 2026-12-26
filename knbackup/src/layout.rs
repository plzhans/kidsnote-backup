use std::{
    fs,
    path::{Path, PathBuf},
};

use chrono::{DateTime, FixedOffset, Utc};

pub fn kst(date: &DateTime<Utc>) -> DateTime<FixedOffset> {
    date.with_timezone(&FixedOffset::east_opt(9 * 3600).unwrap())
}

pub struct PathVars<'a> {
    pub child: &'a str,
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
    for part in template.split(['/', '\\']) {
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

pub fn file_stem(date: &DateTime<FixedOffset>, child: &str, kind: &str, id: u64) -> String {
    format!("{}_{}_{}_{}", date.format("%Y%m%d"), clean(child), clean(kind), id)
}

/// 0.0.5까지 쓰던 위치: 키즈노트 {child}/{type}/{YYYY-MM}, 날짜는 UTC
pub fn legacy_dir(base: &Path, child: &str, kind: &str, date: &DateTime<Utc>) -> PathBuf {
    base.join(format!("키즈노트 {}", child))
        .join(kind)
        .join(date.format("%Y-%m").to_string())
}

pub fn legacy_stem(date: &DateTime<Utc>, child: &str, kind: &str, id: u64) -> String {
    format!("{}_{}_{}_{}", date.format("%Y%m%d"), child, kind, id)
}

/// 새 위치에 파일이 없고 예전 위치에 있으면 옮긴다
pub fn adopt_legacy(target: &Path, candidates: &[PathBuf]) -> Option<PathBuf> {
    if target.exists() {
        return None;
    }
    for old in candidates {
        if old.as_path() == target || !old.is_file() {
            continue;
        }
        if let Some(parent) = target.parent() {
            if let Err(err) = fs::create_dir_all(parent) {
                log::error!(target: "layout", "dir create fail. path={} {}", parent.display(), err);
                return None;
            }
        }
        match fs::rename(old, target) {
            Ok(()) => return Some(old.clone()),
            Err(err) => {
                log::warn!(target: "layout", "move fail. {} -> {} {}", old.display(), target.display(), err);
            }
        }
    }
    None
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
    fn render_uses_kst() {
        // UTC 2024-02-29 20:00 = KST 2024-03-01 05:00
        let date = Utc.with_ymd_and_hms(2024, 2, 29, 20, 0, 0).unwrap();
        let local = kst(&date);
        let v = PathVars { child: "홍길동", kind: "알림장", center: "", class: "해바라기반", date: local };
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
        let v = PathVars { child: "홍/길동", kind: "알림장", center: "", class: "..", date };
        assert_eq!(
            render_dir("{center}/../{class}/{child}/{yyyy}-{mm}-{dd}", &v),
            PathBuf::from("홍_길동/2024-05-01")
        );
    }

    #[test]
    fn adopt_moves_once() {
        let dir = std::env::temp_dir().join(format!("knb-layout-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let old_dir = dir.join("키즈노트 홍길동/알림장/2024-02");
        fs::create_dir_all(&old_dir).unwrap();
        let old = old_dir.join("a.jpg");
        fs::write(&old, b"x").unwrap();
        let target = dir.join("키즈노트 홍길동/알림장/2024/03/b.jpg");

        assert_eq!(adopt_legacy(&target, &[old.clone()]), Some(old.clone()));
        assert!(target.is_file() && !old.exists());
        assert_eq!(adopt_legacy(&target, &[old.clone()]), None);

        remove_empty_dirs(&old_dir, &dir);
        assert!(!old_dir.exists());
        assert!(dir.join("키즈노트 홍길동/알림장").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
