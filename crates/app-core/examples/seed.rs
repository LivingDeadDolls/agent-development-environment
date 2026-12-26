//! 実機で確かめるときの、プロジェクトとタスクを入れる（scripts/verify.sh から呼ぶ）。
//! 使い方: seed <データのフォルダ> <プロジェクトのフォルダ>...

use std::path::Path;

use app_core::Core;
use kernel::Message;
use task::Plan;

fn main() -> Result<(), Message> {
    let mut args = std::env::args().skip(1);
    let data = args.next().expect("usage: seed <data folder> <project folder>...");
    let core = Core::open(Path::new(&data), "".into(), "".into());
    if core.board()?.projects.is_empty() {
        for folder in args {
            let project = core.add_project(&folder)?;
            core.new_task(project.id, "first", Plan::default())?;
            core.new_task(project.id, "second", Plan::default())?;
        }
    }
    Ok(())
}
