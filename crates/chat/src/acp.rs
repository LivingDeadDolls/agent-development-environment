//! ACP（Agent Client Protocol）の v1 で届くものを、会話の形に直す。<https://agentclientprotocol.com/protocol/v1/overview>
//! 公式の crate（agent-client-protocol）は、非同期の実行系と一緒に 40 ほどの crate が入るので使わない。使う項目だけを読み、
//! 知らないものは読み飛ばす（新しい版のエージェントとも話せるように）。エージェントの書いた文字は、信用しない。

use serde_json::{Value, json};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{
    draft::{Attached, Attachment, Body, Command, Takes},
    model::{
        Allow, Can, Choice, Compaction, Content, Cost, Detail, Field, FieldKind, Pick, Place, Progress, Step, Subagent,
        Tool, Usage,
    },
};

/// 話せる版。
pub const VERSION: u64 = 1;
/// `session/set_mode` で変えるもの（`configOptions` を出さない、前からあるエージェント用）の番号。
pub const MODE: &str = "mode";
/// 会話を要約させるコマンドの名前。ACP には専用の頼み方が無く、どのアダプターも、この名前のコマンドで受ける。
pub const COMPACT: &str = "compact";
/// 作業の途中で指示を渡す。ACP の外の形で、`initialize` の `_meta.steering` で名乗ったものだけが受ける。
pub const STEER: &str = "_session/steering";
/// 覚えておく、道具の 1 つの文字の長さの上限（バイト）。超えたら、初めと終わりだけを残す。
const LARGE: usize = 200_000;
/// 覚えておく、画像 1 つの大きさの上限（base64 のバイト数）。
const HEAVY: usize = 20 << 20;

/// `initialize` に渡すもの。`client` は、アプリの名前と版。`suggests` なら、次の指示の候補を受け取ると名乗る
/// （名乗ると、往復ごとに考えてもらうことになるので、使うときだけ）。
pub fn introduction(client: &Value, suggests: bool) -> Value {
    let mut hello = json!({
        "protocolVersion": VERSION,
        "clientInfo": client,
        "clientCapabilities": {
            "elicitation": { "form": {} },
            "session": { "configOptions": { "boolean": {} }, "notices": {}, "cursors": {}, "compaction": {} },
            "subagents": {},
        },
    });
    if suggests {
        hello["clientCapabilities"]["session"]["promptSuggestions"] = json!({});
    }
    hello
}

/// 次の指示の候補（`prompt_suggestions_update`）の、初めの 1 つ。文字だけでないものは、入力欄に出せないので使わない。無ければ空。
pub fn suggestion(update: &Value) -> String {
    let words = |one: &Value| list(&one["prompt"]).map(|block| text(&block["text"])).collect::<Option<Vec<_>>>();
    let found = list(&update["suggestions"]).filter_map(words).map(|parts| parts.join("\n").trim().to_owned());
    found.into_iter().find(|text| !text.is_empty()).unwrap_or_default()
}

/// `initialize` の返事から読む、できること。要約できるかは、後から届くコマンドの一覧（`commands`）で分かる。
pub fn can(hello: &Value) -> Can {
    Can {
        // ACP の外の形。両方のアダプター（Claude と Codex）で同じ
        steer: hello["_meta"]["steering"]["supported"] == true,
        fork: hello["agentCapabilities"]["sessionCapabilities"]["fork"].is_object(),
        compact: false,
    }
}

/// 時刻（RFC 3339）を、UNIX 秒にする。
pub fn time(value: &Value) -> Option<i64> {
    Some(OffsetDateTime::parse(value.as_str()?, &Rfc3339).ok()?.unix_timestamp())
}

/// 会話の中の位置（`cursor_update`）のうち、手元にあるもののすぐ後で、そこから会話を写せるもの。
/// すぐ前を指すものは、もう一度届いた前のやり取りの中のものなので、使わない。
pub fn cursor(update: &Value) -> Option<String> {
    let usable = update["capabilities"]["fork"].is_object() && update["anchor"]["position"] == "after";
    update["cursorId"].as_str().filter(|_| usable).map(str::to_owned)
}

/// 会話の要約の知らせ（`compaction_update`）で、書かれている項目だけを変える。
pub fn update_compaction(update: &Value, compaction: &mut Compaction) {
    if let Some(now) = progress(&update["status"]) {
        compaction.progress = now;
    }
    if update.get("summary").is_some() {
        let parts: Vec<_> = list(&update["summary"]).filter_map(markdown).collect();
        compaction.summary = clipped(parts.join("\n\n"), LARGE);
    }
    if let Some(error) = text(&update["error"]) {
        compaction.error = error;
    }
}

/// 指示として受け取れるもの。`can` は、`initialize` の返事の agentCapabilities。
pub fn takes(can: &Value) -> Takes {
    let can = &can["promptCapabilities"];
    Takes { images: can["image"] == true, texts: can["embeddedContext"] == true }
}

/// ファイルの URI。エージェントは、これを文の中のリンクにしてモデルに見せるので、日本語や空白は、読めるようにそのまま書く。
/// 逃がすのは、別の意味になる文字と、改行などの見えない文字だけ。
pub fn uri(path: &str) -> String {
    let mut uri = String::from("file://");
    for c in path.chars() {
        if matches!(c, '%' | '#' | '?') || c.is_control() {
            uri.extend(c.to_string().bytes().map(|byte| format!("%{byte:02X}")));
        } else {
            uri.push(c);
        }
    }
    uri
}

/// 指示（`session/prompt` の prompt）。`body` は、添付の中身を引く口で、引けないものがあれば None。
/// 文を先頭に置く。エージェントは、先頭の文が / で始まるかで、コマンドを見分ける。
pub fn prompt(
    text: &str,
    attachments: &[Attachment],
    takes: Takes,
    body: impl Fn(u32) -> Option<Body>,
) -> Option<Value> {
    // 分けて渡した文を、指示の後ろにつなげるエージェントがある。コマンドは、それでは動かない
    let apart = takes.texts && !text.starts_with('/');
    // 名前は、文の中のリンクになる。改行があると、続きが利用者の指示に見える
    let link = |name: &str, path: &str| json!({ "type": "resource_link", "name": plain(name).replace(['\n', '\t'], " "), "uri": uri(path) });
    let words = json!({ "type": "text", "text": text });
    let mut blocks = vec![];
    if !text.is_empty() {
        blocks.push(words.clone());
    }
    for Attachment { id, name, kind } in attachments {
        match kind {
            Attached::Image { path, .. } => {
                // 場所も渡す。「この画像を使って」と頼めるように
                blocks.extend(path.as_ref().map(|path| link(name, path)));
                let Body { mime, data, .. } = body(*id)?;
                blocks.push(json!({ "type": "image", "mimeType": mime, "data": data }));
            }
            Attached::File { path, .. } => blocks.push(link(name, path)),
            Attached::Excerpt { uri, note, .. } => {
                let Body { mime, data, .. } = body(*id)?;
                let uri = if uri.is_empty() { format!("excerpt:{name}") } else { uri.clone() };
                blocks.push(if apart {
                    json!({ "type": "resource", "resource": { "uri": uri, "mimeType": mime, "text": data } })
                } else {
                    json!({ "type": "text", "text": format!("\n{uri}\n{}", fenced(&data)) })
                });
                if !note.is_empty() {
                    blocks.push(json!({ "type": "text", "text": format!("{name}: {note}") }));
                }
            }
        }
    }
    // コマンドを、先頭で見分けるエージェントと、最後で見分けるエージェントがある。付けたものがあれば、両方に置く
    if text.starts_with('/') && blocks.len() > 1 {
        blocks.push(words);
    }
    Some(blocks.into())
}

/// `/` で呼べるもの（`available_commands_update`）。空白の入った名前は、打っても呼べないので出さない。
pub fn commands(given: &Value) -> Vec<Command> {
    let command = |one: &Value| {
        let name = text(&one["name"]).filter(|name| !name.is_empty() && !name.contains(char::is_whitespace))?;
        let detail = text(&one["description"]).unwrap_or_default();
        Some(Command { name, detail, hint: text(&one["input"]["hint"]).unwrap_or_default() })
    };
    let mut all: Vec<Command> = vec![];
    for command in list(given).filter_map(command) {
        if all.iter().all(|one| one.name != command.name) {
            all.push(command);
        }
    }
    all
}

/// 利用者に見せる文字。並びを逆にする・見えないなど、中身を偽れる文字と、改行とタブのほかの制御文字は除く。
/// 字をつなぐ U+200C と U+200D は、絵文字などに要るので残す。
pub fn plain(text: &str) -> String {
    let hidden = |c| {
        matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
            || (char::is_control(c) && !matches!(c, '\n' | '\t'))
    };
    text.replace(hidden, "")
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(plain)
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

/// 会話の長さと、ここまでの費用（`usage_update`）。
pub fn usage(update: &Value) -> Option<Usage> {
    let cost = &update["cost"];
    let cost = || Some(Cost { amount: cost["amount"].as_f64()?, currency: text(&cost["currency"])? });
    let size = update["size"].as_u64().filter(|size| *size > 0)?;
    Some(Usage { used: update["used"].as_u64()?, size, cost: cost() })
}

/// 画像の中身（ContentBlock）。中身が無いか、大きすぎれば None。
pub fn image(block: &Value) -> Option<Content> {
    let (from, data) = match block["type"].as_str()? {
        "image" => (block, &block["data"]),
        "resource" => (&block["resource"], &block["resource"]["blob"]),
        _ => return None,
    };
    let (mime, data) = (from["mimeType"].as_str()?, data.as_str()?);
    // そのまま URL の一部になるので、書き方の違うものは受け取らない
    let plain =
        |text: &str, more: &str| text.bytes().all(|b| b.is_ascii_alphanumeric() || more.as_bytes().contains(&b));
    let shown = mime.starts_with("image/") && plain(mime, "/+.-");
    let fits = !data.is_empty() && data.len() <= HEAVY && plain(data, "+/=");
    (shown && fits).then(|| Content::Image { mime: mime.into(), data: data.into() })
}

/// 画像のファイルか。
fn is_picture(uri: &str) -> bool {
    let kind = uri.rsplit_once('.').map(|(_, kind)| kind.to_lowercase());
    kind.is_some_and(|kind| ["png", "jpg", "jpeg", "gif", "webp"].contains(&kind.as_str()))
}

/// 発言の中身（ContentBlock）を、Markdown にする。文字で表せないもの（画像と音声）なら None。
pub fn markdown(block: &Value) -> Option<String> {
    match block["type"].as_str()? {
        "text" => text(&block["text"]),
        "resource_link" => {
            let (uri, name) = (text(&block["uri"])?, text(&block["title"]).or_else(|| text(&block["name"])));
            let mark = if is_picture(&uri) { "!" } else { "" };
            Some(format!("{mark}[{}](<{uri}>)", name.unwrap_or_else(|| uri.clone())))
        }
        "resource" => text(&block["resource"]["text"]).map(|text| fenced(&text)),
        _ => None,
    }
}

/// コードブロックにする。中にある囲みより、長い囲みを使う。
fn fenced(text: &str) -> String {
    let longest = text.lines().map(|line| line.trim_start().chars().take_while(|c| *c == '`').count()).max();
    let fence = "`".repeat(longest.unwrap_or_default().max(2) + 1);
    format!("{fence}\n{text}\n{fence}")
}

/// `most` バイトより長い文字の、真ん中を除く。
pub fn clipped(text: String, most: usize) -> String {
    if text.len() <= most {
        return text;
    }
    let (head, tail) = (text.floor_char_boundary(most / 2), text.ceil_char_boundary(text.len() - most / 2));
    format!("{}\n\n…\n\n{}", &text[..head], &text[tail..])
}

/// 道具に渡したものと、返ってきたもの。中の文字も、利用者に見せる。
fn raw(value: &Value) -> Value {
    let shown = match value {
        Value::String(text) => plain(text).into(),
        Value::Array(all) => all.iter().map(raw).collect(),
        Value::Object(all) => all.iter().map(|(name, one)| (plain(name), raw(one))).collect(),
        other => other.clone(),
    };
    let text = shown.to_string();
    if text.len() <= LARGE { shown } else { clipped(text, LARGE).into() }
}

fn progress(value: &Value) -> Option<Progress> {
    Some(match value.as_str()? {
        "pending" => Progress::Pending,
        "in_progress" => Progress::InProgress,
        "completed" => Progress::Completed,
        "failed" => Progress::Failed,
        "cancelled" => Progress::Cancelled,
        _ => return None,
    })
}

/// ファイルのパス。`folder`（エージェントが作業するフォルダ）の中なら、そこから見た形にする。
fn path(value: &Value, folder: &str) -> Option<String> {
    let path = text(value)?;
    let inside = path.strip_prefix(folder).and_then(|rest| rest.strip_prefix('/')).filter(|rest| !rest.is_empty());
    Some(inside.map_or_else(|| path.clone(), str::to_owned))
}

fn content(value: &Value, folder: &str) -> Option<Content> {
    let kind = value["type"].as_str()?;
    let other = |kind: &str| Content::Other { kind: plain(kind) };
    Some(match kind {
        "content" => match markdown(&value["content"]) {
            Some(text) => Content::Text { text: clipped(text, LARGE) },
            None => image(&value["content"]).or_else(|| Some(other(value["content"]["type"].as_str()?)))?,
        },
        "diff" => {
            let (path, old, new) = (path(&value["path"], folder)?, text(&value["oldText"]), text(&value["newText"])?);
            // 途中を除くと、違う変更に見える
            if old.as_ref().map_or(0, String::len).max(new.len()) > LARGE {
                other(kind)
            } else {
                Content::Diff { path, old, new }
            }
        }
        // 端末の中身は、別に届く（`update_tool`）
        "terminal" => return None,
        kind => other(kind),
    })
}

/// 始まったばかりの道具の呼び出し。`tool_call` に書かれていない項目の値。
pub fn blank_tool() -> Tool {
    Tool { title: String::new(), kind: "other".into(), progress: Progress::Pending, places: vec![] }
}

/// 聞いたばかりのサブエージェント。
pub fn blank_subagent() -> Subagent {
    let text = String::new;
    Subagent { title: text(), detail: text(), model: text(), progress: Progress::Pending, stoppable: false, since: 0 }
}

/// サブエージェントの知らせ（`subagent_update`）で、書かれている項目だけを変える。null は、分からなくなった。
pub fn update_subagent(update: &Value, one: &mut Subagent) {
    let plainly = |name: &str| update.get(name).map(|value| text(value).unwrap_or_default());
    if let Some(title) = plainly("title") {
        one.title = title;
    }
    if let Some(detail) = plainly("description") {
        one.detail = detail;
    }
    if let Some(can) = update.get("capabilities") {
        one.stoppable = can["cancel"].is_object();
    }
    if let Some(state) = update.get("state") {
        one.progress = match (state["state"].as_str(), state["stopReason"].as_str()) {
            (Some("running" | "requires_action"), _) => Progress::InProgress,
            (Some("idle"), None | Some("end_turn")) => Progress::Completed,
            (Some("idle"), Some("cancelled")) => Progress::Cancelled,
            (Some("idle"), Some(_)) => Progress::Failed,
            _ => Progress::Pending,
        };
    }
}

/// 選ばせるもの（`configOptions`）から、使っているモデルの名前。
pub fn model(options: &Value) -> Option<String> {
    let choice = choices(options).into_iter().find(|choice| choice.category == "model")?;
    let name = choice.picks.iter().find(|pick| choice.value == pick.value).map(|pick| pick.name.clone());
    name.or_else(|| choice.value.as_str().map(str::to_owned))
}

/// 道具の呼び出しの知らせ（`tool_call` か `tool_call_update`）で、書かれている項目だけを変える。`folder` は、作業するフォルダ。
pub fn update_tool(update: &Value, folder: &str, tool: &mut Tool, detail: &mut Detail) {
    if let Some(title) = text(&update["title"]) {
        tool.title = title;
    }
    if let Some(kind) = text(&update["kind"]) {
        tool.kind = kind;
    }
    if let Some(now) = progress(&update["status"]) {
        tool.progress = now;
    }
    if update["locations"].is_array() {
        let place = |at: &Value| Some(Place { path: path(&at["path"], folder)?, line: at["line"].as_u64() });
        tool.places = list(&update["locations"]).filter_map(place).collect();
    }
    if update["content"].is_array() {
        detail.content = list(&update["content"]).filter_map(|one| content(one, folder)).collect();
    }
    for (given, kept) in [(&update["rawInput"], &mut detail.input), (&update["rawOutput"], &mut detail.output)] {
        if !given.is_null() {
            *kept = raw(given);
        }
    }
    // コマンドの出力を、書かれるそばから送る、ACP の外の形（Codex のアダプターなど）
    if let Some(more) = text(&update["_meta"]["terminal_output_delta"]["data"]) {
        detail.log = clipped(format!("{}{more}", detail.log), LARGE);
    }
}

/// 作業リスト（`plan`）。
pub fn steps(entries: &Value) -> Vec<Step> {
    let step = |entry: &Value| {
        Some(Step { text: text(&entry["content"])?, progress: progress(&entry["status"]).unwrap_or(Progress::Pending) })
    };
    list(entries).filter_map(step).collect()
}

/// 許可の選択肢。
pub fn allows(options: &Value) -> Vec<Allow> {
    let allow = |option: &Value| {
        Some(Allow {
            id: option["optionId"].as_str()?.into(),
            name: text(&option["name"])?,
            kind: text(&option["kind"])?,
        })
    };
    list(options).filter_map(allow).collect()
}

/// 選ばせるもの（`configOptions`）。知らない種類は出さない（エージェントは、今の値のまま動く）。
pub fn choices(options: &Value) -> Vec<Choice> {
    let choice = |option: &Value| {
        let picks = match option["type"].as_str()? {
            // 見出しでまとめてあれば、中を並べる
            "select" => list(&option["options"])
                .flat_map(|one| one["options"].as_array().map_or(std::slice::from_ref(one), Vec::as_slice))
                .filter_map(|one| pick(one, "value", "name"))
                .collect(),
            "boolean" => vec![],
            _ => return None,
        };
        Some(Choice {
            id: option["id"].as_str()?.into(),
            name: text(&option["name"])?,
            detail: text(&option["description"]).unwrap_or_default(),
            category: text(&option["category"]).unwrap_or_default(),
            value: option["currentValue"].clone(),
            picks,
        })
    };
    list(options).filter_map(choice).collect()
}

/// `configOptions` を出さないエージェントの、動き方（`modes`）。
pub fn mode(modes: &Value) -> Option<Choice> {
    let picks: Vec<_> = list(&modes["availableModes"]).filter_map(|one| pick(one, "id", "name")).collect();
    let value = modes["currentModeId"].as_str()?;
    Some(Choice {
        id: MODE.into(),
        name: String::new(),
        detail: String::new(),
        category: MODE.into(),
        value: value.into(),
        picks,
    })
}

fn pick(one: &Value, value: &str, name: &str) -> Option<Pick> {
    let value = one[value].as_str()?;
    let name = text(&one[name]).unwrap_or_else(|| plain(value));
    Some(Pick { value: value.into(), name, detail: text(&one["description"]).unwrap_or_default() })
}

/// 質問の欄（`requestedSchema`）。出し方の分からないものがあれば None。
pub fn fields(schema: &Value) -> Option<Vec<Field>> {
    let field = |(key, one): (&String, &Value)| {
        // 文字だけの一覧か、題と説明の付いた一覧
        let picks = |from: &Value, titled: &str| -> Vec<Pick> {
            let bare = list(&from["enum"]).filter_map(Value::as_str);
            let bare = bare.map(|value| Pick { value: value.into(), name: plain(value), detail: String::new() });
            bare.chain(list(&from[titled]).filter_map(|one| pick(one, "const", "title"))).collect()
        };
        let (kind, picks) = match one["type"].as_str()? {
            "string" => match picks(one, "oneOf") {
                none if none.is_empty() => (FieldKind::Text, none),
                some => (FieldKind::One, some),
            },
            "number" => (FieldKind::Number, vec![]),
            "integer" => (FieldKind::Integer, vec![]),
            "boolean" => (FieldKind::Switch, vec![]),
            "array" => (FieldKind::Many, picks(&one["items"], "anyOf")),
            _ => return None,
        };
        Some(Field {
            key: key.clone(),
            title: text(&one["title"]).unwrap_or_default(),
            detail: text(&one["description"]).unwrap_or_default(),
            required: list(&schema["required"]).any(|name| name == key),
            kind,
            picks,
            default: one["default"].clone(),
        })
    };
    schema["properties"].as_object()?.iter().map(field).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draft::{Added, Source};

    const ALL: Takes = Takes { images: true, texts: true };

    #[test]
    fn what_an_agent_writes_cannot_hide_or_reverse_what_is_shown() {
        assert_eq!(plain("rm \u{202e}fdp.txt\u{2066}\u{200b} \x1b[2K\r\na\tb"), "rm fdp.txt [2K\na\tb");
        assert_eq!(plain("👩\u{200d}💻"), "👩\u{200d}💻");
        let linked = json!({ "type": "resource_link", "uri": "file:///w/a b.md", "name": "a b.md" });
        assert_eq!(markdown(&linked).unwrap(), "[a b.md](<file:///w/a b.md>)");
        let embedded = json!({ "type": "resource", "resource": { "uri": "x", "text": "```\ncode\n```" } });
        assert_eq!(markdown(&embedded).unwrap(), "````\n```\ncode\n```\n````");
        assert_eq!(markdown(&json!({ "type": "image", "data": "" })), None);
        let seen = json!({ "type": "resource_link", "uri": "/w/shot.PNG", "name": "撮った画面" });
        assert_eq!(markdown(&seen).unwrap(), "![撮った画面](</w/shot.PNG>)");
    }

    #[test]
    fn only_pictures_that_can_be_shown_as_they_are_are_kept() {
        let block = |mime: &str, data: &str| json!({ "type": "image", "mimeType": mime, "data": data });
        let kept = |mime: &str, data: &str| Some(Content::Image { mime: mime.into(), data: data.into() });
        assert_eq!(image(&block("image/png", "aGk=")), kept("image/png", "aGk="));
        let inside =
            json!({ "type": "resource", "resource": { "uri": "x", "mimeType": "image/webp", "blob": "aGk=" } });
        assert_eq!(image(&inside), kept("image/webp", "aGk="));
        let long = "a".repeat(HEAVY + 1);
        for (mime, data) in [
            ("text/html", "aGk="),
            ("image/png\"x", "aGk="),
            ("image/png", ""),
            ("image/png", "a\"b"),
            ("image/png", &long),
        ] {
            assert_eq!(image(&block(mime, data)), None, "{mime}");
        }
        assert_eq!(image(&json!({ "type": "text", "text": "a" })), None);
    }

    #[test]
    fn the_length_of_a_chat_is_read_only_if_it_is_known() {
        let cost = json!({ "amount": 1.25, "currency": "USD" });
        let read = usage(&json!({ "used": 5, "size": 10, "cost": cost })).unwrap();
        assert_eq!((read.used, read.size, read.cost.unwrap().amount), (5, 10, 1.25));
        assert_eq!(usage(&json!({ "used": 5, "size": 10 })).unwrap().cost, None);
        assert_eq!((usage(&json!({ "used": 5, "size": 0 })), usage(&json!({ "used": 5 }))), (None, None));
    }

    #[test]
    fn a_prompt_starts_with_the_words_and_names_every_file() {
        let image = |id, path: Option<&str>| Attachment {
            id,
            name: "a.png".into(),
            kind: Attached::Image { width: 1, height: 1, bytes: 3, path: path.map(str::to_owned) },
        };
        let file = |name: &str, path: &str| Attachment {
            id: 9,
            name: name.into(),
            kind: Attached::File { path: path.into(), folder: false },
        };
        let body = |id| (id < 5).then(|| Body { mime: "image/png".into(), data: format!("d{id}"), small: "".into() });
        let all = [image(1, None), image(2, Some("/w/a.png")), file("資料 1.pdf", "/w/資料 1.pdf")];
        let linked = |name: &str, uri: &str| json!({ "type": "resource_link", "name": name, "uri": uri });
        let pasted = |data: &str| json!({ "type": "image", "mimeType": "image/png", "data": data });
        let expected = json!([
            { "type": "text", "text": "直して" }, pasted("d1"), linked("a.png", "file:///w/a.png"), pasted("d2"),
            linked("資料 1.pdf", "file:///w/資料 1.pdf"),
        ]);
        assert_eq!(prompt("直して", &all, ALL, body), Some(expected));
        // コマンドは、先頭と最後の、どちらで見分けるエージェントにも届く
        let command = json!({ "type": "text", "text": "/review main" });
        assert_eq!(prompt("/review main", &all[..1], ALL, body), Some(json!([command, pasted("d1"), command])));
        assert_eq!(prompt("/review main", &[], ALL, body), Some(json!([command])));
        // 画像だけでも送れる。名前で、文を差し込めない
        assert_eq!(prompt("", &[image(1, None)], ALL, body), Some(json!([pasted("d1")])));
        let odd = file("a\nb\u{202e}#%.txt", "/w/a\nb#%.txt");
        assert_eq!(prompt("", &[odd], ALL, body), Some(json!([linked("a b#%.txt", "file:///w/a%0Ab%23%25.txt")])));
        assert_eq!(prompt("x", &[image(5, None)], ALL, body), None, "中身を引けない");
    }

    #[test]
    fn what_was_quoted_is_kept_apart_from_what_was_asked() {
        let excerpt = |uri: &str, note: &str| {
            let Added { name, kind, .. } = Added::excerpt(
                Source::File,
                "a.rs:3-4",
                uri,
                "let a;
let b;",
                note,
            );
            Attachment { id: 1, name, kind }
        };
        let body = |_| {
            Some(Body {
                mime: "text/plain".into(),
                data: "let a;
let b;"
                    .into(),
                small: "".into(),
            })
        };
        let given = [excerpt("file:///w/a.rs#L3-4", "消して"), excerpt("", "")];
        let told = |text: &str, texts| prompt(text, &given, Takes { images: false, texts }, body).unwrap();
        let resource = |uri: &str| {
            let resource = json!({ "uri": uri, "mimeType": "text/plain", "text": "let a;
let b;" });
            json!({ "type": "resource", "resource": resource })
        };
        let text = |text: &str| json!({ "type": "text", "text": text });
        let place = "file:///w/a.rs#L3-4";
        let apart = [text("直して"), resource(place), text("a.rs:3-4: 消して"), resource("excerpt:a.rs:3-4")];
        assert_eq!(told("直して", true), json!(apart));
        // 分けて受け取れない相手には、囲んで渡す。コマンドのときも（分けると、最後の部品がコマンドでなくなるエージェントがある）
        let fenced = text(&format!(
            "
{place}
```
let a;
let b;
```"
        ));
        assert_eq!(told("直して", false)[1], fenced);
        let command = told("/review", true);
        assert_eq!((&command[1], &command[4]), (&fenced, &text("/review")));
    }

    #[test]
    fn commands_that_cannot_be_typed_are_left_out() {
        let given = json!([
            { "name": "review", "description": "Review\u{202e} changes", "input": { "hint": "branch" } },
            { "name": "$skill", "description": "A skill", "input": null },
            { "name": "two words", "description": "" }, { "name": "" }, { "description": "x" },
            { "name": "review", "description": "Another" },
        ]);
        let command = |name: &str, detail: &str, hint: &str| Command {
            name: name.into(),
            detail: detail.into(),
            hint: hint.into(),
        };
        assert_eq!(commands(&given), [command("review", "Review changes", "branch"), command("$skill", "A skill", "")]);
        assert_eq!(commands(&Value::Null), []);
        let can = json!({ "promptCapabilities": { "image": true, "embeddedContext": false } });
        assert_eq!(takes(&can), Takes { images: true, texts: false });
        assert_eq!(takes(&Value::Null), Takes::default());
    }

    #[test]
    fn a_tool_call_keeps_what_an_update_does_not_mention() {
        let (mut tool, mut detail) = (blank_tool(), Detail::default());
        let start = json!({
            "title": "npm test", "kind": "execute", "rawInput": { "command": "npm test" },
            "locations": [{ "path": "/w/a.ts", "line": 3 }, { "line": 1 }, { "path": "/w2/b.ts" }],
        });
        update_tool(&start, "/w", &mut tool, &mut detail);
        let end = json!({
            "status": "completed", "title": null, "content": [
                { "type": "content", "content": { "type": "text", "text": "ok" } },
                { "type": "diff", "path": "/w/a.ts", "newText": "a" },
                { "type": "content", "content": { "type": "image", "mimeType": "image/png", "data": "eA==" } },
                { "type": "content", "content": { "type": "image", "data": "x" } },
                { "type": "terminal", "terminalId": "1" },
                { "type": "new" },
            ],
        });
        update_tool(&end, "/w", &mut tool, &mut detail);
        assert_eq!(
            (tool.title.as_str(), tool.kind.as_str(), tool.progress),
            ("npm test", "execute", Progress::Completed)
        );
        // フォルダの中のものは、そこから見たパス
        let place = |path: &str, line| Place { path: path.into(), line };
        assert_eq!(tool.places, [place("a.ts", Some(3)), place("/w2/b.ts", None)]);
        assert_eq!(detail.input, json!({ "command": "npm test" }));
        let other = |kind: &str| Content::Other { kind: kind.into() };
        let diff = Content::Diff { path: "a.ts".into(), old: None, new: "a".into() };
        let picture = Content::Image { mime: "image/png".into(), data: "eA==".into() };
        assert_eq!(detail.content, [Content::Text { text: "ok".into() }, diff, picture, other("image"), other("new")]);
    }

    #[test]
    fn the_output_of_a_command_grows_and_nothing_hides_in_what_was_given() {
        let (mut tool, mut detail) = (blank_tool(), Detail::default());
        for data in ["a\n", "b\n"] {
            let update = json!({ "_meta": { "terminal_output_delta": { "data": data, "terminal_id": "1" } } });
            update_tool(&update, "/w", &mut tool, &mut detail);
        }
        let end = json!({ "rawOutput": { "exit_code": 0 }, "rawInput": { "a\u{202e}": ["x\u{200b}", 1] } });
        update_tool(&end, "/w", &mut tool, &mut detail);
        assert_eq!((detail.log.as_str(), detail.output), ("a\nb\n", json!({ "exit_code": 0 })));
        assert_eq!(detail.input, json!({ "a": ["x", 1] }));
    }

    #[test]
    fn a_very_long_output_keeps_its_start_and_end() {
        let (mut tool, mut detail) = (blank_tool(), Detail::default());
        let long = format!("初め{}終わり", "あ".repeat(LARGE));
        let update = json!({
            "rawOutput": long,
            "content": [
                { "type": "content", "content": { "type": "text", "text": long } },
                { "type": "diff", "path": "/w/a", "oldText": "a", "newText": long },
            ],
        });
        update_tool(&update, "/w", &mut tool, &mut detail);
        let [Content::Text { text }, Content::Other { kind }] = &detail.content[..] else { panic!() };
        assert!(text.len() < LARGE + 100 && text.starts_with("初め") && text.ends_with("終わり"));
        assert_eq!(kind, "diff");
        assert!(detail.output.as_str().unwrap().len() < LARGE + 100);
    }

    #[test]
    fn options_are_read_whether_or_not_they_are_grouped() {
        let one = |value: &str| json!({ "value": value, "name": value.to_uppercase(), "description": "d" });
        let options = json!([
            { "id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "b",
              "options": [{ "group": "g", "name": "G", "options": [one("a"), one("b")] }] },
            { "id": "mode", "name": "Mode", "type": "select", "currentValue": "ask", "options": [one("ask")] },
            { "id": "fast", "name": "Fast", "type": "boolean", "currentValue": true },
            { "id": "new", "name": "New", "type": "slider", "currentValue": 1 },
        ]);
        let read = choices(&options);
        let brief: Vec<_> = read.iter().map(|c| (c.id.as_str(), c.value.clone(), c.picks.len())).collect();
        assert_eq!(brief, [("model", json!("b"), 2), ("mode", json!("ask"), 1), ("fast", json!(true), 0)]);
        assert_eq!(read[0].picks[1], Pick { value: "b".into(), name: "B".into(), detail: "d".into() });
        let modes = json!({ "currentModeId": "ask", "availableModes": [{ "id": "ask", "name": "Ask" }] });
        assert_eq!(mode(&modes).unwrap().picks[0].name, "Ask");
        assert_eq!(mode(&Value::Null), None);
    }

    #[test]
    fn a_question_becomes_fields_to_fill_in() {
        let titled = |value: &str| json!({ "const": value, "title": value, "description": "d" });
        let schema = json!({
            "type": "object", "required": ["a"], "properties": {
                "a": { "type": "string", "title": "A", "oneOf": [titled("x"), titled("y")] },
                "b": { "type": "array", "items": { "anyOf": [titled("x")] } },
                "c": { "type": "string", "enum": ["p", "q"], "default": "q" },
                "d": { "type": "string" },
                "e": { "type": "integer" },
                "f": { "type": "boolean" },
            },
        });
        let read = fields(&schema).unwrap();
        let kinds: Vec<_> = read.iter().map(|field| (field.kind, field.picks.len(), field.required)).collect();
        use FieldKind::*;
        let expected = [(One, 2, true), (Many, 1, false), (One, 2, false), (Text, 0, false), (Integer, 0, false)];
        assert_eq!(kinds[..5], expected);
        assert_eq!((read[2].default.as_str(), read[5].kind), (Some("q"), Switch));
        assert_eq!(fields(&json!({ "properties": { "a": { "type": "object" } } })), None);
    }
}
