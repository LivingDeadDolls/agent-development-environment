<script lang="ts">
  import { onMount } from 'svelte';
  import { getPages, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import PickDialog, { type PickGroup, type PickRow } from '../../components/PickDialog.svelte';
  import { byDay, shownAddress, type Visit } from '../../domain/page.ts';

  /** 見たページの一覧。打つと絞り込み、選ぶと開く。 */
  let { onGo, onClose }: { onGo: (url: string) => void; onClose: () => void } = $props();
  const t = getTranslate();
  const workspace = getWorkspace();
  const { port } = getPages();
  let query = $state('');
  let visits = $state.raw<Visit[]>([]);
  onMount(() => void port.history().then((all) => (visits = all), (e) => (workspace.error = toMessage(e))));

  /** 一度に出す数。打って絞り込めるので、全部は描かない */
  const MOST = 200;
  const words = $derived(query.toLowerCase().split(/\s+/).filter(Boolean));
  const found = $derived(visits.filter(({ url, title }) => words.every((word) => `${title} ${url}`.toLowerCase().includes(word))).slice(0, MOST));
  const day = (time: number) => new Intl.DateTimeFormat(document.documentElement.lang || undefined, { dateStyle: 'full' }).format(time * 1000);
  const groups = $derived(
    byDay(found).map(
      (all): PickGroup<PickRow> => ({
        title: day(all[0]!.last),
        rows: all.map(({ url, title }) => ({ id: url, label: title || shownAddress(url), detail: title ? shownAddress(url) : undefined, icon: 'globe' })),
      }),
    ),
  );
</script>

<PickDialog label={t('history-search')} bind:value={query} {groups} none={t('history-none')} onPick={({ id }) => onGo(id)} {onClose} />
