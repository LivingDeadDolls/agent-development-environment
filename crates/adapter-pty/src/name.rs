//! 動いているコマンドの、人に見せる名前。

use std::ptr::null_mut;

/// 打ったコマンドの名前。OS の持つ名前は使わない: 実行ファイルの名前なので、リンクをたどった先の
/// 版の番号（`2.1.0`）や、スクリプトを動かすもの（`node`）になる。
pub fn command_name(pid: i32) -> Option<String> {
    arguments(pid).as_deref().and_then(name_in).or_else(|| system_name(pid))
}

/// 引数と環境変数。ほかの利用者のプロセス（sudo など）のものは読めない。
fn arguments(pid: i32) -> Option<Vec<u8>> {
    let mut name = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut read = |to: *mut libc::c_void, size: &mut usize| {
        // SAFETY: `to` は、無いか、`size` バイトまで書ける
        unsafe { libc::sysctl(name.as_mut_ptr(), 3, to, size, null_mut(), 0) == 0 }
    };
    let mut size = 0;
    read(null_mut(), &mut size).then_some(())?;
    let mut bytes = vec![0; size];
    read(bytes.as_mut_ptr().cast(), &mut size).then_some(())?;
    bytes.truncate(size);
    Some(bytes)
}

/// OS の持つ名前（15 文字まで）。ほかの利用者のプロセスのものも読める。
fn system_name(pid: i32) -> Option<String> {
    // libc に無い: PROC_PIDT_SHORTBSDINFO と、struct proc_bsdshortinfo（名前は 16 バイト目から 16 バイト）
    const SHORT_INFO: i32 = 13;
    let mut info = [0u8; 64];
    let size = info.len() as i32;
    // SAFETY: 渡した大きさまでしか書かれない
    let read = unsafe { libc::proc_pidinfo(pid, SHORT_INFO, 0, info.as_mut_ptr().cast(), size) };
    let name = info[16..32].split(|&b| b == 0).next()?;
    (read == size && !name.is_empty()).then(|| String::from_utf8_lossy(name).into_owned())
}

/// 並びは、引数の数・実行ファイルのパス・詰め物の 0・引数・環境変数。区切りは 0。
fn name_in(bytes: &[u8]) -> Option<String> {
    let (count, rest) = bytes.split_first_chunk()?;
    let count = usize::try_from(i32::from_ne_bytes(*count)).ok()?;
    let rest = &rest[rest.iter().position(|&b| b == 0)?..];
    let rest = &rest[rest.iter().position(|&b| b != 0)?..];
    let words: Vec<_> = rest.split(|&b| b == 0).map(String::from_utf8_lossy).collect();
    let (arguments, environment) = words.split_at(count.min(words.len()));
    let last = |path: &str| path.rsplit('/').next().unwrap_or_default().trim_start_matches('-').to_owned();
    // シェルが、動かすもののパスを入れる。それが 2 つ目の引数なら、1 つ目はスクリプトを動かすもの（`node …/pnpm`）
    let launched = environment.iter().find_map(|word| word.strip_prefix("_=")).map(last);
    let script = arguments.get(1).map(|path| last(path)).filter(|script| Some(script) == launched.as_ref());
    let first = arguments.first()?;
    // 自分の引数を「npm run dev」のように書き換えるものがある
    let word = first.split(' ').next().filter(|word| !word.contains('/')).unwrap_or(first);
    Some(script.unwrap_or_else(|| last(word))).filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_what_was_typed() {
        let name = |arguments: &[&str], environment: &str| {
            let words = [&["/real/2.1.0", "", ""], arguments, &["HOME=/h", environment, ""]].concat().join("\0");
            name_in(&[&(arguments.len() as i32).to_ne_bytes(), words.as_bytes()].concat())
        };
        for (arguments, environment, expected) in [
            (&["agent", "--flag"][..], "_=/h/bin/agent", "agent"),
            (&["agent"], "_=/usr/bin/env", "agent"),
            (&["/opt/bin/vim", "/h/run.sh"], "_=/opt/bin/vim", "vim"),
            (&["node", "/opt/bin/pnpm", "dev"], "_=/opt/bin/pnpm", "pnpm"),
            (&["bash", "./run.sh"], "_=/h/./run.sh", "run.sh"),
            (&["npm run dev", "", ""], "_=/opt/bin/npm", "npm"),
            (&["/h/My Tools/tool"], "", "tool"),
            (&["-zsh"], "", "zsh"),
        ] {
            assert_eq!(name(arguments, environment).as_deref(), Some(expected), "{arguments:?}");
        }
        assert_eq!((name_in(b""), name_in(b"\x01\0\0\0/x\0\0")), (None, None));
    }

    #[test]
    fn a_process_of_another_user_has_the_name_the_system_knows() {
        assert_eq!(command_name(1).as_deref(), Some("launchd"));
    }
}
