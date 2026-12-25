import type { AppContext } from '../../app/context.ts';
import { quickIcon } from '../../app/quicks.svelte.ts';
import type { Found, Source } from '../../app/sources.ts';
import type { Translate } from '../../domain/translate.ts';

/** 探す画面に出す、よく使うコマンド。開いているタスクで動かす。 */
export function quickItems({ format, plugins, quicks, settings, workspace }: AppContext): Source {
  const t = format as Translate;
  return {
    id: 'quick',
    title: () => t('quick-title'),
    first: (all) => all,
    async load() {
      const { task } = workspace;
      if (task === null) return [];
      const [all, shortcuts] = await Promise.all([quicks.port.list(task), settings.shortcuts()]);
      return all.map(
        (one): Found => ({
          id: one.name,
          label: one.name,
          detail: one.run.trim().split('\n')[0],
          icon: quickIcon(one, plugins),
          keys: shortcuts.find(({ id }) => id === `quick.${one.name}`)?.keys,
          run() {
            workspace.toTerminal();
            return quicks.start(task, one.name);
          },
        }),
      );
    },
  };
}
