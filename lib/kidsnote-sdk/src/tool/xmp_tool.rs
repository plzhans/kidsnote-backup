//! JPEG에 XMP 태그(키워드, 설명)를 넣는다. 기존 EXIF와 XMP는 유지하고 knb 블록만 바꿔 끼운다.

use std::{fs, path::Path};

use filetime::FileTime;

use crate::auth::error_types::AuthError;

const XMP_NS_HEADER: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const BLOCK_BEGIN: &str = "<!--knb:begin-->";
const BLOCK_END: &str = "<!--knb:end-->";
const MAX_SEGMENT_PAYLOAD: usize = 0xFFFF - 2;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XmpTags {
    pub keywords: Vec<String>,
    pub description: Option<String>,
}

pub struct XmpTool {}

impl XmpTool {
    pub fn is_supported(path: &Path) -> bool {
        matches!(
            path.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .as_deref(),
            Some("jpg") | Some("jpeg")
        )
    }

    pub fn apply(jpeg: &[u8], tags: &XmpTags) -> Result<Vec<u8>, AuthError> {
        if jpeg.len() < 4 || jpeg[0] != 0xFF || jpeg[1] != 0xD8 {
            return Err(err("not a jpeg"));
        }

        let mut pos = 2;
        let mut xmp_seg: Option<(usize, usize)> = None;
        let mut insert_at = 2; // APP0/APP1(EXIF) 뒤
        let mut leading = true;
        loop {
            if pos + 4 > jpeg.len() {
                return Err(err("unexpected end of jpeg"));
            }
            if jpeg[pos] != 0xFF {
                return Err(err("invalid jpeg marker"));
            }
            let marker = jpeg[pos + 1];
            if marker == 0xFF {
                pos += 1;
                continue;
            }
            if marker == 0xDA || marker == 0xD9 {
                break;
            }
            if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
                pos += 2;
                continue;
            }
            let len = u16::from_be_bytes([jpeg[pos + 2], jpeg[pos + 3]]) as usize;
            if len < 2 || pos + 2 + len > jpeg.len() {
                return Err(err("invalid jpeg segment length"));
            }
            let seg_end = pos + 2 + len;
            let payload = &jpeg[pos + 4..seg_end];
            if marker == 0xE1 && payload.starts_with(XMP_NS_HEADER) && xmp_seg.is_none() {
                xmp_seg = Some((pos, seg_end));
            }
            if leading && (marker == 0xE0 || marker == 0xE1) {
                insert_at = seg_end;
            } else {
                leading = false;
            }
            pos = seg_end;
        }

        let block = Self::build_block(tags);
        let (packet, start, end) = match xmp_seg {
            Some((s, e)) => {
                let old = &jpeg[s + 4 + XMP_NS_HEADER.len()..e];
                let old = std::str::from_utf8(old).map_err(|_| err("existing xmp is not utf-8"))?;
                (Self::merge_packet(old, &block)?, s, e)
            }
            None => (Self::new_packet(&block), insert_at, insert_at),
        };

        let payload_len = XMP_NS_HEADER.len() + packet.len();
        if payload_len > MAX_SEGMENT_PAYLOAD {
            return Err(err("xmp too large"));
        }
        let mut out = Vec::with_capacity(jpeg.len() + payload_len + 4);
        out.extend_from_slice(&jpeg[..start]);
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&((payload_len + 2) as u16).to_be_bytes());
        out.extend_from_slice(XMP_NS_HEADER);
        out.extend_from_slice(packet.as_bytes());
        out.extend_from_slice(&jpeg[end..]);
        Ok(out)
    }

    /// 바뀐 게 있으면 true. 임시 파일에 쓴 뒤 이름을 바꾼다.
    pub fn apply_to_file(path: &Path, tags: &XmpTags) -> Result<bool, AuthError> {
        let original = fs::read(path).map_err(|e| err(&format!("read error. {}", e)))?;
        let updated = Self::apply(&original, tags)?;
        if updated == original {
            return Ok(false);
        }
        let meta = fs::metadata(path).map_err(|e| err(&format!("metadata error. {}", e)))?;
        let mtime = FileTime::from_last_modification_time(&meta);
        let part = part_path(path);
        fs::write(&part, &updated).map_err(|e| err(&format!("write error. {}", e)))?;
        let _ = filetime::set_file_times(&part, mtime, mtime);
        fs::rename(&part, path).map_err(|e| err(&format!("rename error. {}", e)))?;
        Ok(true)
    }

    /// 새 XMP 패킷 (동영상 등 다른 형식용)
    pub fn new_xmp_packet(tags: &XmpTags) -> String {
        Self::new_packet(&Self::build_block(tags))
    }

    /// 기존 XMP 패킷에서 knb 블록만 바꾼다
    pub fn merge_xmp_packet(old: &str, tags: &XmpTags) -> Result<String, AuthError> {
        Self::merge_packet(old, &Self::build_block(tags))
    }

    fn build_block(tags: &XmpTags) -> String {
        let mut s = String::new();
        s.push_str(BLOCK_BEGIN);
        s.push_str("<rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">");
        let mut seen = Vec::new();
        let keywords: Vec<&String> = tags
            .keywords
            .iter()
            .filter(|k| !k.trim().is_empty())
            .filter(|k| {
                if seen.contains(k) {
                    false
                } else {
                    seen.push(*k);
                    true
                }
            })
            .collect();
        if !keywords.is_empty() {
            s.push_str("<dc:subject><rdf:Bag>");
            for k in keywords {
                s.push_str("<rdf:li>");
                s.push_str(&escape(k.trim()));
                s.push_str("</rdf:li>");
            }
            s.push_str("</rdf:Bag></dc:subject>");
        }
        if let Some(desc) = tags.description.as_ref().filter(|d| !d.trim().is_empty()) {
            s.push_str("<dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">");
            s.push_str(&escape(desc.trim()));
            s.push_str("</rdf:li></rdf:Alt></dc:description>");
        }
        s.push_str("</rdf:Description>");
        s.push_str(BLOCK_END);
        s
    }

    fn new_packet(block: &str) -> String {
        format!(
            "<?xpacket begin=\"\u{FEFF}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">{}</rdf:RDF>\
</x:xmpmeta><?xpacket end=\"w\"?>",
            block
        )
    }

    fn merge_packet(old: &str, block: &str) -> Result<String, AuthError> {
        let mut base = old.to_string();
        if let (Some(b), Some(e)) = (base.find(BLOCK_BEGIN), base.find(BLOCK_END)) {
            if b < e {
                base.replace_range(b..e + BLOCK_END.len(), "");
            }
        }
        let close = base.rfind("</rdf:RDF>").ok_or_else(|| err("existing xmp has no rdf:RDF"))?;
        base.insert_str(close, block);
        Ok(base)
    }
}

pub fn part_path(path: &Path) -> std::path::PathBuf {
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".part");
    path.with_file_name(name)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn err(msg: &str) -> AuthError {
    AuthError::GeneralErrorStr(format!("xmp: {}", msg))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(marker: u8, payload: &[u8]) -> Vec<u8> {
        let mut v = vec![0xFF, marker];
        v.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
        v.extend_from_slice(payload);
        v
    }

    fn sample_jpeg(extra_xmp: Option<&str>) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let head = [vec![0xFF, 0xD8], seg(0xE0, b"JFIF\0\x01\x01"), seg(0xE1, b"Exif\0\0MM\0*GPSLatitude=37.5")].concat();
        let mut xmp = Vec::new();
        if let Some(x) = extra_xmp {
            xmp = seg(0xE1, &[XMP_NS_HEADER, x.as_bytes()].concat());
        }
        let tail = [seg(0xE2, b"MPF\0data"), seg(0xDB, &[0u8; 8]), vec![0xFF, 0xDA, 0x00, 0x02, 0x12, 0x34, 0xFF, 0x00, 0x56, 0xFF, 0xD9]].concat();
        ([head.clone(), xmp, tail.clone()].concat(), head, tail)
    }

    fn tags() -> XmpTags {
        XmpTags {
            keywords: vec!["키즈노트".into(), "홍길동".into(), "해바라기반".into(), "홍길동".into(), "".into()],
            description: Some("2026년 12월 4일 알림장 · A&B <반>".into()),
        }
    }

    #[test]
    fn insert_keeps_other_segments_byte_identical() {
        let (jpeg, head, tail) = sample_jpeg(None);
        let out = XmpTool::apply(&jpeg, &tags()).unwrap();
        assert!(out.starts_with(&head), "EXIF 등 앞부분이 그대로여야 한다");
        assert!(out.ends_with(&tail), "MPF, 영상 데이터가 그대로여야 한다");
        let mid = std::str::from_utf8(&out[head.len() + 4 + XMP_NS_HEADER.len()..out.len() - tail.len()]).unwrap();
        assert_eq!(&out[head.len()..head.len() + 2], &[0xFF, 0xE1]);
        assert!(mid.contains("<rdf:li>키즈노트</rdf:li><rdf:li>홍길동</rdf:li><rdf:li>해바라기반</rdf:li></rdf:Bag>"), "중복, 빈 값 제거: {}", mid);
        assert!(mid.contains("A&amp;B &lt;반&gt;"));
    }

    #[test]
    fn idempotent() {
        let (jpeg, _, _) = sample_jpeg(None);
        let once = XmpTool::apply(&jpeg, &tags()).unwrap();
        let twice = XmpTool::apply(&once, &tags()).unwrap();
        assert_eq!(once, twice);
    }

    #[test]
    fn retag_replaces_only_our_block() {
        let (jpeg, _, _) = sample_jpeg(None);
        let once = XmpTool::apply(&jpeg, &tags()).unwrap();
        let other = XmpTags { keywords: vec!["새태그".into()], description: None };
        let s = String::from_utf8_lossy(&XmpTool::apply(&once, &other).unwrap()).to_string();
        assert!(s.contains("새태그") && !s.contains("해바라기반"));
        assert_eq!(s.matches(BLOCK_BEGIN).count(), 1);
    }

    #[test]
    fn merges_into_existing_xmp() {
        let existing = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\" xmlns:apple=\"x\" apple:HDR=\"1\"/></rdf:RDF></x:xmpmeta>";
        let (jpeg, head, tail) = sample_jpeg(Some(existing));
        let out = XmpTool::apply(&jpeg, &tags()).unwrap();
        assert!(out.starts_with(&head) && out.ends_with(&tail));
        let s = String::from_utf8_lossy(&out).to_string();
        assert!(s.contains("apple:HDR=\"1\""), "기존 XMP 내용 유지");
        assert!(s.contains("<rdf:li>해바라기반</rdf:li>"));
        assert_eq!(String::from_utf8_lossy(&out).matches("http://ns.adobe.com/xap/1.0/").count(), 1, "XMP 세그먼트는 하나");
    }

    #[test]
    fn rejects_non_jpeg() {
        assert!(XmpTool::apply(b"\x89PNG....", &tags()).is_err());
    }
}
