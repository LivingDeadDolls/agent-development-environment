//! 動いているアプリに、外からの頼みを届ける。

use std::{
    io::{self, BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::Path,
    sync::Arc,
    thread,
};

use kernel::Message;
use serde::Deserialize;
use serde_json::{Value, json};

/// JSON-RPC の `method` と `params` を受け取る。失敗したら、返した `Message` が `error.data` に入る。
pub type Runner = Arc<dyn Fn(&str, Value) -> Result<Value, Message> + Send + Sync>;

#[derive(Deserialize)]
struct Request {
    #[serde(default)]
    id: Value,
    method: String,
    #[serde(default)]
    params: Value,
}

/// `folder` で受け始める。
pub fn serve(folder: &Path, run: Runner) -> io::Result<()> {
    let listener = unix_socket::listen(folder)?;
    thread::spawn(move || {
        for stream in listener.incoming() {
            let run = run.clone();
            // 切れたのは、頼んだ側が終わっただけ
            thread::spawn(move || stream.and_then(|stream| talk(stream, &run)));
        }
    });
    Ok(())
}

fn talk(mut stream: UnixStream, run: &Runner) -> io::Result<()> {
    for line in BufReader::new(stream.try_clone()?).lines() {
        writeln!(stream, "{}", answer(&line?, run))?;
    }
    Ok(())
}

fn answer(line: &str, run: &Runner) -> Value {
    let Ok(Request { id, method, params }) = serde_json::from_str(line) else {
        return json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "cannot read the request" } });
    };
    match run(&method, params) {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": e.key, "data": e } }),
    }
}

#[derive(Debug, PartialEq)]
pub enum CallError {
    Refused(Message),
    InvalidReply,
}

/// 動いているアプリに、1 つ頼む。アプリが動いていなければ None。
pub fn call(folder: &Path, method: &str, params: Value) -> Option<Result<Value, CallError>> {
    let mut stream = unix_socket::connect(folder).ok()?;
    writeln!(stream, "{}", json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })).ok()?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).ok()?;
    // 返事の前に切れたら、アプリが終わったところ
    (!line.is_empty()).then(|| reply(&line))
}

fn reply(line: &str) -> Result<Value, CallError> {
    let mut answer: Value = serde_json::from_str(line).map_err(|_| CallError::InvalidReply)?;
    // 読めなかった要求への返事など、文言のキーが無い失敗もある。result が null の成功とは区別する
    if answer.get("error").is_some() {
        let data = answer.pointer_mut("/error/data").ok_or(CallError::InvalidReply)?;
        let refused = serde_json::from_value(data.take()).map_err(|_| CallError::InvalidReply)?;
        return Err(CallError::Refused(refused));
    }
    answer.get_mut("result").map(Value::take).ok_or(CallError::InvalidReply)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_reaches_the_running_app_and_its_answer_comes_back() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("control");
        assert_eq!(call(&folder, "a", Value::Null), None);
        let refused = Message { key: "no".into(), args: [("n".into(), kernel::Arg::Number(1))].into() };
        let error = refused.clone();
        serve(&folder, Arc::new(move |name, args| if name == "a" { Ok(args) } else { Err(error.clone()) })).unwrap();
        let args = json!({ "text": "a\nb" });
        assert_eq!(call(&folder, "a", args.clone()), Some(Ok(args)));
        assert_eq!(call(&folder, "a", Value::Null), Some(Ok(Value::Null)));
        assert_eq!(call(&folder, "b", Value::Null), Some(Err(CallError::Refused(refused))));
        // 1 つの接続で、続けて頼める。読めない行があっても切らない
        let mut stream = unix_socket::connect(&folder).unwrap();
        stream.write_all(b"nonsense\n{\"id\":\"x\",\"method\":\"a\",\"params\":[1]}\n").unwrap();
        let lines: Vec<Value> =
            BufReader::new(stream).lines().take(2).map(|l| serde_json::from_str(&l.unwrap()).unwrap()).collect();
        assert_eq!(lines[0]["error"]["code"], -32700);
        assert_eq!(reply(&lines[0].to_string()), Err(CallError::InvalidReply));
        assert_eq!(lines[1], json!({ "jsonrpc": "2.0", "id": "x", "result": [1] }));
    }

    #[test]
    fn missing_or_unreadable_error_data_does_not_mean_success() {
        for line in [
            r#"{"error":{"code":-32700,"message":"bad"}}"#,
            r#"{"error":{"data":null},"result":null}"#,
            r#"{"error":{"data":{"key":3}}}"#,
            "{}",
            "bad",
        ] {
            assert_eq!(reply(line), Err(CallError::InvalidReply), "{line}");
        }
    }
}
