//! タスクごとの、タブと分割の並び。

mod model;
mod saved;

pub use model::{Direction, Group, Layout, Node, Pane, Side, Split};

use std::sync::Mutex;

use kernel::{StoreError, TaskId};

/// 並びの保存先。
pub trait LayoutRepository: Send + Sync {
    /// まだ保存していなければ None。
    fn load(&self, task: TaskId) -> Result<Option<Layout>, StoreError>;
    /// もう無いタスクなら、何もしない。
    fn save(&self, task: TaskId, layout: &Layout) -> Result<(), StoreError>;
}

pub struct Layouts {
    repository: Box<dyn LayoutRepository>,
    /// 初めて開いたタスクに置くペインの種類
    first: &'static str,
    /// 読んでから保存するまでの間に、ほかの変更が割り込まないように
    turn: Mutex<()>,
}

impl Layouts {
    pub fn new(repository: Box<dyn LayoutRepository>, first: &'static str) -> Self {
        Self { repository, first, turn: Mutex::default() }
    }

    pub fn get(&self, task: TaskId) -> Result<Layout, StoreError> {
        self.change(task, |_| {})
    }

    /// 並びを変えて保存し、変えた後の並びを返す。
    pub fn change(&self, task: TaskId, act: impl FnOnce(&mut Layout)) -> Result<Layout, StoreError> {
        let (layout, saved) = self.apply(task, act)?;
        saved.map(|()| layout)
    }

    /// ペインを前に出す。保存できなくても（ディスクがいっぱいなど）、変えた後の並びを返す。動いているものへ移れないと困る。
    pub fn focus(&self, task: TaskId, pane: u32) -> Result<Layout, StoreError> {
        self.apply(task, |layout| layout.focus(pane)).map(|(layout, _)| layout)
    }

    /// 変えた後の並びと、保存できたか。
    fn apply(
        &self,
        task: TaskId,
        act: impl FnOnce(&mut Layout),
    ) -> Result<(Layout, Result<(), StoreError>), StoreError> {
        let _turn = self.turn.lock().unwrap_or_else(|e| e.into_inner());
        let saved = self.repository.load(task)?;
        let mut layout = saved.clone().unwrap_or_else(|| {
            let mut layout = Layout::default();
            layout.add(self.first);
            layout
        });
        act(&mut layout);
        let saved = if saved.as_ref() == Some(&layout) { Ok(()) } else { self.repository.save(task, &layout) };
        Ok((layout, saved))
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
        assert_eq!(layouts.change(TaskId(1), |l| l.focus(first)), Err(StoreError::Full));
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
