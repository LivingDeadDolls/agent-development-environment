//! ターミナルへの入力。本文をバイトのまま受け取るため、画面の番号と返答かどうかはヘッダーで渡す。

use std::borrow::Cow;

use tauri::{http::HeaderMap, ipc::InvokeBody};
use terminal::ListenerId;

pub(super) fn decode<'a>(headers: &HeaderMap, body: &'a InvokeBody) -> Option<(ListenerId, Cow<'a, [u8]>, bool)> {
    let listener = headers.get("x-listener")?.to_str().ok()?.parse().ok()?;
    let reply = headers.get("x-reply")?.to_str().ok()?.parse().ok()?;
    let data = match body {
        InvokeBody::Raw(bytes) => Cow::Borrowed(bytes.as_slice()),
        // カスタムプロトコルが使えないと、Tauri は postMessage で数の配列を送る。
        InvokeBody::Json(value) => {
            let bytes = value.as_array()?.iter().map(|v| u8::try_from(v.as_u64()?).ok());
            Cow::Owned(bytes.collect::<Option<Vec<_>>>()?)
        }
    };
    Some((listener, data, reply))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn raw_and_post_message_preserve_all_bytes_and_metadata() {
        let mut headers = HeaderMap::new();
        headers.insert("x-listener", "4294967297".parse().unwrap());
        for reply in [true, false] {
            headers.insert("x-reply", reply.to_string().parse().unwrap());
            for data in [vec![], (0..=255).collect::<Vec<u8>>()] {
                let raw = InvokeBody::Raw(data.clone());
                let expected = (4_294_967_297, Cow::Borrowed(data.as_slice()), reply);
                let decoded = decode(&headers, &raw).unwrap();
                assert!(matches!(decoded.1, Cow::Borrowed(_)));
                assert_eq!(decoded, expected);
                assert_eq!(decode(&headers, &InvokeBody::Json(json!(data))).unwrap(), expected);
            }
        }
    }

    #[test]
    fn rejects_missing_metadata_and_invalid_bytes() {
        let mut headers = HeaderMap::new();
        let raw = InvokeBody::Raw(vec![1]);
        headers.insert("x-reply", "false".parse().unwrap());
        assert!(decode(&headers, &raw).is_none());
        for listener in ["-1", "1.5", "18446744073709551616"] {
            headers.insert("x-listener", listener.parse().unwrap());
            assert!(decode(&headers, &raw).is_none());
        }
        headers.insert("x-listener", "1".parse().unwrap());
        for value in [json!(null), json!({}), json!([1, -1]), json!([256]), json!([1.5]), json!(["1"])] {
            assert!(decode(&headers, &InvokeBody::Json(value)).is_none());
        }
        headers.insert("x-reply", "1".parse().unwrap());
        assert!(decode(&headers, &raw).is_none());
        headers.remove("x-reply");
        assert!(decode(&headers, &raw).is_none());
    }
}
