//! ファイルを、タスクのタブに開いて直す。

use std::path::{Path, PathBuf};

use changes::Point;
use files::{Document, Draft, FileError, Format, Locked, viewable};
use kernel::{Arg, Message, TaskId};
use layout::{Content, Layout, Pane};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    Change, Core,
    contents::WITHIN,
    errors::{file_error, store_error},
    panes::FILE,
    phrases,
};

/// 前のコミットの中身の、大きさの上限（バイト）。画面で直せるファイルと同じくらい
const COMMITTED: usize = 10 << 20;

/// ファイルのペインの `data`。画面の側の形は ui/src/domain/document.ts の FileData。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FileData {
    /// 作業フォルダから見たパス。外のファイルなら、絶対パス
    pub path: String,
    /// 見せる行と桁（1 から）。0 なら、決めない
    pub line: u32,
    pub column: u32,
    /// 開くたびに増える。同じ行をもう一度見せるときも、画面が気づけるように
    pub turn: u32,
    /// 仮のタブ。次に開いたファイルと入れ替わる
    pub preview: bool,
    /// 前のコミットから変わった所を見せる
    pub changes: bool,
    /// 選んだ見せ方（画面の側の名前。ui/src/domain/view.ts の Mode）。空なら、種類ごとの初めの見せ方
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mode: String,
    /// 見ていた所（書き方は、見せる画面が決める）
    #[serde(skip_serializing_if = "String::is_empty")]
    pub place: String,
}

/// 見せる行と桁（1 から。0 なら、決めない）と、前のコミットから変わった所を見せるか。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Place {
    pub line: u32,
    pub column: u32,
    pub changes: bool,
}

/// ペインが見せているファイル。ファイルのペインでなければ None。
pub(crate) fn shown(pane: &Pane) -> Option<FileData> {
    (pane.kind == FILE).then(|| serde_json::from_value(pane.data.clone()).ok()).flatten()
}

impl Core {
    /// ファイルを、タスクのタブに開き、そのペインの番号と、変えた後の並びを返す。もう開いていれば、そのタブを使う。
    /// `preview` なら、次に開いたものと入れ替わる、仮のタブにする。`front` でなければ、使っているタブを前に出したままにする。
    pub fn show_file(
        &self,
        task: TaskId,
        path: &str,
        place: Place,
        preview: bool,
        front: bool,
    ) -> Result<(u32, Layout), Message> {
        let path = self.path_in(task, path)?;
        // 直しかけの仮のタブを、入れ替えて失わない（直した途端に仮でなくなるが、知らせが届く前のことがある）
        let edited = self.drafts()?.paths(task).map_err(store_error)?;
        let mut used = 0;
        let layout = self.arrange(task, |l| {
            let before = l.groups.iter().find(|g| Some(g.id) == l.active).map(|g| g.focused);
            let files = l.panes().into_iter().filter_map(|pane| Some((pane.id, shown(pane)?))).collect::<Vec<_>>();
            let same = files.iter().find(|(_, file)| file.path == path);
            let spare = || files.iter().find(|(_, file)| file.preview && !edited.contains(&file.path));
            let kept = same.or_else(|| spare().filter(|_| preview));
            let Place { line, column, changes } = place;
            let turn = kept.map_or(0, |(_, file)| file.turn) + 1;
            // 仮でないタブを、仮に戻さない
            let preview = preview && same.is_none_or(|(_, file)| file.preview);
            let old = same.map(|(_, file)| file.clone()).unwrap_or_default();
            let data = json!(FileData { path: path.clone(), line, column, turn, preview, changes, ..old });
            if let Some((pane, _)) = kept {
                used = *pane;
                l.set_data(used, data);
                l.focus(used);
            } else {
                l.add(Content { kind: FILE.into(), data });
                used = l.panes().iter().map(|pane| pane.id).max().unwrap_or_default();
            }
            if let Some(before) = before.filter(|_| !front) {
                l.focus(before);
            }
        })?;
        // 覚えられなくても、開くのは済んでいる
        let _ = self.recents()?.note(task, &path);
        self.tell(Change::Layout { task });
        Ok((used, layout))
    }

    /// 出力に出てきたファイルを、中で見られるなら、タブに開く。`at` は、パスに付いていた行と桁。
    /// 見られないもの（実行ファイルなど）は false で、既定のアプリに任せる。
    pub(crate) fn open_inside(&self, task: TaskId, path: &Path, at: &[u32]) -> bool {
        let path = path.to_string_lossy();
        let long = || self.long_lines(task, &path, 0, 1).is_ok();
        let known = |document: Document| {
            document.text.is_some() || viewable(&path) || (document.locked == Some(Locked::Large) && long())
        };
        if !self.read_file(task, &path).is_ok_and(known) {
            return false;
        }
        let [line, column] = [0, 1].map(|i| at.get(i).copied().unwrap_or(0));
        self.show_file(task, &path, Place { line, column, ..Place::default() }, false, true).is_ok()
    }

    /// 仮のタブを、残すタブにする。
    pub fn keep_file(&self, task: TaskId, path: &str) -> Result<(), Message> {
        self.arrange(task, |l| {
            for (pane, file) in files_in(l) {
                if file.path == path && file.preview {
                    l.set_data(pane, json!(FileData { preview: false, ..file }));
                }
            }
        })?;
        self.tell(Change::Layout { task });
        Ok(())
    }

    /// 作業フォルダから見たパスにそろえる。外のファイルは、絶対パスのまま。無ければ失敗。
    fn path_in(&self, task: TaskId, path: &str) -> Result<String, Message> {
        if let Some((outer, _, name)) = self.packed(task, path) {
            return Ok(format!("{}{WITHIN}{name}", self.path_in(task, outer)?));
        }
        let root = self.work_folder(task)?;
        let at = root.join(path);
        let missing = |_| file_error(FileError::Missing(path.into()));
        let real = at.canonicalize().map_err(missing)?;
        let shown = |path: &Path| path.to_string_lossy().into_owned();
        // リンクは、リンクの名前のまま見せる（書いてあるとおりに中にあるなら、それを使う）
        if let Ok(inside) = at.strip_prefix(&root)
            && inside.components().all(|part| matches!(part, std::path::Component::Normal(_)))
        {
            return Ok(shown(inside));
        }
        let root: PathBuf = root.canonicalize().unwrap_or(root);
        Ok(real.strip_prefix(&root).map_or_else(|_| shown(&real), shown))
    }

    pub fn read_file(&self, task: TaskId, path: &str) -> Result<Document, Message> {
        if self.packed(task, path).is_some() {
            return self.view_bytes(task, path).map(|bytes| Document::packed(&bytes));
        }
        self.files.read(&self.work_folder(task)?, path).map_err(file_error)
    }

    /// 前のコミットの中身。まだコミットしていないファイルなら、空。
    pub fn committed_text(&self, task: TaskId, path: &str) -> Result<String, Message> {
        let repository = self.repository(task)?;
        let outside = || phrases::error_change_outside(Arg::Text(path.into()));
        let inner = repository.inner(Some(&self.work_folder(task)?), path).ok_or_else(outside)?;
        let Ok(head) = repository.commit("HEAD") else { return Ok(String::new()) };
        let Ok((bytes, cut)) = repository.content(&Point::Tree(head), &inner, COMMITTED) else {
            return Ok(String::new());
        };
        // 画面の側と同じく、改行は \n だけにして比べる
        let text = files::decode(&bytes).filter(|_| !cut).map(|decoded| decoded.text);
        text.ok_or_else(phrases::error_change_text)
    }

    /// 新しい版を返す。`base` は、直し始めたときの版。外で書き換えられていれば、書かずに断る。
    pub fn save_file(
        &self,
        task: TaskId,
        path: &str,
        text: &str,
        format: &Format,
        base: Option<&str>,
    ) -> Result<String, Message> {
        let version = self.files.save(&self.work_folder(task)?, path, text, format, base).map_err(file_error)?;
        // 保存は済んでいる。残っても、次に開いたときに、中身が同じと分かる
        let _ = self.drafts()?.remove(task, path);
        Ok(version)
    }

    /// 保存していない直しのあるファイル。
    pub fn draft_paths(&self, task: TaskId) -> Result<Vec<String>, Message> {
        self.drafts()?.paths(task).map_err(store_error)
    }

    pub fn draft(&self, task: TaskId, path: &str) -> Result<Option<Draft>, Message> {
        self.drafts()?.load(task, path).map_err(store_error)
    }

    /// `draft` が None なら、直しを捨てる。
    pub fn keep_draft(&self, task: TaskId, path: &str, draft: Option<&Draft>) -> Result<(), Message> {
        let drafts = self.drafts()?;
        draft.map_or_else(|| drafts.remove(task, path), |draft| drafts.save(task, draft)).map_err(store_error)
    }

    /// ペインのうち、閉じると直しが失われるもの。同じファイルを、ほかのタブでも見せていれば、失われない。
    /// `dirty` は、画面で直しているもの（書き留められていないことがある）。
    pub fn unsaved(&self, task: TaskId, panes: &[u32], dirty: Vec<String>) -> Result<Vec<String>, Message> {
        let mut drafts = self.draft_paths(task)?;
        let more: Vec<_> = dirty.into_iter().filter(|path| !drafts.contains(path)).collect();
        drafts.extend(more);
        let files = files_in(&self.layout(task)?);
        let lost = |path: &String| {
            let mut shown = files.iter().filter(|(_, file)| file.path == *path).peekable();
            shown.peek().is_some() && shown.all(|(pane, _)| panes.contains(pane))
        };
        Ok(drafts.into_iter().filter(lost).collect())
    }

    /// 動かしたファイル（前のパスと、後のパス）を見せているタブと、保存していない直しも、動かした先のものにする。
    pub(crate) fn follow(&self, task: TaskId, moved: &[(String, String)]) -> Result<(), Message> {
        let new = |path: &str| {
            moved.iter().find_map(|(from, to)| {
                let rest = path.strip_prefix(from.as_str())?;
                (rest.is_empty() || rest.starts_with('/')).then(|| format!("{to}{rest}"))
            })
        };
        let folder = self.work_folder(task)?;
        // 同じフォルダで作業しているタスクが、ほかにもあることがある
        for one in self.board()?.tasks {
            if self.work_folder(one.id)? != folder {
                continue;
            }
            for path in self.draft_paths(one.id)? {
                let Some(to) = new(&path) else { continue };
                if let Some(draft) = self.draft(one.id, &path)? {
                    self.keep_draft(one.id, &to, Some(&Draft { path: to.clone(), ..draft }))?;
                }
                self.keep_draft(one.id, &path, None)?;
            }
            // 読めない並びのタスクは、飛ばす
            let arranged = self.arrange(one.id, |l| {
                for (pane, file) in files_in(l) {
                    if let Some(path) = new(&file.path) {
                        l.set_data(pane, json!(FileData { path, ..file }));
                    }
                }
            });
            if arranged.is_ok() {
                self.tell(Change::Layout { task: one.id });
            }
        }
        Ok(())
    }
}

pub(crate) fn files_in(layout: &Layout) -> Vec<(u32, FileData)> {
    layout.panes().into_iter().filter_map(|pane| Some((pane.id, shown(pane)?))).collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    struct Open {
        _data: tempfile::TempDir,
        core: Core,
        task: TaskId,
        work: PathBuf,
    }

    fn open() -> Open {
        let data = tempfile::tempdir().unwrap();
        let work = data.path().join("work");
        fs::create_dir_all(work.join("src")).unwrap();
        for name in ["a.rs", "b.rs", "src/c.rs"] {
            fs::write(work.join(name), name).unwrap();
        }
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(work.to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        Open { _data: data, core, task, work }
    }

    fn shows(core: &Core, task: TaskId) -> Vec<String> {
        let layout = core.layout(task).unwrap();
        let used = layout.groups.iter().find(|g| Some(g.id) == layout.active).unwrap().focused;
        let text = |pane: &&Pane| {
            let front = if pane.id == used { "*" } else { "" };
            let name = shown(pane).map_or("terminal".into(), |f| f.path + if f.preview { "?" } else { "" });
            format!("{name}{front}")
        };
        layout.panes().iter().map(text).collect()
    }

    #[test]
    fn a_file_uses_the_tab_it_is_already_in_and_a_preview_is_replaced() {
        let Open { _data, core, task, work } = open();
        let show = |path: &str, preview: bool, front: bool| {
            core.show_file(task, path, Place { line: 3, ..Place::default() }, preview, front).unwrap().0
        };
        let a = show("a.rs", true, true);
        assert_eq!(shows(&core, task), ["terminal", "a.rs?*"]);
        assert_eq!(show("b.rs", true, true), a, "仮のタブは、入れ替わる");
        assert_eq!(show("b.rs", false, true), a);
        show("a.rs", true, false);
        assert_eq!(shows(&core, task), ["terminal", "b.rs*", "a.rs?"], "後ろで開く");
        core.keep_file(task, "a.rs").unwrap();
        show(work.join("src/c.rs").to_str().unwrap(), true, true);
        assert_eq!(shows(&core, task), ["terminal", "b.rs", "src/c.rs?*", "a.rs"], "絶対パスでも、中のもの");
        show("a.rs", true, true);
        assert_eq!(shows(&core, task), ["terminal", "b.rs", "src/c.rs?", "a.rs*"], "残したものは、仮に戻さない");
        let turn =
            |pane| shown(core.layout(task).unwrap().panes().iter().find(|p| p.id == pane).unwrap()).unwrap().turn;
        let before = turn(a);
        let seen = json!({ "path": "b.rs", "turn": before, "mode": "view", "place": "page=3" });
        core.set_pane_data(task, a, seen).unwrap();
        show("b.rs", true, true);
        assert_eq!(turn(a), before + 1, "同じ所を、もう一度見せる");
        let layout = core.layout(task).unwrap();
        let data = &layout.panes().into_iter().find(|p| p.id == a).unwrap().data;
        assert_eq!((&data["mode"], &data["place"]), (&json!("view"), &json!("page=3")), "見せ方と、見ていた所は残る");
        assert_eq!(core.show_file(task, "none", Place::default(), true, true).unwrap_err().key, "error-file-missing");
    }

    #[test]
    fn a_file_from_the_output_opens_at_its_line_if_it_can_be_shown() {
        let Open { _data, core, task, work } = open();
        fs::write(work.join("a.bin"), [0; 9]).unwrap();
        fs::write(work.join("a.PNG"), [0; 9]).unwrap();
        fs::write(work.with_file_name("outside.txt"), "x").unwrap();
        assert!(core.open_inside(task, &work.join("src/c.rs"), &[12, 5]));
        assert!(core.open_inside(task, &work.with_file_name("outside.txt"), &[]), "外のものは、見るだけ");
        assert!(core.open_inside(task, &work.join("a.PNG"), &[]), "文字でなくても、見られるもの");
        for name in ["a.bin", "none", "none.png", "src"] {
            assert!(!core.open_inside(task, &work.join(name), &[]), "{name}");
        }
        let layout = core.layout(task).unwrap();
        let shown: Vec<_> =
            files_in(&layout).into_iter().map(|(_, file)| (file.path, file.line, file.column)).collect();
        assert_eq!(shown[0], ("src/c.rs".into(), 12, 5));
        assert!(shown[1].0.ends_with("/outside.txt") && shown.len() == 3);
    }

    #[test]
    fn edits_that_are_not_saved_are_kept_and_follow_the_file() {
        let Open { _data, core, task, work } = open();
        let place = Place::default();
        let (pane, _) = core.show_file(task, "src/c.rs", place, true, true).unwrap();
        let Document { format, version, .. } = core.read_file(task, "src/c.rs").unwrap();
        let format = format.unwrap();
        let draft = Draft { path: "src/c.rs".into(), text: "mine".into(), format: format.clone(), version };
        core.keep_draft(task, "src/c.rs", Some(&draft)).unwrap();
        assert_ne!(core.show_file(task, "a.rs", place, true, true).unwrap().0, pane, "直しかけは、入れ替えない");
        assert_eq!(core.unsaved(task, &[pane], vec!["src/c.rs".into()]).unwrap(), ["src/c.rs"]);
        // 書き留められなかった直しも、画面から渡されれば数える。見せていないものは、数えない
        assert_eq!(core.unsaved(task, &[pane], vec!["b.rs".into()]).unwrap(), ["src/c.rs"]);
        assert_eq!(
            core.run("tab.close", json!({ "tab": format!("{}.{pane}", task.0) })).unwrap_err().key,
            "error-unsaved"
        );
        assert_eq!(core.run("task.remove", json!({ "task": task })).unwrap_err().key, "error-unsaved");

        // まとめて動かす途中で止まっても、動いた分は、タブと直しが付いていく
        fs::create_dir(work.join("to")).unwrap();
        fs::write(work.join("to/b.rs"), "other").unwrap();
        let shifted = core.shift_files(task, &["src".into(), "b.rs".into()], "to");
        assert_eq!(shifted.unwrap_err().key, "error-file-taken");
        assert_eq!(core.draft_paths(task).unwrap(), ["to/src/c.rs"]);
        core.undo_files(task).unwrap();

        core.rename_file(task, "src", "lib").unwrap();
        assert_eq!(shows(&core, task), ["terminal", "lib/c.rs?", "a.rs?*"]);
        assert_eq!(core.draft(task, "lib/c.rs").unwrap().unwrap().text, "mine");
        core.undo_files(task).unwrap();
        assert_eq!(
            (shows(&core, task)[1].as_str(), core.draft_paths(task).unwrap()),
            ("src/c.rs?", vec!["src/c.rs".into()])
        );

        let version = core.save_file(task, "src/c.rs", "mine", &format, Some(&draft.version)).unwrap();
        assert_eq!(
            (core.draft_paths(task).unwrap(), fs::read_to_string(work.join("src/c.rs")).unwrap()),
            (vec![], "mine".into())
        );
        fs::write(work.join("src/c.rs"), "agent").unwrap();
        let refused = core.save_file(task, "src/c.rs", "mine 2", &format, Some(&version)).unwrap_err();
        assert_eq!(refused.key, "error-file-changed");
        // 閉じたら、捨てた直しは残さない
        core.keep_draft(task, "src/c.rs", Some(&draft)).unwrap();
        core.close_pane(task, pane).unwrap();
        assert_eq!(core.draft_paths(task).unwrap(), Vec::<String>::new());
    }
}
