<script lang="ts">
  import { getAbortSignal, onMount } from 'svelte';
  import { getHost, getReadings, getTranslate, getWorkspace } from '../../app/context.ts';
  import type { Found, Source } from '../../app/sources.ts';
  import { toMessage } from '../../app/to-message.ts';
  import PickDialog from '../../components/PickDialog.svelte';
  import { gather, parse, rowsOf, type Loaded, type Row } from './gather.ts';

  /** 探す画面。どの元からも探し、選んだものへ移るか、動かす。 */
  interface Props {
    sources: Source[];
    /** どれとも違う名前でできること（その名前のタスクを作るなど）。一番下に出す */
    otherwise: (text: string) => Found | null;
    /** run は、閉じてからすること */
    onClose: (run?: () => unknown) => void;
  }
  let { sources, otherwise, onClose }: Props = $props();
  const t = getTranslate();
  const readings = getReadings();
  const workspace = getWorkspace();
  const host = getHost();
  let picker: ReturnType<typeof PickDialog>;

  let query = $state('');
  /** 開いたときに読んだもの。開いている間は替えない（選ぼうとしている行が動かないように） */
  let loaded = $state.raw<Loaded>({});
  /** 打つたびに聞いたもの */
  let asked = $state.raw<Loaded>({});
  const later = $derived(sources.filter((source) => source.find));
  const terms = $derived(parse(sources, query));
  /** 続けて選んでいるもの。before は、選ぶ前に打っていた文字 */
  let path = $state.raw<{ title: string; found: Found[]; before: string }[]>([]);
  const inside = $derived(path.at(-1));

  const fail = (e: unknown) => void (workspace.error = toMessage(e));
  onMount(() => {
    for (const { id, load } of sources) {
      if (!load) continue;
      void (async () => {
        const found = await load();
        loaded = { ...loaded, [id]: found };
        await readings.learn(found.map(({ label }) => label));
      })().catch(fail);
    }
    // もう一度押したら、閉じる
    return host.onMenu((command) => command === 'palette' && picker.close());
  });

  /** 打つのが止まってから聞くまで（ミリ秒） */
  const PAUSE = 150;
  $effect(() => {
    if (!later.length || inside) return;
    const { only, word } = terms;
    if (!word || (only && !only.find)) return;
    const signal = getAbortSignal();
    const timer = setTimeout(() => {
      for (const { id, find } of only ? [only] : later) {
        find?.(word, signal).then(
          (found) => signal.aborted || (asked = { ...asked, [id]: found }),
          (e) => signal.aborted || fail(e),
        );
      }
    }, PAUSE);
    return () => {
      clearTimeout(timer);
      asked = {};
    };
  });

  const other = $derived.by(() => {
    const { only, word } = terms;
    return word && !only && !inside ? otherwise(word) : null;
  });
  const more = (count: number) => t('palette-more', { count });
  const groups = $derived([
    ...(inside ? gather([{ id: 'next', title: () => '', first: (all) => all }], { next: inside.found }, {}, query, readings.all, more) : gather(sources, loaded, asked, query, readings.all, more)),
    ...(other ? [{ title: '', rows: rowsOf('other', [other]) }] : []),
  ]);

  async function pick({ label, asking = label, run, next }: Row) {
    if (!next) return onClose(run);
    try {
      const found = await next();
      path = [...path, { title: asking || inside?.title || label, found, before: query }];
      query = '';
      await readings.learn(found.map((one) => one.label));
    } catch (e) {
      fail(e);
    }
  }
  function back() {
    query = inside!.before;
    path = path.slice(0, -1);
  }
</script>

<PickDialog
  bind:this={picker}
  label={t('palette-search')}
  bind:value={query}
  {groups}
  none={t('palette-none')}
  inside={inside && { title: inside.title, back: t('palette-back'), onBack: back }}
  onPick={pick}
  {onClose}
/>
