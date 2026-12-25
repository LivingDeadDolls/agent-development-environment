import type { MessageCall } from '../domain/messages.gen.ts';
import type { Message } from '../domain/translate.ts';
import type { Project } from '../domain/workspace.ts';
import type { ProjectsPort } from '../ports/projects.ts';
import { toMessage } from './to-message.ts';
import type { Workspace } from './workspace.svelte.ts';

/** 裏で取ってきているリポジトリ */
export interface Clone {
  id: number;
  /** フォルダの名前 */
  name: string;
  /** 済んだ割合（%） */
  percent: number;
  /** 止まった理由 */
  error: Message | null;
}

/** プロジェクトを足す画面。inside は、選んだフォルダの中に、リポジトリがあったとき */
export type Asking = { kind: 'clone' } | { kind: 'new' } | { kind: 'inside'; folder: string; inside: string[] };

/** プロジェクトの足し方と、裏で取ってきているもの。 */
export class Projects {
  /** 出している画面 */
  asking = $state.raw<Asking | null>(null);
  /** フォルダを選んでもらっている（選ぶ画面を 2 つ開かないため） */
  choosing = $state(false);
  /** 初めての案内を出している。足した後、タスクを作る画面へは、案内のボタンで進む */
  guiding = false;
  clones = $state.raw<Clone[]>([]);
  /** やり直すときに使う。URL には秘密が入っていることがあるので、画面に出すものには入れない */
  readonly #from = new Map<number, { url: string; folder: string }>();
  readonly #workspace: Workspace;
  readonly port: ProjectsPort;

  constructor(port: ProjectsPort, workspace: Workspace) {
    this.port = port;
    this.#workspace = workspace;
  }

  /** フォルダを選んでもらって、足す。 */
  async choose(): Promise<void> {
    if (this.choosing) return;
    this.choosing = true;
    this.#workspace.error = null;
    try {
      const folder = await this.port.choose();
      if (folder !== null) await this.#look(folder);
    } catch (e) {
      this.#workspace.error = toMessage(e);
    } finally {
      this.choosing = false;
    }
  }

  /** 画面に落とされたものを足す。フォルダでなければ、断る。 */
  async drop(paths: string[]): Promise<void> {
    try {
      if (paths.length === 1) await this.#look(paths[0]);
      else await this.add(paths);
    } catch (e) {
      this.#workspace.error = toMessage(e);
    }
  }

  /** 中にリポジトリのあるフォルダなら、どう足すかを聞く。 */
  async #look(folder: string): Promise<void> {
    const inside = await this.port.inside(folder);
    if (inside.length) this.asking = { kind: 'inside', folder, inside };
    else await this.add([folder]);
  }

  /** 1 つでも足せなければ reject する。足せたものは残る。 */
  async add(folders: string[]): Promise<void> {
    let last: Project | null = null;
    try {
      for (const folder of folders) last = await this.port.add(folder);
    } finally {
      if (last) await this.#show(last);
    }
    // いくつも足したときは、どれで作業するかを、利用者が選ぶ
    if (last && folders.length === 1 && !this.guiding) this.#workspace.creating = last;
  }

  async create(place: string, name: string, repository: boolean): Promise<void> {
    const project = await this.port.create(place, name, repository);
    await this.#show(project);
    this.#workspace.creating = project;
  }

  /** 裏で取ってき始める。始められなければ reject する。 */
  async clone(url: string, place: string, name: string): Promise<void> {
    const folder = await this.port.target(url, place, name);
    const id = Math.max(0, ...this.#from.keys()) + 1;
    this.#from.set(id, { url, folder });
    this.clones = [...this.clones, { id, name: folder.split('/').at(-1) ?? '', percent: 0, error: null }];
    void this.#take(id);
  }

  /** 止まったものを、初めからやり直す。 */
  retry(id: number): void {
    this.#change(id, { percent: 0, error: null });
    void this.#take(id);
  }

  /** 取ってくるのをやめる。もう止まっていれば、一覧から消すだけ。 */
  cancel(id: number): void {
    if (this.clones.some((clone) => clone.id === id && clone.error)) this.#forget(id);
    else void this.port.cancel(id);
  }

  async #take(id: number): Promise<void> {
    const { url, folder } = this.#from.get(id)!;
    try {
      const project = await this.port.clone(id, url, folder, (percent) => this.#change(id, { percent }));
      this.#forget(id);
      await this.#show(project);
      // 待つ間に別のことを始めていたら、邪魔しない
      if (this.#workspace.task === null && !document.querySelector('dialog[open]')) this.#workspace.creating = project;
    } catch (e) {
      const error = toMessage(e);
      if (error.key === ('error-clone-stopped' satisfies MessageCall[0])) this.#forget(id);
      else this.#change(id, { error });
    }
  }

  #change(id: number, now: Partial<Clone>): void {
    this.clones = this.clones.map((clone) => (clone.id === id ? { ...clone, ...now } : clone));
  }

  #forget(id: number): void {
    this.#from.delete(id);
    this.clones = this.clones.filter((clone) => clone.id !== id);
  }

  /** 足したものを、一覧に出す。検索や折りたたみで隠れていれば、見せる。 */
  async #show(project: Project): Promise<void> {
    await this.#workspace.reload();
    this.#workspace.added = { project: project.id };
  }
}
