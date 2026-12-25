import type { ProjectsPort } from '../ports/projects.ts';

/** 初めから全部を選んでおく数 */
const MOST = 8;

/** 中にいくつものリポジトリがあるプロジェクトの、リポジトリ（プロジェクトからのパス）と、worktree を作るもの。画面を置くときに作る。 */
export class Repositories {
  all = $state.raw<string[]>([]);
  using = $state.raw<string[]>([]);

  /** path は、プロジェクトのフォルダ。変わると調べ直す。onMany は、多すぎて、初めからは選ばないとき */
  constructor(port: Pick<ProjectsPort, 'inside'>, path: () => string | undefined, onMany: () => void) {
    // 一覧が読み直されても、選び直したものを戻さないように、値にして見る
    const folder = $derived(path());
    $effect(() => {
      const asked = folder;
      let current = true;
      [this.all, this.using] = [[], []];
      if (asked === undefined) return;
      port.inside(asked).then(
        (inside) => {
          if (!current || !inside.length) return;
          this.all = inside.map((one) => one.slice(asked.length + 1));
          // 多すぎるときは、全部の worktree を作ってしまわないように、選んでもらう
          if (this.all.length <= MOST) this.using = this.all;
          else onMany();
        },
        () => {},
      );
      return () => (current = false);
    });
  }

  /** 使うもの。全部なら空（crates/task/src/making.rs の only） */
  get only(): string[] {
    return this.all.length === this.using.length ? [] : this.using;
  }

  /** 1 つも選んでいない */
  get none(): boolean {
    return this.all.length > 0 && !this.using.length;
  }

  get picks(): { value: string; name: string; detail: string }[] {
    return this.all.map((one) => ({ value: one, name: one, detail: '' }));
  }
}
