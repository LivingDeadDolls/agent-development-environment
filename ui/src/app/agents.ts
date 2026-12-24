import { labelOf, panesOf, type Label } from '../domain/layout.ts';
import type { LayoutPort } from '../ports/layout.ts';

/** タスクのターミナルで動いているエージェント 1 つ */
export interface Agent {
  /** タブの名前（1.2 の形） */
  tab: string;
  label: Label;
}

/** 指示を渡せる、動いているエージェント。並びの順。isAgent は、そのコマンドがエージェントかを答えるもの。 */
export async function agentsIn(task: number, layouts: LayoutPort, isAgent: (command: string | null) => boolean): Promise<Agent[]> {
  const panes = (await layouts.layout(task)).groups.flatMap(panesOf);
  const fronts = await layouts.paneFronts(
    task,
    panes.map(({ id }) => id),
    [],
  );
  const labels = panes.map(({ number }, i): Label => ({ number, command: fronts[i]?.command ?? null, title: fronts[i]?.title ?? null }));
  return panes.flatMap(({ id }, i) => {
    const label = labels[i]!;
    return isAgent(label.command) ? [{ tab: `${task}.${id}`, label: labelOf(label, labels) }] : [];
  });
}
