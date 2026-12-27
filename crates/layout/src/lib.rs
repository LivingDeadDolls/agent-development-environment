//! タスクごとの、タブと分割の並びと、右のサイドパネル。

mod model;
mod panel;
mod saved;

pub use model::{Content, Direction, Group, Layout, Node, Pane, Side, Split};
pub use panel::Panel;

use std::{collections::BTreeMap, sync::Mutex};

use kernel::{StoreError, TaskId};

/// 並びの保存先。
pub trait LayoutRepository: Send + Sync {
    /// まだ保存していなければ None。
    fn load(&self, task: TaskId) -> Result<Option<Layout>, StoreError>;
    /// もう無いタスクなら、何もしない。
    fn save(&self, task: TaskId, layout: &Layout) -> Result<(), StoreError>;
    /// まだ保存していないか、読めなければ None（失って困るものは無い）。
    fn load_panel(&self) -> Result<Option<Panel>, StoreError>;
    fn save_panel(&self, panel: &Panel) -> Result<(), StoreError>;
}

pub struct Layouts {
    repository: Box<dyn LayoutRepository>,
    /// 初めて開いたタスクに置くペインの種類
    first: &'static str,
    /// 前に出したが、まだ保存できていないペイン（ディスクがいっぱいなど）。
    /// 読んでから保存するまでの間に、ほかの変更が割り込まないようにもする
    unsaved: Mutex<BTreeMap<TaskId, u32>>,
}

impl Layouts {
    pub fn new(repository: Box<dyn LayoutRepository>, first: &'static str) -> Self {
        Self { repository, first, unsaved: Mutex::default() }
    }

    pub fn get(&self, task: TaskId) -> Result<Layout, StoreError> {
        self.change(task, |_| {})
    }

    /// 並びを変えて保存し、変えた後の並びを返す。
    pub fn change(&self, task: TaskId, act: impl FnOnce(&mut Layout)) -> Result<Layout, StoreError> {
        self.apply(task, None, act)
    }

    /// 全部をそのまま閉じられるときだけ、指定の順で閉じて一度だけ保存する。
    /// 番号が見つからない、重なる、先にすることがある場合は、何も閉じずに None を返す。
    pub fn close_together(
        &self,
        task: TaskId,
        panes: &[u32],
        can_close: impl Fn(&Pane) -> bool,
    ) -> Result<Option<Layout>, StoreError> {
        let mut closed = false;
        // 確かめてから保存するまで、ほかの変更を挟まない。
        let layout = self.change(task, |layout| {
            let mut by_id = BTreeMap::new();
            for pane in layout.panes() {
                if by_id.insert(pane.id, pane).is_some() {
                    return;
                }
            }
            if !panes.iter().all(|id| by_id.remove(id).is_some_and(&can_close)) {
                return;
            }
            for &pane in panes {
                layout.close(pane);
            }
            closed = true;
        })?;
        Ok(closed.then_some(layout))
    }

    /// ペインを前に出す。保存できなくても（ディスクがいっぱいなど）、変えた後の並びを返す。動いているものへ移れないと困る。
    pub fn focus(&self, task: TaskId, pane: u32) -> Result<Layout, StoreError> {
        self.apply(task, Some(pane), |_| {})
    }

    pub fn panel(&self) -> Result<Panel, StoreError> {
        Ok(self.repository.load_panel()?.unwrap_or_default())
    }

    pub fn set_panel(&self, panel: &Panel) -> Result<(), StoreError> {
        self.repository.save_panel(panel)
    }

    /// `front` を前に出してから、変えて保存する。保存できないときに失敗するのは、`act` で変わったときだけ。
    fn apply(&self, task: TaskId, front: Option<u32>, act: impl FnOnce(&mut Layout)) -> Result<Layout, StoreError> {
        let mut unsaved = self.unsaved.lock().unwrap_or_else(|e| e.into_inner());
        let saved = self.repository.load(task)?;
        let mut layout = saved.clone().unwrap_or_else(|| {
            let mut layout = Layout::default();
            layout.add(self.first);
            layout
        });
        let front = front.or_else(|| unsaved.get(&task).copied());
        if let Some(pane) = front {
            layout.focus(pane);
        }
        let before = layout.clone();
        act(&mut layout);
        let kept = if saved.as_ref() == Some(&layout) { Ok(()) } else { self.repository.save(task, &layout) };
        match (kept, front) {
            (Ok(()), _) => drop(unsaved.remove(&task)),
            (Err(e), _) if layout != before => return Err(e),
            (Err(_), Some(pane)) => drop(unsaved.insert(task, pane)),
            (Err(_), None) => {}
        }
        Ok(layout)
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, sync::Arc};

    use super::*;

    /// これだけ書いたら、いっぱいになる
    const FULL: usize = 10;

    #[derive(Clone, Default)]
    struct Memory(Arc<Mutex<(BTreeMap<TaskId, Layout>, usize)>>);

    impl LayoutRepository for Memory {
        fn load(&self, task: TaskId) -> Result<Option<Layout>, StoreError> {
            Ok(self.0.lock().unwrap().0.get(&task).cloned())
        }
        fn save(&self, task: TaskId, layout: &Layout) -> Result<(), StoreError> {
            let mut saved = self.0.lock().unwrap();
            if saved.1 == FULL {
                return Err(StoreError::Full);
            }
            saved.0.insert(task, layout.clone());
            saved.1 += 1;
            Ok(())
        }
        fn load_panel(&self) -> Result<Option<Panel>, StoreError> {
            Ok(None)
        }
        fn save_panel(&self, _: &Panel) -> Result<(), StoreError> {
            Ok(())
        }
    }

    #[test]
    fn a_tab_can_be_brought_to_the_front_even_when_nothing_can_be_saved() {
        let memory = Memory::default();
        let layouts = Layouts::new(Box::new(memory.clone()), "terminal");
        let first = layouts.get(TaskId(1)).unwrap().panes()[0].id;
        let two = layouts.change(TaskId(1), |l| l.add("terminal")).unwrap();
        memory.0.lock().unwrap().1 = FULL;
        let shown = layouts.focus(TaskId(1), first).unwrap();
        assert!(shown.active != two.active && shown.panes().len() == 2);
        assert_eq!(layouts.change(TaskId(1), |l| l.add("terminal")), Err(StoreError::Full));
        assert_eq!(layouts.get(TaskId(1)), Ok(shown.clone()), "失敗した後に読み直しても、前に出したまま");
        memory.0.lock().unwrap().1 = 0;
        layouts.get(TaskId(1)).unwrap();
        assert_eq!(memory.0.lock().unwrap().0[&TaskId(1)], shown, "空きができたら、保存する");
    }

    #[test]
    fn closing_together_saves_once_or_leaves_every_pane_in_place() {
        let memory = Memory::default();
        let layouts = Layouts::new(Box::new(memory.clone()), "t");
        let task = TaskId(1);
        let initial = layouts
            .change(task, |l| {
                l.add("p");
                l.split(3, Side::Left, "p");
                l.add("p");
                l.set_data(7, "draft".into());
            })
            .unwrap();
        let close = |ids: &[u32]| layouts.close_together(task, ids, |pane| pane.kind == "p");
        for ids in [[5, 1], [5, 99], [5, 5]] {
            assert_eq!(close(&ids), Ok(None));
            assert_eq!(layouts.get(task).unwrap(), initial);
        }
        assert_eq!(memory.0.lock().unwrap().1, 1);

        memory.0.lock().unwrap().1 = FULL;
        let mut expected = layouts.focus(task, 1).unwrap();
        assert_eq!(close(&[5, 3]), Err(StoreError::Full));
        assert_eq!(layouts.get(task).unwrap(), expected, "保存できていないフォーカスも残る");
        memory.0.lock().unwrap().1 = 0;
        expected.close(5);
        expected.close(3);
        assert_eq!(close(&[5, 3]).unwrap().as_ref(), Some(&expected));
        assert_eq!(*memory.0.lock().unwrap(), (BTreeMap::from([(task, expected)]), 1));
    }

    #[test]
    fn a_new_task_starts_with_one_tab_and_an_emptied_one_stays_empty() {
        let memory = Memory::default();
        let layouts = Layouts::new(Box::new(memory.clone()), "terminal");
        let first = layouts.get(TaskId(1)).unwrap();
        assert_eq!(first.panes().len(), 1);
        assert_eq!(layouts.get(TaskId(1)).unwrap(), first);
        assert_eq!(memory.0.lock().unwrap().1, 1, "変わらなければ、書かない");
        let id = first.panes()[0].id;
        layouts.change(TaskId(1), |l| l.close(id)).unwrap();
        assert_eq!(layouts.get(TaskId(1)).unwrap().groups, []);
        assert_eq!(layouts.get(TaskId(2)).unwrap().panes().len(), 1);
    }
}
