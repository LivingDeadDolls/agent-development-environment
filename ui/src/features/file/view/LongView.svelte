<script lang="ts">
  import { getFiles, getFormat } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import { longPlace } from '../../../domain/view.ts';
  import type { ViewProps } from './props.ts';
  import { takeFocus } from './take-focus.svelte.ts';
  import Unshown from './Unshown.svelte';

  /** 大きい文字のファイル。見えている分だけを読む。見るだけで、直せない。 */
  let { task, file, url, focused, at }: ViewProps = $props();
  const format = getFormat();
  const { port } = getFiles();
  /** 1 行の高さ（px） */
  const HEIGHT = 18;
  /** 一度に読む行の数と、覚えておく数 */
  const [CHUNK, KEPT] = [256, 32];
  let box = $state<HTMLDivElement>();
  let top = $state(0);
  let size = $state(0);
  let count = $state(0);
  let error = $state<string | null>(null);
  /** 読んだ行（番号 ÷ CHUNK → 行）と、読んだときの url。書き換えられても、読み直すまでは前のものを見せる */
  let chunks = $state.raw(new Map<number, { lines: string[]; url: string }>());
  const page = $derived(Math.ceil(size / HEIGHT) + 1);
  const place = $derived(longPlace(count, HEIGHT, size));
  const first = $derived(place.first(top));
  const shown = $derived(Array.from({ length: Math.max(0, Math.min(page, count - first)) }, (_, i) => first + i));

  let busy = false;
  async function load() {
    if (busy) return;
    busy = true;
    try {
      // 読んでいる間に送られたら、その先を読む。通り過ぎた所は、読まない
      for (;;) {
        const now = url;
        const wanted = [Math.floor(first / CHUNK), Math.floor((first + page) / CHUNK)].find((n) => (n === 0 || n * CHUNK < count) && chunks.get(n)?.url !== now);
        if (wanted === undefined) return;
        const read = await port.lines(task, file.path, wanted * CHUNK, CHUNK);
        count = read.count;
        const next = new Map(chunks);
        next.delete(wanted);
        chunks = new Map([...next.set(wanted, { lines: read.lines, url: now })].slice(-KEPT));
        error = null;
      }
    } catch (e) {
      const { key, args } = toMessage(e);
      error = format(key, args);
    } finally {
      busy = false;
    }
  }
  $effect(() => {
    void [first, page, url];
    void load();
  });
  // 行を指して開いたら、その行を真ん中に
  $effect(() => {
    const { line = 0, turn = 0 } = at;
    if (!box || !count || !line || file.turn === turn) return;
    file.turn = turn;
    box.scrollTop = place.top(line - 1 - Math.floor(page / 2));
  });
  takeFocus(
    () => focused,
    () => box,
  );
</script>

{#if error && !count}
  <Unshown {task} path={file.path} reason={error} />
{:else}
  <!-- tabindex: 矢印・Page Up・Home などで、そのまま送れるように -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div bind:this={box} class="box" bind:clientHeight={size} tabindex="0" role="document" aria-label={file.path} onscroll={() => box && (top = box.scrollTop)}>
    <div class="all" style:height="{place.height}px">
      <div class="shown" style:top="{place.shift(top)}px">
        {#each shown as line (line)}
          <div class={['line', { here: line + 1 === at.line }]}><span class="number">{line + 1}</span>{chunks.get(Math.floor(line / CHUNK))?.lines[line % CHUNK] ?? ''}</div>
        {/each}
      </div>
    </div>
  </div>
{/if}

<style>
  .box {
    flex: 1;
    overflow: auto;
    min-width: 0;
    min-height: 0;
    outline: none;
    font-family: Menlo, 'Terminal CJK', monospace;
    font-size: var(--text-m);
  }

  .all {
    position: relative;
  }

  .shown {
    position: absolute;
    min-width: 100%;
  }

  .line {
    height: 18px;
    line-height: 18px;
    white-space: pre;
    user-select: text;
  }

  .here {
    background: var(--raised);
  }

  .number {
    display: inline-block;
    min-width: 8ch;
    padding-inline-end: var(--space-3);
    color: var(--muted);
    text-align: end;
    user-select: none;
  }
</style>
