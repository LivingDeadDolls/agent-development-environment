<script lang="ts" module>
  import type { IconName } from './icons.ts';

  /** 候補 1 つ。 */
  export interface SuggestRow {
    id: string;
    label: string;
    /** 名前の後ろに薄く出すもの */
    detail: string;
    icon: IconName;
  }
</script>

<script lang="ts" generics="R extends SuggestRow">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';

  /** 打っている途中に、入力欄のすぐ上に出す候補。キーは入力欄が受け、ここは見せるのと、押されたものを知らせるだけ。anchor は入力欄の枠。 */
  interface Props {
    id: string;
    /** 読み上げの名前 */
    label: string;
    rows: R[];
    /** 選んでいる行 */
    at: number;
    anchor: Element;
    onPick: (row: R) => void;
    onPoint: (at: number) => void;
  }
  let { id, label, rows, at, anchor, onPick, onPoint }: Props = $props();
  let list: HTMLDivElement;
  let place = $state({ left: 0, width: 0, bottom: 0, room: 0 });

  onMount(() => {
    const follow = () => {
      const { left, width, top } = anchor.getBoundingClientRect();
      place = { left, width, bottom: innerHeight - top, room: top };
    };
    // 打つと、入力欄の高さが変わる
    const resized = new ResizeObserver(follow);
    resized.observe(anchor);
    resized.observe(document.documentElement);
    list.showPopover();
    return () => resized.disconnect();
  });
  $effect(() => {
    void rows;
    list.children[at]?.scrollIntoView({ block: 'nearest' });
  });

  /** 最後にマウスが動いた場所。一覧が替わると、WebKit は、止まっているマウスの下に来た行も知らせる。キーで選んだ行を奪わないように */
  let spot = '';
  function onpointermove({ clientX, clientY }: PointerEvent, i: number) {
    const now = `${clientX},${clientY}`;
    if (spot && spot !== now) onPoint(i);
    spot = now;
  }
</script>

<!-- 押しても、入力欄からキーボードを奪わない -->
<div bind:this={list} {id} popover="manual" role="listbox" tabindex="-1" aria-label={label} style:left="{place.left}px" style:width="{place.width}px" style:bottom="{place.bottom}px" style:--room="{place.room}px" onpointerdowncapture={(event) => event.preventDefault()}>
  {#each rows as row, i (row.id)}
    <!-- svelte-ignore a11y_click_events_have_key_events: キーは入力欄が受ける -->
    <div role="option" id="{id}-{i}" class="row" tabindex="-1" aria-selected={i === at} onpointermove={(event) => onpointermove(event, i)} onclick={() => onPick(row)}>
      <Icon name={row.icon} size={14} />
      <span class="label">{row.label}</span>
      {#if row.detail}<span class="detail">{row.detail}</span>{/if}
    </div>
  {/each}
</div>

<style>
  [role='listbox'] {
    inset: auto;
    box-sizing: border-box;
    overflow-y: auto;
    max-height: min(280px, var(--room) - 2 * var(--space-2));
    margin: 0 0 var(--space-1);
    outline: none;
    padding: var(--space-1);
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--panel);
    box-shadow: var(--shadow-float);
    color: var(--fg);
  }

  .row {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    box-sizing: border-box;
    height: 28px;
    padding-inline: var(--space-2);
    border-radius: var(--radius-m);
    font-size: var(--text-m);
  }

  .row[aria-selected='true'] {
    background: var(--raised);
  }

  .row > :global(svg),
  .detail {
    color: var(--muted);
  }

  .label,
  .detail {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: pre;
  }

  .label {
    flex: none;
    max-width: 60%;
  }

  .detail {
    flex: 1;
    min-width: 0;
  }
</style>
