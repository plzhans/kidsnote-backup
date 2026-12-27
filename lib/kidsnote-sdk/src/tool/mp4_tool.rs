//! MP4/MOV에 XMP 태그와 촬영 시각을 넣는다. 파일 전체를 다시 쓰지 않고 제자리에서 고친다.
//! - XMP는 맨 끝 최상위 `uuid` 상자에 둔다 (moov/mdat 위치가 바뀌지 않는다)
//! - mvhd, tkhd, mdhd의 생성 시각이 비어 있을 때(0)만 채운다

use std::{
    fs::{File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};

use chrono::{DateTime, TimeZone, Utc};

use crate::auth::error_types::AuthError;
use crate::tool::xmp_tool::{XmpTags, XmpTool};

const XMP_UUID: [u8; 16] = [
    0xBE, 0x7A, 0xCF, 0xCB, 0x97, 0xA9, 0x42, 0xE8, 0x9C, 0x71, 0x99, 0x94, 0x91, 0xE3, 0xAF, 0xAC,
];
/// 1904-01-01부터 1970-01-01까지 초
const MAC_EPOCH_OFFSET: i64 = 2_082_844_800;

#[derive(Debug, Clone)]
struct BoxInfo {
    offset: u64,
    size: u64,
    header: u64,
    kind: [u8; 4],
    /// 크기 필드가 0 (파일 끝까지)
    open_ended: bool,
}

pub struct Mp4Tool {}

impl Mp4Tool {
    pub fn is_supported(path: &Path) -> bool {
        matches!(
            path.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .as_deref(),
            Some("mp4") | Some("mov") | Some("m4v")
        )
    }

    /// 바뀐 게 있으면 true. 파일 시각은 호출하는 쪽에서 맞춘다.
    pub fn apply_to_file(path: &Path, tags: &XmpTags, created: DateTime<Utc>) -> Result<bool, AuthError> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|e| err(&format!("open error. {}", e)))?;
        let len = file.metadata().map_err(|e| err(&format!("metadata error. {}", e)))?.len();
        let top = read_boxes(&mut file, 0, len)?;
        let moov = top
            .iter()
            .find(|b| &b.kind == b"moov")
            .cloned()
            .ok_or_else(|| err("no moov box"))?;

        let mut changed = fill_creation_times(&mut file, &moov, created)?;
        changed |= write_xmp(&mut file, &top, len, tags)?;
        file.flush().map_err(|e| err(&format!("flush error. {}", e)))?;
        Ok(changed)
    }
}

/// 원본 파일 이름의 촬영 시각 (`20261224185945801+0900_0.mov` 같은 형식). 없으면 None
pub fn time_from_file_name(name: &str) -> Option<DateTime<Utc>> {
    let digits: String = name.chars().take(14).collect();
    if digits.len() < 14 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let rest = &name[14..];
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let offset_secs = if rest.len() >= 5 && (rest.starts_with('+') || rest.starts_with('-')) {
        let sign = if rest.starts_with('-') { -1 } else { 1 };
        let hh: i32 = rest[1..3].parse().ok()?;
        let mm: i32 = rest[3..5].parse().ok()?;
        sign * (hh * 3600 + mm * 60)
    } else {
        9 * 3600
    };
    let offset = chrono::FixedOffset::east_opt(offset_secs)?;
    let naive = chrono::NaiveDateTime::parse_from_str(&digits, "%Y%m%d%H%M%S").ok()?;
    offset.from_local_datetime(&naive).single().map(|d| d.with_timezone(&Utc))
}

fn read_boxes(file: &mut File, start: u64, end: u64) -> Result<Vec<BoxInfo>, AuthError> {
    let mut boxes = Vec::new();
    let mut pos = start;
    while pos + 8 <= end {
        file.seek(SeekFrom::Start(pos)).map_err(io)?;
        let mut head = [0u8; 8];
        file.read_exact(&mut head).map_err(io)?;
        let size32 = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as u64;
        let kind = [head[4], head[5], head[6], head[7]];
        let (size, header, open_ended) = match size32 {
            0 => (end - pos, 8, true),
            1 => {
                let mut big = [0u8; 8];
                file.read_exact(&mut big).map_err(io)?;
                (u64::from_be_bytes(big), 16, false)
            }
            n => (n, 8, false),
        };
        if size < header || pos + size > end {
            return Err(err("invalid box size"));
        }
        boxes.push(BoxInfo { offset: pos, size, header, kind, open_ended });
        pos += size;
    }
    Ok(boxes)
}

fn fill_creation_times(file: &mut File, moov: &BoxInfo, created: DateTime<Utc>) -> Result<bool, AuthError> {
    let secs = created.timestamp() + MAC_EPOCH_OFFSET;
    if secs <= 0 {
        return Ok(false);
    }
    let mut targets = Vec::new();
    for b in read_boxes(file, moov.offset + moov.header, moov.offset + moov.size)? {
        match &b.kind {
            b"mvhd" => targets.push(b),
            b"trak" => {
                for t in read_boxes(file, b.offset + b.header, b.offset + b.size)? {
                    match &t.kind {
                        b"tkhd" => targets.push(t),
                        b"mdia" => {
                            for m in read_boxes(file, t.offset + t.header, t.offset + t.size)? {
                                if &m.kind == b"mdhd" {
                                    targets.push(m);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    let mut changed = false;
    for b in targets {
        let body = b.offset + b.header;
        file.seek(SeekFrom::Start(body)).map_err(io)?;
        let mut version = [0u8; 4];
        file.read_exact(&mut version).map_err(io)?;
        let width = if version[0] == 1 { 8 } else { 4 };
        if b.size < b.header + 4 + 2 * width {
            continue;
        }
        let mut times = vec![0u8; 2 * width as usize];
        file.read_exact(&mut times).map_err(io)?;
        let creation = if width == 8 {
            u64::from_be_bytes(times[0..8].try_into().unwrap())
        } else {
            u32::from_be_bytes(times[0..4].try_into().unwrap()) as u64
        };
        if creation != 0 {
            continue;
        }
        let value: Vec<u8> = if width == 8 {
            (secs as u64).to_be_bytes().to_vec()
        } else if secs <= u32::MAX as i64 {
            (secs as u32).to_be_bytes().to_vec()
        } else {
            continue;
        };
        // 생성 시각과 수정 시각을 같이 채운다
        file.seek(SeekFrom::Start(body + 4)).map_err(io)?;
        file.write_all(&value).map_err(io)?;
        file.write_all(&value).map_err(io)?;
        changed = true;
    }
    Ok(changed)
}

fn write_xmp(file: &mut File, top: &[BoxInfo], len: u64, tags: &XmpTags) -> Result<bool, AuthError> {
    let mut existing: Option<(&BoxInfo, String)> = None;
    for b in top.iter().filter(|b| &b.kind == b"uuid" && b.size >= b.header + 16) {
        file.seek(SeekFrom::Start(b.offset + b.header)).map_err(io)?;
        let mut uuid = [0u8; 16];
        file.read_exact(&mut uuid).map_err(io)?;
        if uuid == XMP_UUID {
            let mut packet = vec![0u8; (b.size - b.header - 16) as usize];
            file.read_exact(&mut packet).map_err(io)?;
            let packet = String::from_utf8(packet).map_err(|_| err("existing xmp is not utf-8"))?;
            existing = Some((b, packet));
            break;
        }
    }

    let packet = match &existing {
        Some((_, old)) => XmpTool::merge_xmp_packet(old, tags)?,
        None => XmpTool::new_xmp_packet(tags),
    };
    if let Some((_, old)) = &existing {
        if *old == packet {
            return Ok(false);
        }
    }

    let mut new_box = Vec::with_capacity(packet.len() + 24);
    new_box.extend_from_slice(&((packet.len() + 24) as u32).to_be_bytes());
    new_box.extend_from_slice(b"uuid");
    new_box.extend_from_slice(&XMP_UUID);
    new_box.extend_from_slice(packet.as_bytes());

    let last = top.last().ok_or_else(|| err("empty file"))?;
    let write_at = match &existing {
        // 맨 끝에 있던 우리 상자는 잘라 내고 다시 붙인다
        Some((b, _)) if b.offset == last.offset => b.offset,
        // 중간에 있던 XMP는 free로 바꾸고 끝에 새로 붙인다 (크기가 같아서 다른 위치는 그대로)
        Some((b, _)) => {
            file.seek(SeekFrom::Start(b.offset + if b.header == 16 { 12 } else { 4 })).map_err(io)?;
            file.write_all(b"free").map_err(io)?;
            len
        }
        None => len,
    };
    if last.open_ended && write_at == len {
        // 크기 0(파일 끝까지)인 마지막 상자는 크기를 적어 둬야 뒤에 붙일 수 있다
        if last.size > u32::MAX as u64 {
            return Err(err("last box too large to close"));
        }
        file.seek(SeekFrom::Start(last.offset)).map_err(io)?;
        file.write_all(&(last.size as u32).to_be_bytes()).map_err(io)?;
    }
    file.set_len(write_at).map_err(io)?;
    file.seek(SeekFrom::Start(write_at)).map_err(io)?;
    file.write_all(&new_box).map_err(io)?;
    Ok(true)
}

fn io(e: std::io::Error) -> AuthError {
    err(&format!("io error. {}", e))
}

fn err(msg: &str) -> AuthError {
    AuthError::GeneralErrorStr(format!("mp4: {}", msg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(kind);
        v.extend_from_slice(body);
        v
    }

    fn full_v0(kind: &[u8; 4], creation: u32, rest: usize) -> Vec<u8> {
        let mut body = vec![0, 0, 0, 0];
        body.extend_from_slice(&creation.to_be_bytes());
        body.extend_from_slice(&creation.to_be_bytes());
        body.extend(std::iter::repeat(7u8).take(rest));
        bx(kind, &body)
    }

    fn sample(mvhd_creation: u32) -> Vec<u8> {
        let mdia = bx(b"mdia", &full_v0(b"mdhd", 0, 12));
        let trak = bx(b"trak", &[full_v0(b"tkhd", 0, 60), mdia].concat());
        let moov = bx(b"moov", &[full_v0(b"mvhd", mvhd_creation, 80), trak].concat());
        [bx(b"ftyp", b"isom\0\0\0\0"), moov, bx(b"mdat", &[1, 2, 3, 4, 5])].concat()
    }

    fn tags(k: &str) -> XmpTags {
        XmpTags { keywords: vec!["키즈노트".into(), k.into()], description: Some("설명".into()) }
    }

    fn tmp(name: &str, data: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("knb-mp4-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        fs::write(&p, data).unwrap();
        p
    }

    fn created() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 24, 9, 59, 45).unwrap()
    }

    #[test]
    fn tags_and_times() {
        let original = sample(0);
        let p = tmp("a.mp4", &original);
        assert!(Mp4Tool::apply_to_file(&p, &tags("해바라기반"), created()).unwrap());
        let data = fs::read(&p).unwrap();
        // 원래 상자 크기와 mdat 내용은 그대로, 끝에 XMP가 붙는다
        assert_eq!(data.len() > original.len(), true);
        assert_eq!(&data[original.len() - 13..original.len()], &original[original.len() - 13..]);
        let text = String::from_utf8_lossy(&data[original.len()..]);
        assert!(text.contains("<rdf:li>해바라기반</rdf:li>"));
        // mvhd 생성 시각이 채워졌다
        let secs = (created().timestamp() + MAC_EPOCH_OFFSET) as u32;
        let mvhd_at = 16 + 8 + 8 + 4;
        assert_eq!(&data[mvhd_at..mvhd_at + 4], &secs.to_be_bytes());
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn idempotent_and_retag_replaces() {
        let p = tmp("b.mov", &sample(0));
        assert!(Mp4Tool::apply_to_file(&p, &tags("해바라기반"), created()).unwrap());
        let once = fs::read(&p).unwrap();
        assert!(!Mp4Tool::apply_to_file(&p, &tags("해바라기반"), created()).unwrap());
        assert_eq!(fs::read(&p).unwrap(), once);
        assert!(Mp4Tool::apply_to_file(&p, &tags("달님반"), created()).unwrap());
        let twice = fs::read(&p).unwrap();
        let text = String::from_utf8_lossy(&twice);
        assert!(text.contains("달님반") && !text.contains("해바라기반"));
        assert_eq!(text.matches("knb:begin").count(), 1);
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn keeps_existing_creation_time() {
        let p = tmp("c.mp4", &sample(1234));
        Mp4Tool::apply_to_file(&p, &tags("x"), created()).unwrap();
        let data = fs::read(&p).unwrap();
        let mvhd_at = 16 + 8 + 8 + 4;
        assert_eq!(&data[mvhd_at..mvhd_at + 4], &1234u32.to_be_bytes());
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn rejects_non_mp4() {
        let p = tmp("d.mp4", b"not a video at all");
        assert!(Mp4Tool::apply_to_file(&p, &tags("x"), created()).is_err());
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn file_name_time() {
        assert_eq!(
            time_from_file_name("20261224185945801+0900_0.mov"),
            Some(Utc.with_ymd_and_hms(2026, 12, 24, 9, 59, 45).unwrap())
        );
        assert_eq!(
            time_from_file_name("20261224185945.mp4"),
            Some(Utc.with_ymd_and_hms(2026, 12, 24, 9, 59, 45).unwrap())
        );
        assert_eq!(time_from_file_name("img.mov"), None);
        assert_eq!(time_from_file_name("20261399999999.mov"), None);
    }
}
