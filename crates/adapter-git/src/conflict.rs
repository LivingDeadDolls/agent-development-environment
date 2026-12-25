//! ぶつかったファイルの、1 か所ずつ。

use std::fs;

use changes::{Area, ChangeError, Conflict, Point, Take};

use crate::{
    Repository,
    act::Hand,
    flow::{OURS, THEIRS},
    mark,
    status::binary,
};

/// これより大きいファイルは、1 か所ずつには分けない（バイト）。
const LARGE: usize = 8 << 20;

type Line<'a> = &'a [u8];

/// ぶつかったまま残っている 1 か所。
#[derive(Debug, Default, PartialEq)]
struct Block<'a> {
    /// `<<<<<<<` と `>>>>>>>` の行（0 から）
    from: usize,
    to: usize,
    ours: Vec<Line<'a>>,
    /// 分かれる前の行。書いていない設定（`merge.conflictStyle`）なら None
    base: Option<Vec<Line<'a>>>,
    theirs: Vec<Line<'a>>,
}

impl Block<'_> {
    fn same(&self, other: &Block) -> bool {
        (&self.ours, &self.theirs) == (&other.ours, &other.theirs)
    }
}

/// 行。終わりの改行も含む。
fn lines(text: &[u8]) -> Vec<Line<'_>> {
    text.split_inclusive(|byte| *byte == b'\n').collect()
}

/// 中身にも印と同じ形の行があって（見出しの下線の `=======` など）、どこで分かれるか決められなければ None。
fn blocks<'a>(lines: &[Line<'a>]) -> Option<Vec<Block<'a>>> {
    let mut found = vec![];
    // 今いる所。2 つ目は、`=======` を過ぎた
    let mut now: Option<(Block, bool)> = None;
    for (i, line) in lines.iter().enumerate() {
        let is = |mark: &[u8]| {
            line.strip_prefix(mark).is_some_and(|rest| matches!(rest.first(), None | Some(b' ' | b'\r' | b'\n')))
        };
        if is(b"<<<<<<<") {
            if now.is_some() {
                return None;
            }
            now = Some((Block { from: i, ..Block::default() }, false));
            continue;
        }
        let Some((block, past)) = &mut now else { continue };
        if *past && is(b"=======") {
            return None;
        } else if !*past && block.base.is_none() && is(b"|||||||") {
            block.base = Some(vec![]);
        } else if !*past && is(b"=======") {
            *past = true;
        } else if *past && is(b">>>>>>>") {
            block.to = i;
            found.extend(now.take().map(|(block, _)| block));
        } else if *past {
            block.theirs.push(line);
        } else {
            block.base.as_mut().unwrap_or(&mut block.ours).push(line);
        }
    }
    now.is_none().then_some(found)
}

/// 1 か所の、中身の印。
fn mark_of(lines: &[Line], block: &Block) -> String {
    mark(&lines[block.from..=block.to].concat())
}

impl Repository {
    /// ぶつかったファイルの、まだ決めていない所。1 か所ずつは決められないもの（片方が消した、文字のファイルでない、など）なら None。
    pub fn conflicts(&self, path: &str) -> Result<Option<Vec<Conflict>>, ChangeError> {
        let Some(text) = self.clashing(path)? else { return Ok(None) };
        // 分かれる前の行は、ふつうは書いていない。git に合わせ直してもらうと分かる（区切り方が少し違うので、含むものを、前から順に探す）
        let whole = self.merged(path, &["--diff3"]).unwrap_or_default();
        let whole = lines(&whole);
        let known = blocks(&whole).unwrap_or_default();
        let mut next = 0;
        let lines = lines(&text);
        let Some(left) = blocks(&lines) else { return Ok(None) };
        let mut one = |block: Block| {
            let base = block.base.clone().or_else(|| {
                let holds = |outer: &[Line], inner: &[Line]| {
                    inner.is_empty() || outer.windows(inner.len()).any(|part| part == inner)
                };
                let found = |one: &Block| holds(&one.ours, &block.ours) && holds(&one.theirs, &block.theirs);
                next += known[next..].iter().position(found)?;
                known[next].base.clone()
            });
            let shown = |line: &Line| String::from_utf8_lossy(line).trim_end_matches(['\r', '\n']).to_owned();
            Conflict {
                line: block.from as u32 + 1,
                base: base.map(|base| base.iter().map(shown).collect()),
                mark: mark_of(&lines, &block),
            }
        };
        Ok(Some(left.into_iter().map(&mut one).collect()))
    }

    /// 属性で、印を書かない（`-merge`・`merge=binary`）か、印の長さを変えているか。
    fn is_unmarked(&self, path: &str) -> bool {
        let said = self.look.text(&["check-attr", "merge", "conflict-marker-size", "--", path]).unwrap_or_default();
        let is = |line: &str, end: &str| line.ends_with(end);
        let merges = |line: &str| !is(line, ": merge: unset") && !is(line, ": merge: binary");
        let usual = |line: &str| {
            !line.contains(": conflict-marker-size: ")
                || is(line, ": unspecified")
                || is(line, ": conflict-marker-size: 7")
        };
        !said.lines().all(|line| merges(line) && usual(line))
    }

    /// ぶつかったファイルの、今の中身。1 か所ずつは決められないものなら None。
    fn clashing(&self, path: &str) -> Result<Option<Vec<u8>>, ChangeError> {
        let sides = self.sides(path)?;
        let plain = |number| sides.iter().any(|side| side.number == number && side.kind.starts_with("100"));
        let file = self.inside(path)?.symlink_metadata().is_ok_and(|info| info.is_file());
        if !file || !plain(OURS) || !plain(THEIRS) || self.is_unmarked(path) {
            return Ok(None);
        }
        let (text, cut) = self.content(&Point::Work, path, LARGE)?;
        Ok((!cut && !binary(&text)).then_some(text))
    }

    /// ぶつかったファイルの両側を、git に合わせ直してもらったもの。`how` は、ぶつかった所の書き方（`--union` は、両方の行を残す）。
    pub(crate) fn merged(&self, path: &str, how: &[&str]) -> Result<Vec<u8>, ChangeError> {
        let failed = |e: std::io::Error| ChangeError::Failed(e.to_string());
        let folder = tempfile::tempdir().map_err(failed)?;
        let mut names = vec![];
        for (stage, name) in [(2, "ours"), (1, "base"), (3, "theirs")] {
            // 両方が足したものには、元が無い
            let blob = self.look.bytes(&["cat-file", "blob", &format!(":{stage}:{path}")]);
            let blob = if stage == 1 { blob.unwrap_or_default() } else { blob.map_err(ChangeError::Failed)? };
            if binary(&blob) {
                return Err(ChangeError::Binary);
            }
            let at = folder.path().join(name);
            fs::write(&at, blob).map_err(failed)?;
            names.push(at.display().to_string());
        }
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        // 結果は、1 つ目のファイルに入る。ぶつかった所が残ると、失敗として返る（そのときは、何も言わない）
        match self.look.bytes(&[&["merge-file", "-q"], how, &names[..]].concat()) {
            Err(said) if !said.is_empty() => Err(ChangeError::Failed(said)),
            _ => fs::read(names[0]).map_err(failed),
        }
    }
}

impl Hand<'_> {
    /// ぶつかったファイルの 1 か所だけを決める。ほかの所と、ぶつかっているという記録は、そのまま。
    /// `line` と `seen` は、見ていた `Conflict` のもの。ほかの所が変わって、行がずれていてもよい。
    pub(crate) fn settle(&self, path: &str, line: u32, seen: &str, take: Take) -> Result<(), ChangeError> {
        self.pick(Some(&[path.to_owned()]), &[Area::Conflicted])?;
        let text = self.at.clashing(path)?.ok_or(ChangeError::Moved)?;
        let lines = lines(&text);
        let same = blocks(&lines).unwrap_or_default().into_iter().filter(|block| mark_of(&lines, block) == seen);
        let block = same.min_by_key(|block| line.abs_diff(block.from as u32 + 1)).ok_or(ChangeError::Moved)?;
        let chosen = match take {
            Take::Ours => block.ours.concat(),
            Take::Theirs => block.theirs.concat(),
            Take::Both => [block.ours.concat(), block.theirs.concat()].concat(),
            Take::Now => return Err(ChangeError::Moved),
        };
        let settled = [lines[..block.from].concat(), chosen, lines[block.to + 1..].concat()].concat();
        let kept = self.rewrite(path, &settled, Some(&text))?;
        // 手で直しかけていたなら、控えを残す。git が書いたままなら、両側とも git にある
        let fresh = self.at.merged(path, &[]).unwrap_or_default();
        let fresh = self::lines(&fresh);
        if blocks(&fresh).unwrap_or_default().iter().any(|one| one.same(&block)) && self.at.shelved(&kept)? == text {
            self.at.forget(&kept);
        }
        Ok(())
    }

    /// ファイルを `text` に替え、前のものの控えの番号を返す。前のものが、見ていた中身（`seen`）と違えば、元に戻して断る。
    pub(crate) fn rewrite(&self, path: &str, text: &[u8], seen: Option<&[u8]>) -> Result<String, ChangeError> {
        let _held = self.patiently(|| self.at.hold())?;
        let mode = self.at.inside(path)?.metadata().map(|info| info.permissions()).ok();
        let kept = self.at.take(&[path])?;
        let put = || {
            if seen.is_some() && self.at.shelved(&kept).ok().as_deref() != seen {
                return Err(ChangeError::Moved);
            }
            self.at.put(path, |made| {
                fs::write(made, text)?;
                mode.map_or(Ok(()), |mode| fs::set_permissions(made, mode))
            })
        };
        put().inspect_err(|_| self.at.put_back(&kept))?;
        Ok(kept)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_to_settle_is_found_between_the_marks() {
        let text = "a\n<<<<<<< HEAD\n1\n=======\n2\r\n3\n>>>>>>> fix\nb\n<<<<<<<\n||||||| x\nold\n=======\n>>>>>>> fix\r\n======= \n";
        let lines = lines(text.as_bytes());
        let found = blocks(&lines).unwrap();
        let shown = |lines: &[Line]| String::from_utf8(lines.concat()).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].from, found[0].to, &found[0].base), (1, 6, &None));
        assert_eq!((shown(&found[0].ours).as_str(), shown(&found[0].theirs).as_str()), ("1\n", "2\r\n3\n"));
        assert_eq!((found[1].from, shown(found[1].base.as_ref().unwrap())), (8, "old\n".into()));
        assert!(found[1].ours.is_empty() && found[1].theirs.is_empty());
        assert_ne!(mark_of(&lines, &found[0]), mark_of(&lines, &found[1]));
        assert_eq!(blocks(&self::lines(b"<<<<<<<<\n=======\n>>>>>>>x\n")), Some(vec![]));
        // 見出しの下線が、印と同じ形。どこまでがどちらの側か、決められない
        for doubtful in [
            "<<<<<<< HEAD\nLicense\n=======\nMIT\n=======\nAuthors\n=======\nme\n>>>>>>> fix\n",
            "<<<<<<< HEAD\n<<<<<<< 例\n=======\n1\n>>>>>>> fix\n",
            "<<<<<<< HEAD\n1\n",
        ] {
            assert_eq!(blocks(&self::lines(doubtful.as_bytes())), None, "{doubtful}");
        }
    }
}
