//! ファイルを、選んだエディターで、その行から開く。

use std::{ffi::OsStr, path::Path, process::Command};

use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSFileManager, NSString};

const XCODE: &str = "com.apple.dt.Xcode";
const SUBLIME: &str = "com.sublimetext.4";
const ZED: &str = "dev.zed.Zed";
const CURSOR: &str = "com.todesktop.230313mzl4w4u92";
const ANDROID: &str = "com.google.android.studio";

/// アプリのエディター（ID）。VS Code を元にしたものは、ここに足すだけで開ける。
const APPS: &[&str] = &[
    "com.microsoft.VSCode",
    "com.microsoft.VSCodeInsiders",
    "com.vscodium",
    CURSOR,
    "com.exafunction.windsurf",
    "com.google.antigravity-ide",
    "dev.kiro.desktop",
    "com.trae.app",
    ZED,
    SUBLIME,
    XCODE,
    "com.jetbrains.intellij",
    "com.jetbrains.intellij.ce",
    "com.jetbrains.WebStorm",
    "com.jetbrains.pycharm",
    "com.jetbrains.pycharm.ce",
    "com.jetbrains.PhpStorm",
    "com.jetbrains.goland",
    "com.jetbrains.rubymine",
    "com.jetbrains.CLion",
    "com.jetbrains.rustrover",
    "com.jetbrains.rider",
    ANDROID,
];

/// ターミナルで使うもの（コマンド、名前）。
const COMMANDS: &[(&str, &str)] = &[("vim", "Vim"), ("nvim", "Neovim")];
/// コマンドを探す所。アプリの PATH には、利用者が .zshrc などで足した場所が無いので、よく使われる所だけを見る。`~` はホーム。
const PLACES: &[&str] = &[
    "~/.local/bin",
    "~/.local/share/mise/shims",
    "~/.nix-profile/bin",
    "/opt/homebrew/bin",
    "/usr/local/bin",
    "/opt/local/bin",
    "/usr/bin",
];

fn place(id: &str) -> Option<String> {
    let app = NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&NSString::from_str(id))?;
    Some(app.path()?.to_string())
}

/// この Mac にあるエディター。（設定に書く値、名前）
pub fn all() -> Vec<(String, String)> {
    // 名前は変わることがあるので（Cursor や Windsurf）、ここには書かず、Finder に出るものを聞く
    let name = |path: &str| {
        let name = NSFileManager::defaultManager().displayNameAtPath(&NSString::from_str(path)).to_string();
        name.strip_suffix(".app").map(str::to_owned).unwrap_or(name)
    };
    let apps = APPS.iter().filter_map(|id| Some(((*id).to_owned(), name(&place(id)?))));
    let home = std::env::home_dir().unwrap_or_default();
    let here = |command: &str| {
        PLACES.iter().any(|folder| {
            let folder = folder.strip_prefix("~/").map_or_else(|| folder.into(), |rest| home.join(rest));
            folder.join(command).exists()
        })
    };
    let commands = COMMANDS.iter().filter(|(command, _)| here(command));
    apps.chain(commands.map(|(command, name)| ((*command).to_owned(), (*name).to_owned()))).collect()
}

/// 開く。ターミナルで使うものなら、開かずに、ターミナルで動かすコマンドを返す。`at` は、行と桁（無いことがある）。
pub fn open(editor: &str, path: &Path, at: &[u32]) -> Result<Option<Vec<String>>, String> {
    let path = path.to_str().ok_or("not a text path")?;
    if COMMANDS.iter().any(|(command, _)| *command == editor) {
        return in_terminal(editor, path, at).map(Some);
    }
    let app = APPS.contains(&editor).then(|| place(editor)).flatten().ok_or("not installed")?;
    let (program, args) = how(editor, &app, path, at)?;
    let mut command = Command::new(program);
    // open は、環境変数をアプリに渡す。このアプリのもの（今いるタスクなど）が、エディターの中のターミナルに入らないように、空にする
    command.args(args).env_clear();
    if editor == XCODE {
        command.env("DEVELOPER_DIR", &app);
    }
    let output = command.output().map_err(|e| e.to_string())?;
    if output.status.success() { Ok(None) } else { Err(String::from_utf8_lossy(&output.stderr).trim().into()) }
}

fn in_terminal(editor: &str, path: &str, at: &[u32]) -> Result<Vec<String>, String> {
    // 打つと、改行はそこで実行され、ほかの制御文字も、シェルの操作になる
    if path.chars().any(char::is_control) {
        return Err("control characters in the path".into());
    }
    let line = at.first().map(|line| format!("+call cursor({line}, {})", at.get(1).unwrap_or(&1)));
    Ok([editor.into()].into_iter().chain(line).chain([path.into()]).collect())
}

/// アプリに頼む方法。動かすものと、引数。
fn how(editor: &str, app: &str, path: &str, at: &[u32]) -> Result<(String, Vec<String>), String> {
    const OPEN: &str = "/usr/bin/open";
    let words = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>();
    // https://www.jetbrains.com/help/idea/opening-files-from-command-line.html
    if editor.starts_with("com.jetbrains.") || editor == ANDROID {
        let place = ["--line", "--column"].iter().zip(at).flat_map(|(name, at)| [(*name).to_owned(), at.to_string()]);
        let args = words(&["-n", "-a", app, "--args"]).into_iter().chain(place).chain([path.to_owned()]);
        return Ok((OPEN.into(), args.collect()));
    }
    if editor == XCODE {
        // man xed と man xcode-select。桁は決められない
        let line = at.first().map(|line| ["--line".to_owned(), line.to_string()]);
        return Ok(("/usr/bin/xed".into(), line.into_iter().flatten().chain([path.to_owned()]).collect()));
    }
    // ほかは、a.rs:12:5 の形で渡す。名前に : があると、行の区切りと見分けられないので、行を付けない
    let plain = path.contains(':');
    let place: String = at.iter().filter(|_| !plain).map(|at| format!(":{at}")).collect();
    let whole = format!("{path}{place}");
    match editor {
        // https://www.sublimetext.com/docs/command_line.html
        SUBLIME => Ok((format!("{app}/Contents/SharedSupport/bin/subl"), vec![whole])),
        // 書き方は zed コマンド（https://zed.dev/docs/reference/cli）と同じで、URL で渡す（Zed の open_listener.rs）
        ZED => Ok((OPEN.into(), words(&["-a", app, &format!("zed://file{}", encoded(&whole))]))),
        // 文字としてではなく、作業場所として開き、中に書かれたものが動くことがある
        _ if Path::new(path).extension() == Some(OsStr::new("code-workspace")) => Err("a workspace".into()),
        // VS Code と、それを元にしたもの（https://code.visualstudio.com/docs/configure/command-line）。code コマンドの中身
        // （VS Code の cli.ts）と同じ起動を、直に行う。コマンドを通すと、まだ動いていないとき、利用者の PATH を知らないまま
        // 動き続け、拡張機能が道具を見つけられない。Cursor は、--classic が無いと、エージェントの窓に出ることがある
        _ => {
            let mut args = words(&["-n", "-g", "-a", app, "--args"]);
            args.extend((editor == CURSOR).then(|| "--classic".into()));
            args.extend((!plain).then(|| "--goto".into()));
            args.push(whole);
            Ok((OPEN.into(), args))
        }
    }
}

fn encoded(text: &str) -> String {
    let one = |byte: u8| match byte {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'/' | b':' | b'.' | b'~' | b'-' => char::from(byte).into(),
        byte => format!("%{byte:02X}"),
    };
    text.bytes().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_editor_is_asked_in_its_own_way() {
        let asked = |editor: &str, path: &str, at: &[u32]| {
            how(editor, "/A.app", path, at).map(|(program, args)| format!("{program} {}", args.join("|")))
        };
        let ok = |text: &str| Ok(text.to_owned());
        assert_eq!(
            asked("com.vscodium", "/w/a b.rs", &[12, 5]),
            ok("/usr/bin/open -n|-g|-a|/A.app|--args|--goto|/w/a b.rs:12:5")
        );
        assert_eq!(asked(CURSOR, "/w/a.rs", &[]), ok("/usr/bin/open -n|-g|-a|/A.app|--args|--classic|--goto|/w/a.rs"));
        assert_eq!(asked("com.vscodium", "/w/a:1.rs", &[12]), ok("/usr/bin/open -n|-g|-a|/A.app|--args|/w/a:1.rs"));
        assert!(asked("com.vscodium", "/w/x.code-workspace", &[]).is_err());
        assert_eq!(asked(ZED, "/w/あ b.rs", &[3]), ok("/usr/bin/open -a|/A.app|zed://file/w/%E3%81%82%20b.rs:3"));
        assert_eq!(asked(SUBLIME, "/w/a.rs", &[3, 4]), ok("/A.app/Contents/SharedSupport/bin/subl /w/a.rs:3:4"));
        assert_eq!(asked(XCODE, "/w/a.rs", &[3, 4]), ok("/usr/bin/xed --line|3|/w/a.rs"));
        let jetbrains = "/usr/bin/open -n|-a|/A.app|--args|--line|3|--column|4|/w/a.rs";
        assert_eq!(asked("com.jetbrains.goland", "/w/a.rs", &[3, 4]), ok(jetbrains));
    }

    #[test]
    fn an_editor_for_the_terminal_is_returned_as_words() {
        let words = |at: &[u32]| open("vim", Path::new("/w/it's.md"), at).unwrap().unwrap().join("|");
        assert_eq!(
            [words(&[12, 5]), words(&[12]), words(&[])],
            ["vim|+call cursor(12, 5)|/w/it's.md", "vim|+call cursor(12, 1)|/w/it's.md", "vim|/w/it's.md"]
        );
        assert!(open("vim", Path::new("/w/a\nb"), &[]).is_err());
        assert!(open("no.such.editor", Path::new("/w/a"), &[]).is_err());
        assert!(all().iter().all(|(id, name)| !id.is_empty() && !name.is_empty()));
    }
}
