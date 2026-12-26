import type { Branch } from '../domain/workspace.ts';
import type { Workspace } from './workspace.svelte.ts';

/** 起点に選べるブランチ。手元にあるものをすぐに出し、候補を開いたら、リモートの最新のものを裏で取りに行く。 */
export class BranchList {
  all = $state.raw<Branch[]>([]);
  /** 取りに行っている途中か、取れなかった */
  state = $state.raw<'fetching' | 'stale' | null>(null);
  readonly #workspace: Pick<Workspace, 'branches' | 'fetchBranches'>;
  #project: number | null = null;

  constructor(workspace: Pick<Workspace, 'branches' | 'fetchBranches'>) {
    this.#workspace = workspace;
  }

  /** そのプロジェクトのものにする。 */
  async load(project: number): Promise<void> {
    [this.#project, this.all, this.state] = [project, [], null];
    const all = await this.#workspace.branches(project);
    if (project === this.#project) this.all = all;
  }

  async refresh(): Promise<void> {
    const project = this.#project;
    if (project === null || this.state === 'fetching') return;
    this.state = 'fetching';
    const fetched = await this.#workspace.fetchBranches(project);
    const all = fetched ? await this.#workspace.branches(project) : [];
    if (project !== this.#project) return;
    this.state = fetched ? null : 'stale';
    // 開いている間に、押す行がずれないように、見つかったものは後ろに足す
    const known = new Set(this.all.map(({ name }) => name));
    const found = all.filter(({ name }) => !known.has(name));
    if (found.length) this.all = [...this.all, ...found];
  }
}
