import type { AppContext } from '../../app/context.ts';
import type { Found, Source } from '../../app/sources.ts';
import { baseName, folderOf } from '../../domain/document.ts';
import { shownName } from '../../domain/files.ts';
import { splitPlace } from '../../domain/find.ts';
import type { Translate } from '../../domain/translate.ts';

/** 名前を集めている間、聞き直すまで（ミリ秒） */
const AGAIN = 300;

/** 探す画面に出す、作業フォルダのファイル。数が多いので、打つたびに聞く。名前の後ろの「:12」は、見せる行。 */
export function fileItems({ format, files, searches, workspace }: AppContext): Source {
  const t = format as Translate;
  /** 開いてから、まだ聞いていない */
  let fresh = true;
  return {
    id: 'file',
    title: () => t('panel-files'),
    async find(query, signal) {
      const { task } = workspace;
      const { name, line, column } = splitPlace(query);
      if (task === null || !name) return [];
      for (;;) {
        const first = fresh;
        fresh = false;
        const { found, more } = await searches.port.names(task, name, first);
        // まだ集めている途中なら、見つかるまで待つ
        if (found.length || !more || signal.aborted)
          return found.map(
            ({ text: path }): Found => ({
              id: path,
              label: shownName(baseName(path)),
              detail: shownName(folderOf(path)),
              icon: 'file',
              async run() {
                await files.port.show(task, path, { line, column }, false);
                workspace.toTerminal();
              },
            }),
          );
        await new Promise((resolve) => setTimeout(resolve, AGAIN));
      }
    },
    close() {
      fresh = true;
      searches.port.closeNames();
    },
  };
}
