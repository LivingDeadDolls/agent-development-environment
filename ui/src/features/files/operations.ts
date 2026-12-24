import { getDocuments, getFiles, getHost, getTerminals, getWorkspace } from '../../app/context.ts';
import type { FileTree } from '../../app/files.svelte.ts';
import { toMessage } from '../../app/to-message.ts';
import { folderOf } from '../../domain/document.ts';
import type { Row } from '../../domain/files.ts';

/** 行のフォルダ。ファイルなら、入っているフォルダ。行が無ければ、一番上（空） */
export const folderFor = (row: Row | undefined | null): string => (!row ? '' : row.folder ? row.path : folderOf(row.path));

/** 一覧でする操作。部品を作るときに呼ぶ。相手を書いていないものは、選んでいる行にする。失敗は、画面の下に知らせる。 */
export function createOperations(task: number, tree: FileTree) {
  const { port } = getFiles();
  const documents = getDocuments();
  const terminals = getTerminals();
  const workspace = getWorkspace();
  const host = getHost();
  const fail = (e: unknown) => void (workspace.error = toMessage(e));
  const chosen = () => tree.chosen.map(({ path }) => path);

  /** 終わったら、できたものを見せる。途中で止まっても、そこまでの分が見えるように読み直す */
  async function run(act: () => Promise<string[]>): Promise<void> {
    try {
      // 打ったばかりの直しも書き留めてから動かす（core が、直しも一緒に動かす）
      await documents.settle(task);
      await tree.reveal(await act());
    } catch (e) {
      fail(e);
      await tree.load();
    }
  }
  const absolute = async (paths: string[]) => {
    const folder = await port.folder(task);
    return paths.map((path) => `${folder}/${path}`);
  };

  return {
    /** preview なら、仮のタブで開き、キーボードは一覧に残す（続けて、次のファイルを見られるように） */
    open({ path }: Row, preview: boolean) {
      if (!preview) workspace.toTerminal();
      void port.show(task, path, { line: 0, column: 0 }, preview).catch(fail);
    },
    // ./: 名前が ~ のフォルダを、ホームとみなさないように
    openOutside: ({ path }: Row) => void terminals.openLink(task, `./${path}`).catch(fail),
    revealOutside: ({ path }: Row) => void port.reveal(task, path).catch(fail),
    /** 失敗は投げる（ダイアログの中に出す） */
    async create(path: string, folder: boolean) {
      await port.create(task, path, folder);
      await tree.reveal([path]);
      if (folder) return;
      workspace.toTerminal();
      await port.show(task, path, { line: 0, column: 0 }, false);
    },
    /** 失敗は投げる（ダイアログの中に出す） */
    async rename(from: string, to: string) {
      await documents.settle(task);
      await port.rename(task, from, to);
      await tree.reveal([to]);
    },
    shift: (paths: string[], folder: string) => run(() => port.shift(task, paths, folder)),
    /** paths は、外のもの（絶対パス）でもよい */
    copy: (paths: string[], folder: string) => run(() => port.copy(task, paths, folder)),
    /** 同じフォルダに写す */
    duplicate: () =>
      run(async () => {
        const made: string[] = [];
        for (const [folder, paths] of Map.groupBy(chosen(), folderOf)) made.push(...(await port.copy(task, paths, folder)));
        return made;
      }),
    trash: () =>
      run(async () => {
        const paths = chosen();
        const last = tree.rows.findLastIndex(({ path }) => paths.includes(path));
        const left = ({ path, more }: Row) => !more && !paths.some((gone) => path === gone || path.startsWith(`${gone}/`));
        // 続けて消したり、動いたりできるように、次の行を選ぶ
        const next = tree.rows.slice(last + 1).find(left) ?? tree.rows.slice(0, Math.max(0, last)).findLast(left);
        if (paths.length) await port.trash(task, paths);
        await tree.load();
        return next ? [next.path] : [];
      }),
    undo: () =>
      run(async () => {
        await port.undo(task);
        await tree.load();
        return [];
      }),
    copyPath: async (whole: boolean) => host.copy((whole ? await absolute(chosen()).catch((e) => (fail(e), [])) : chosen()).join('\n')),
    copyItems: async () => {
      const files = await absolute(chosen()).catch((e) => (fail(e), []));
      if (files.length) host.copyFiles(files);
    },
    async paste(folder: string) {
      const files = await host.pastedFiles();
      if (files.length) await run(() => port.copy(task, files, folder));
    },
    absolute,
  };
}
export type Operations = ReturnType<typeof createOperations>;
