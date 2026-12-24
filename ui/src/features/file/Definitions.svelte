<script lang="ts">
  import { getDocuments, getFiles, getPanel, getSearches, getTranslate, getWorkspace } from '../../app/context.ts';
  import type { OpenFile } from '../../app/documents.svelte.ts';
  import { toMessage } from '../../app/to-message.ts';
  import PickDialog, { type PickRow } from '../../components/PickDialog.svelte';

  /** 名前の定義へ移る。いくつもあれば、選んでもらう。無ければ、使っている所を探す。 */
  let { task, file }: { task: number; file: OpenFile } = $props();
  const t = getTranslate();
  const { port } = getFiles();
  const searches = getSearches();
  const documents = getDocuments();
  const panel = getPanel();
  const workspace = getWorkspace();

  interface Place {
    path: string;
    line: number;
    column: number;
  }
  let choices = $state.raw<(PickRow & Place)[] | null>(null);
  let typed = $state('');
  const rows = $derived((choices ?? []).filter(({ detail }) => detail!.toLowerCase().includes(typed.toLowerCase())));
  const fail = (e: unknown) => void (workspace.error = toMessage(e));
  const go = ({ path, line, column }: Place) => void documents.go(task, path, { line, column }, false).catch(fail);

  /** line は、その名前のある行。 */
  export async function define(word: string, line: number) {
    try {
      const named = (one: { name: string }) => one.name === word;
      // 保存していない直しの中からも見つかるように、このファイルは、画面の中身から
      const own = (await port.symbols(file.path, file.text)).filter((one) => named(one) && one.line !== line).map((one) => ({ ...one, path: file.path }));
      // 同じ名前は、いくつものファイルにある。どれのことかは分からないので、このファイルのものから順に、選んでもらう
      const others = (await searches.port.symbols(task, word, true)).filter((one) => named(one) && one.path !== file.path);
      searches.port.closeNames();
      const found: Place[] = [...own, ...others];
      if (!found.length) use(word);
      else if (found.length === 1) go(found[0]);
      else [choices, typed] = [found.map((one, i) => ({ ...one, id: `${i}`, label: word, detail: `${one.path}:${one.line}`, icon: 'code' })), ''];
    } catch (e) {
      fail(e);
    }
  }

  /** 使っている所を、語の単位で探す。 */
  export function use(word: string) {
    searches.of(task).change({ text: word, exact: true, word: true, regex: false, include: '', exclude: '', folder: '', ignored: false });
    panel.show('search');
  }
</script>

{#if choices}
  <PickDialog label={t('definition-choose')} bind:value={typed} groups={[{ title: '', rows }]} none={t('find-none')} onPick={(row) => ((choices = null), go(row))} onClose={() => (choices = null)} />
{/if}
