//! アプリの外とのつなぎ。外からの頼みを受けて、commands.rs の表のことをする。

use std::{
    collections::BTreeMap,
    io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::Arc,
};

use adapter_control_socket::CallError;
use kernel::{Message, TaskId};
use message::Messages;
use serde_json::Value;
use terminal::TerminalId;

use crate::{CLI, Change, Core, commands, phrases, table};

/// 中のターミナルに渡す環境変数。今いるタブの名前。
pub const TAB: &str = "TASK_TAB";
/// 今いるタスクの番号。
pub const TASK: &str = "TASK_ID";
/// アプリの受け口のフォルダ。
pub const SOCKET: &str = "TASK_SOCKET";
/// CLI の場所。スクリプトが、製品名を知らなくても呼べるように。
const COMMAND: &str = "TASK_CLI";
/// 出来事のスクリプトの中にだけある、そこまでに動いたもの。CLI は、そのまま引数の `by` にする（`events::By`）。
pub const BY: &str = "TASK_BY";
/// 分割した先で開くように頼まれたコマンドの中にだけある、分けるタブと側（`3.2 right`）。CLI は、`tab open` の代わりに、そこを分ける。
pub const BESIDE: &str = "TASK_BESIDE";

/// 外からの頼みを受ける所。
pub(crate) struct Control {
    socket: PathBuf,
    /// CLI を置くフォルダ
    bin: PathBuf,
}

impl Control {
    pub fn new(data: &Path) -> Self {
        Self { socket: data.join("control"), bin: data.join("bin") }
    }

    /// CLI の場所。
    pub fn command(&self) -> PathBuf {
        self.bin.join(command_name())
    }

    /// 中のターミナルに足す環境変数。
    pub fn terminal_env(&self, terminal: TerminalId) -> BTreeMap<String, String> {
        let text = |path: &Path| path.display().to_string();
        let mut path = text(&self.bin);
        if let Ok(rest) = std::env::var("PATH") {
            path = format!("{path}:{rest}");
        }
        let values = [
            (TAB, commands::name(terminal)),
            (TASK, terminal.task.0.to_string()),
            (SOCKET, text(&self.socket)),
            (COMMAND, text(&self.command())),
            // 端末の名前。リンク（OSC 8）を使わせる FORCE_HYPERLINK は渡さない（ファイルやパイプへの出力にも、制御文字が混ざる）
            ("TERM_PROGRAM", english(&phrases::app_name())),
            ("PATH", path),
        ];
        values.map(|(name, value)| (name.into(), value)).into()
    }

    /// プラグインのスクリプトに渡す環境変数の全部。`task` と `tab` は、呼んだ所。
    pub fn env(&self, task: Option<TaskId>, tab: Option<TerminalId>) -> BTreeMap<String, String> {
        let mut env = adapter_pty::inherited();
        env.extend(self.terminal_env(tab.unwrap_or(TerminalId { task: TaskId(0), number: 0 })));
        env.remove(TAB).filter(|_| tab.is_some()).map(|tab| env.insert(TAB.into(), tab));
        env.remove(TASK);
        env.extend(task.map(|task| (TASK.into(), task.0.to_string())));
        // shortcut: Finder から開いたアプリの PATH には、Homebrew が無い。.zshrc などで足した場所は入らないので、
        // 要るスクリプトは、タブを開いて中で動かす。困ったら、ログインシェルに PATH を聞く
        if let Some(path) = env.get_mut("PATH") {
            path.push_str(":/opt/homebrew/bin:/usr/local/bin");
        }
        env
    }

    /// CLI を置く。中身は、アプリの実行ファイルを引数付きで呼ぶだけ。
    fn install(&self, program: &Path) -> io::Result<()> {
        let (program, socket) = (quote(&program.to_string_lossy()), quote(&self.socket.to_string_lossy()));
        std::fs::create_dir_all(&self.bin)?;
        // 動いている最中に読まれることがあるので、書き終えてから名前を付け替える
        let new = self.bin.join(".new");
        std::fs::write(&new, format!("#!/bin/sh\n{SOCKET}=${{{SOCKET}:-{socket}}} exec {program} {CLI} \"$@\"\n"))?;
        std::fs::set_permissions(&new, PermissionsExt::from_mode(0o755))?;
        std::fs::rename(&new, self.command())
    }
}

/// CLI の名前。どの言語でも同じ。
pub fn command_name() -> String {
    english(&phrases::command_name())
}

fn english(message: &Message) -> String {
    Messages::new(&table("en")).format(message)
}

impl Core {
    /// 外からの頼みを受け始める。組み立てが終わってから 1 回だけ呼ぶ。`run` は、`Core::run` を呼ぶもの。
    /// `changed` は、変わったものを画面に知らせるもの。
    pub fn serve(
        &self,
        run: impl Fn(&str, Value) -> Result<Value, Message> + Send + Sync + 'static,
        changed: impl Fn(Change) + Send + Sync + 'static,
    ) {
        // データの番を取れていなければ、受け口も、先に開いたアプリのもの
        if self.turn.is_err() {
            return;
        }
        let _ = self.changed.set(Box::new(changed));
        let Control { socket, .. } = &self.control;
        // 置き直せなくても（ディスクがいっぱいなど）、前に置いたものが使えるので、受け始める
        if let Err(e) = self.control.install(&self.program) {
            log::error!("cannot place the command: {e}");
        }
        if let Err(e) = adapter_control_socket::serve(socket, Arc::new(run)) {
            log::error!("cannot take requests from outside: {e}");
        }
    }
}

/// 動いているアプリに、1 つ頼む（CLI から呼ぶ）。アプリが動いていなければ None。`socket` は、環境変数 `SOCKET` の値。
pub fn ask_app(socket: &Path, id: &str, args: Value) -> Option<Result<Value, Message>> {
    Some(adapter_control_socket::call(socket, id, args)?.map_err(|error| match error {
        CallError::Refused(message) => message,
        CallError::InvalidReply => phrases::cli_invalid_reply(),
    }))
}

/// シェルに、1 つの引数として渡せる形。
pub(crate) fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_too_deep_to_read_is_refused_even_if_the_command_would_return_null() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        core.serve(|_, _| Ok(Value::Null), |_| {});
        let ask = |depth| {
            let nested = (0..depth).fold(Value::Null, |value, _| Value::Array(vec![value]));
            ask_app(&data.path().join("control"), "x", serde_json::json!({ "data": nested }))
        };
        assert_eq!(ask(120), Some(Ok(Value::Null)));
        assert_eq!(ask(126), Some(Err(phrases::cli_invalid_reply())));
    }

    #[test]
    fn requests_are_taken_even_when_the_command_cannot_be_placed_again() {
        let data = tempfile::tempdir().unwrap();
        // 書き始められない
        std::fs::create_dir_all(data.path().join("bin/.new")).unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        core.serve(|_, args| Ok(args), |_| {});
        assert_eq!(ask_app(&data.path().join("control"), "x", 1.into()), Some(Ok(1.into())));
    }

    #[test]
    fn the_installed_command_passes_its_arguments_and_the_place_of_the_socket() {
        let root = tempfile::tempdir().unwrap();
        let control = Control::new(&root.path().join("it's here"));
        control.install(Path::new("/bin/echo")).unwrap();
        // 引数を並べて出すだけの、アプリのふり
        let program = root.path().join("a 'b'");
        std::fs::write(&program, format!("#!/bin/sh\nprintf '%s|' \"${SOCKET}\" \"$@\"")).unwrap();
        std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).unwrap();
        control.install(&program).unwrap();
        let tab = TerminalId { task: TaskId(3), number: 7 };
        let env = control.terminal_env(tab);
        assert_eq!((env[TAB].as_str(), env[TASK].as_str()), ("3.7", "3"));
        assert_eq!(env["TERM_PROGRAM"], english(&phrases::app_name()));
        let script = control.env(Some(TaskId(3)), None);
        assert_eq!((script.get(TAB), script[TASK].as_str()), (None, "3"));
        assert_eq!(control.env(None, None).get(TASK), None);
        assert_eq!(control.env(Some(TaskId(3)), Some(tab))[TAB], "3.7");
        assert!(env["PATH"].starts_with(&format!("{}:", control.bin.display())));
        let out = std::process::Command::new(&env[COMMAND]).args(["a b", "c"]).env_remove(SOCKET).output().unwrap();
        assert_eq!(String::from_utf8(out.stdout).unwrap(), format!("{}|{CLI}|a b|c|", control.socket.display()));
    }
}
