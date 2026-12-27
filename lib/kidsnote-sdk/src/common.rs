lazy_static::lazy_static! {
    pub static ref STATIC_CLIENT: reqwest::Client = reqwest::Client::new();
}

pub fn get_client() -> &'static STATIC_CLIENT {
    &STATIC_CLIENT
}

// pub fn get_client() -> reqwest::Client {
//     reqwest::Client::new()
// }

/// API 응답 방어용 serde 도우미. 키즈노트 응답은 필드가 빠지거나 null인 경우가 있다.
pub mod serde_util {
    use serde::{de::DeserializeOwned, Deserialize, Deserializer};

    /// null이면 기본값
    pub fn null_default<'de, D, T>(d: D) -> Result<T, D::Error>
    where
        D: Deserializer<'de>,
        T: Default + Deserialize<'de>,
    {
        Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
    }

    /// 배열에서 형식이 맞지 않는 항목은 버리고 경고만 남긴다. null이면 빈 배열
    pub fn vec_skip_invalid<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
    where
        D: Deserializer<'de>,
        T: DeserializeOwned,
    {
        let items = Option::<Vec<serde_json::Value>>::deserialize(d)?.unwrap_or_default();
        Ok(items
            .into_iter()
            .filter_map(|v| match serde_json::from_value::<T>(v) {
                Ok(item) => Some(item),
                Err(err) => {
                    log::warn!("invalid item skipped. {}", err);
                    None
                }
            })
            .collect())
    }

    /// 객체 하나. null이거나 형식이 맞지 않으면 None (경고만 남긴다)
    pub fn opt_lenient<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
    where
        D: Deserializer<'de>,
        T: DeserializeOwned,
    {
        match Option::<serde_json::Value>::deserialize(d)? {
            None | Some(serde_json::Value::Null) => Ok(None),
            Some(v) => match serde_json::from_value::<T>(v) {
                Ok(item) => Ok(Some(item)),
                Err(err) => {
                    log::warn!("invalid item skipped. {}", err);
                    Ok(None)
                }
            },
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use serde::Deserialize;

        #[derive(Debug, Default, Deserialize, PartialEq)]
        #[serde(default)]
        struct Item {
            id: u64,
            #[serde(deserialize_with = "null_default")]
            name: String,
        }

        #[derive(Debug, Default, Deserialize)]
        #[serde(default)]
        struct List {
            #[serde(deserialize_with = "vec_skip_invalid")]
            items: Vec<Item>,
        }

        #[derive(Debug, Default, Deserialize)]
        #[serde(default)]
        struct One {
            #[serde(deserialize_with = "opt_lenient")]
            item: Option<Item>,
        }

        #[test]
        fn opt_lenient_null_and_invalid() {
            assert_eq!(serde_json::from_str::<One>(r#"{"item":{"id":1}}"#).unwrap().item, Some(Item { id: 1, name: "".into() }));
            assert_eq!(serde_json::from_str::<One>(r#"{"item":null}"#).unwrap().item, None);
            assert_eq!(serde_json::from_str::<One>(r#"{"item":"x"}"#).unwrap().item, None);
            assert_eq!(serde_json::from_str::<One>(r#"{}"#).unwrap().item, None);
        }

        #[test]
        fn missing_null_and_invalid() {
            let l: List = serde_json::from_str(r#"{"items":[{"id":1},{"id":2,"name":null},{"id":"x"},{"id":3,"name":"a"}]}"#).unwrap();
            assert_eq!(l.items, vec![
                Item { id: 1, name: "".into() },
                Item { id: 2, name: "".into() },
                Item { id: 3, name: "a".into() },
            ]);
            let l: List = serde_json::from_str(r#"{"items":null}"#).unwrap();
            assert!(l.items.is_empty());
            let l: List = serde_json::from_str(r#"{}"#).unwrap();
            assert!(l.items.is_empty());
        }
    }
}
