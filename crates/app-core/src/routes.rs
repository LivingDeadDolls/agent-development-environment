//! 出来事の配り先。何が起きたら何が動くかは、ここだけを見れば分かる（ほかの場所で受け手を登録しない）。

use kernel::Event;

use crate::Core;

impl Core {
    pub(crate) fn route(&self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::TaskRemoved(task) => self.terminals.close(task),
            }
        }
    }
}
