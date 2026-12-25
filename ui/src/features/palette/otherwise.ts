import type { AppContext } from '../../app/context.ts';
import type { Found } from '../../app/sources.ts';
import type { Translate } from '../../domain/translate.ts';

/** 打ったものでできること。その名前のタスクを作るか、アプリの中のブラウザーで開く。どれとも違うものを打つと、1 つ目が Enter で選ばれる。 */
export function otherwise({ format, host, pages, workspace }: AppContext, text: string, newTask: (title: string) => void): Found[] {
  const t = format as Translate;
  const { board, task } = workspace;
  const make: Found[] = board.projects.length ? [{ id: 'task', label: t('palette-task-new', { title: text }), icon: 'compose', run: () => newTask(text) }] : [];
  const open: Found[] =
    task === null
      ? []
      : [
          {
            id: 'page',
            label: t('palette-page-open', { text }),
            icon: 'globe',
            async run() {
              workspace.toTerminal();
              await host.showTab(await pages.port.open(task, text));
            },
          },
        ];
  // 並べる順だけの目安。URL かどうかは、開くときに core が見分ける（crates/browser/src/address.rs）
  return /^(https?:\/\/|localhost\b|:\d)/i.test(text) ? [...open, ...make] : [...make, ...open];
}
