<script lang="ts">
  import { onMount } from 'svelte';
  import { getHost, getReadings, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import type { Found, Source } from '../../app/sources.ts';
  import { toMessage } from '../../app/to-message.ts';
  import PickDialog from '../../components/PickDialog.svelte';
  import { gather, parse, type Loaded, type Row } from './gather.ts';

  /** 探す画面。どの元からも探し、選んだものへ移るか、動かす。 */
  interface Props {
    sources: Source[];
    /** 打ったものでできること（その名前のタスクを作るなど）。見つかったものの下に出す */
    otherwise: (text: string) => Found[];
    /** run は、閉じてからすること */
    onClose: (run?: () => unknown) => void;
  }
  let { sources, otherwise, onClose }: Props = $props();
  const t = getTranslate();
  const readings = getReadings();
  const workspace = getWorkspace();
  const host = getHost();
  const settings = getSettings();
  let picker: ReturnType<typeof PickDialog>;

  let query = $state('');
  /** 開いたときに読んだもの。開いている間は替えない（選ぼうとしている行が動かないように） */
  let loaded = $state.raw<Loaded>({});
  /** 打つたびに聞いたもの */
  let asked = $state.raw<Loaded>({});
  /** 続けて選んでいるもの。before は、選ぶ前に打っていた文字 */
  let path = $state.raw<{ title: string; found: Found[]; before: string }[]>([]);
  const inside = $derived(path.at(-1));

  /** 番号のタブに移るキー（⌘1 など）。開いている間は、上から番号の行を選ぶ */
  let numbers = $state.raw<(string | null)[]>([]);
  const numbered = /^tab-(\d)$/;

  const fail = (e: unknown) => void (workspace.error = toMessage(e));
  onMount(() => {
    settings.shortcuts().then((all) => (numbers = all.filter(({ id }) => numbered.test(id)).map(({ keys }) => keys)), fail);
    for (const { id, load } of sources) {
      void (async () => {
        const found = (await load?.()) ?? [];
        loaded = { ...loaded, [id]: found };
        await readings.learn(found.map(({ label }) => label));
      })().catch(fail);
    }
    const stop = host.onMenu((command) => {
      const [, number] = numbered.exec(command) ?? [];
      if (number) picker.pickAt(Number(number) - 1);
      // もう一度押したら、閉じる
      else if (command === 'palette') picker.close();
    });
    return () => {
      stop();
      sources.forEach(({ close }) => close?.());
    };
  });

  /** 打つのが止まってから聞くまで（ミリ秒） */
  const PAUSE = 150;
  $effect(() => {
    const { only, word } = parse(sources, query);
    if (!word || inside) {
      asked = {};
      return;
    }
    const stop = new AbortController();
    const timer = setTimeout(() => {
      for (const { id, find } of only ? [only] : sources) {
        find?.(word, stop.signal).then(
          (found) => stop.signal.aborted || (asked = { ...asked, [id]: found }),
          (e) => stop.signal.aborted || fail(e),
        );
      }
    }, PAUSE);
    return () => {
      clearTimeout(timer);
      stop.abort();
    };
  });

  const other = $derived.by(() => {
    const { only, word } = parse(sources, query);
    return word && !only && !inside ? otherwise(word) : [];
  });
  const more = (count: number) => t('palette-more', { count });
  const groups = $derived(
    inside ? gather([{ id: 'next', title: () => '', first: (all) => all }], { next: inside.found }, {}, query, readings.all, more) : gather(sources, loaded, asked, query, readings.all, more, other),
  );

  async function pick({ label, asking = label, run, next }: Row) {
    if (!next) return onClose(run);
    try {
      const found = await next();
      path = [...path, { title: asking, found, before: query }];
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
  {numbers}
  inside={inside && { title: inside.title, back: t('palette-back'), onBack: back }}
  onPick={pick}
  onClose={() => onClose()}
/>
