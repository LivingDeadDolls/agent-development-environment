import type { AppContext } from '../../app/context.ts';
import type { Found, Source } from '../../app/sources.ts';
import type { Plugin } from '../../domain/plugin.ts';

/** プラグインが探すもの（外のサービスの中など）。打つたびに聞き、選ぶと、そのプラグインの操作が動く。 */
export const pluginHits = ({ plugins, workspace }: AppContext, { id, name, icon }: Plugin): Source => ({
  id: `plugin.${id}`,
  title: () => name,
  async find(query) {
    const { task } = workspace;
    const found = await plugins.port.search(id, query, { task });
    return found.map(({ title, detail, command, args }, i): Found => ({
      id: `${i}`,
      label: title,
      detail: detail || undefined,
      icon: icon ? { image: icon } : 'plug',
      run() {
        workspace.toTerminal();
        return plugins.port.run(id, command, task, args);
      },
    }));
  },
});
