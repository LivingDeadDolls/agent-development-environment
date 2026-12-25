<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { getDocuments, getHost, getOpenTabs, getTranslate } from '../../app/context.ts';
  import { fileData } from '../../domain/document.ts';
  import { arrange, half, neighbor, panesOf, type Side } from '../../domain/layout.ts';
  import Border from './Border.svelte';
  import CloseTabDialog from './CloseTabDialog.svelte';
  import type { KindOf } from './kind.ts';
  import PaneView from './PaneView.svelte';
  import SaveDialog from './SaveDialog.svelte';
  import TabStrip from './TabStrip.svelte';

  /**
   * タスクのタブと分割。タスクごとに作る。active でないとき（ほかのタスクを開いている間）は、残す中身（TabKind の keep）だけを、隠して持つ。
   * 残すものがあるかは、onKeep で知らせる。changes が増えたら、ほかで並びが変わったので、読み直す。called が増えたら、キーボードを向け直す。
   * covered は、上にダイアログを出している間。
   */
  interface Props {
    task: number;
    active: boolean;
    kindOf: KindOf;
    changes: number;
    called: number;
    covered: boolean;
    onKeep: (any: boolean) => void;
  }
  let { task, active, kindOf, changes, called, covered, onKeep }: Props = $props();
  const t = getTranslate();
  const tabs = untrack(() => getOpenTabs()(task));
  const front = $derived(tabs.front);
  const arranged = $derived(front ? arrange(front.root) : { panes: [], borders: [] });

  const WHOLE = { x: 0, y: 0, width: 1, height: 1 };
  /** 印を付ける所。ドラッグしているものを落とす所か、乗せているタブのペイン（分割しているとき） */
  const lit = $derived.by(() => {
    const { dropAt, zoomed, pointed } = tabs;
    if (!dropAt) return arranged.panes.length > 1 && zoomed === null ? arranged.panes.find(({ pane }) => pane.id === pointed)?.at : undefined;
    const target = arranged.panes.find(({ pane }) => pane.id === dropAt?.pane);
    return target && half(zoomed ? WHOLE : target.at, dropAt.side);
  });
  /** 残す中身のうち、もう出したもの */
  let kept = $state.raw<number[]>([]);
  /** 描くペイン。番号の順に描く。画面の順だと、位置を変えたときに要素が並べ直され、使っているターミナルからキーボードが外れる */
  const drawn = $derived(
    (tabs.layout?.groups ?? [])
      .flatMap((group) => arrange(group.root).panes.map(({ pane, at }) => ({ pane, at, divided: 'split' in group.root, shown: active && group === front })))
      .filter(({ pane, shown }) => shown || kept.includes(pane.id))
      .toSorted((a, b) => a.pane.id - b.pane.id),
  );
  $effect(() => {
    const keep = drawn.filter(({ pane }) => kindOf(pane).keep).map(({ pane }) => pane.id);
    if (String(keep) !== String(kept)) kept = keep;
  });
  $effect(() => onKeep(kept.length > 0));
  // WebKit は、ページからページへ直に移った後だと、隠した中身にキーボードを残す。移った先にタブが無いと、そこに打ててしまう
  $effect(() => {
    // 枠の中からは、blur() では外れない
    if (!active && area?.contains(document.activeElement)) window.focus();
  });
  const percent = (part: number) => `${part * 100}%`;
  /** 画面の下に敷いたものを見せるペインがある */
  const holed = $derived(drawn.some(({ pane, shown }) => shown && kindOf(pane).bare));

  let area = $state<HTMLDivElement>();

  /** 並びを読み直した。隠している間に、ほかで変わっていることがある */
  let fresh = $state(false);
  $effect(() => (active && fresh ? untrack(tabs.watchFronts) : undefined));

  const documents = getDocuments();
  // もうどのタブも見せていないファイルの、編集の履歴などを忘れる
  $effect(() => {
    if (tabs.layout) documents.prune(task, tabs.layout.groups.flatMap(panesOf).flatMap(({ data }) => fileData(data)?.path ?? []));
  });

  const host = getHost();
  $effect(() => {
    void changes;
    if (active) void reload();
    else fresh = false;
  });
  /** 外からの操作で使うペインが替わっても、サイドバーの検索欄やファイルの一覧で打っている続きが、ターミナルに入らないようにする */
  async function reload() {
    const at = document.activeElement;
    await tabs.load();
    fresh = active;
    await tick();
    if (at instanceof HTMLElement && (at instanceof HTMLInputElement || at.closest('aside')) && at.isConnected && !area?.contains(at)) at.focus();
  }
  const before = untrack(() => called);
  $effect(() => {
    if (called !== before) untrack(() => void tabs.refocus());
  });
  onMount(() => {
    return host.onMenu((command) => {
      // ダイアログを出している間は、後ろのタブを動かさない。covered も見るのは、探す画面が、同じ知らせで先に閉じていることがあるため
      if (!active || covered || document.querySelector('dialog[open]')) return;
      const number = /^tab-(\d)$/.exec(command)?.[1];
      const side = /^focus-(left|right|up|down)$/.exec(command)?.[1];
      if (command === 'tab-new') void tabs.add();
      else if (command === 'browser-new') void tabs.add({ kind: 'browser' });
      else if (command === 'browser-split') tabs.splitFocused('right', { kind: 'browser' });
      else if (command === 'tab-next') void tabs.step(1);
      else if (command === 'tab-previous') void tabs.step(-1);
      else if (command === 'pane-close') void tabs.closeFocused();
      else if (command === 'split-right' || command === 'split-down') tabs.splitFocused(command === 'split-right' ? 'right' : 'down');
      else if (command === 'pane-zoom') tabs.zoom();
      else if (command === 'pane-equalize') void tabs.equalize();
      else if (command === 'tab-last') void tabs.pickAt(-1);
      else if (number) void tabs.pickAt(Number(number) - 1);
      else if (side) {
        const next = front && neighbor(arranged.panes, front.focused, side as Side);
        if (next !== undefined) void tabs.focus(next);
      }
    });
  });
</script>

{#if active}<TabStrip {task} {kindOf} {tabs} />{/if}
<div class={['area', { active, holed }]} bind:this={area}>
  <!-- 確認や一覧を出している間は、どこにも向けない。閉じた後に向け直すと、消えたペインではなく、次に使うペインに打てる -->
  {#each drawn as { pane, at, divided, shown } (pane.id)}
    <PaneView {task} {pane} at={tabs.zoomed === pane.id ? WHOLE : at} {divided} {shown} {kindOf} {tabs} focused={shown && fresh && front?.focused === pane.id && !tabs.closing && !tabs.picking && !covered} />
  {/each}
  {#each tabs.zoomed ? [] : arranged.borders as { split, at } (split.id)}
    <Border {split} {at} {area} {tabs} />
  {/each}
  {#if lit}
    <div class="lit" style:left={percent(lit.x)} style:top={percent(lit.y)} style:width={percent(lit.width)} style:height={percent(lit.height)}></div>
  {/if}
  {#if active && tabs.layout && !front}
    <p>{t('tab-none')}</p>
  {/if}
</div>
{#if active && tabs.closing?.unsaved.length}
  <SaveDialog {task} files={tabs.closing.unsaved} run={tabs.unsavedDone} onClose={() => tabs.closing?.unsaved.length && (tabs.closing = null)} />
{:else if active && tabs.closing}
  <CloseTabDialog title={kindOf(tabs.closing.panes[0]).title(tabs.label(tabs.closing.panes[0]))} count={tabs.closing.panes.length} others={tabs.closing.others} run={tabs.closeAsked} onClose={() => (tabs.closing = null)} />
{/if}

<style>
  .area {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    background: var(--panel-veil);
  }

  .holed {
    background: none;
  }

  /* 残す中身の大きさが変わらないように、出ているときと同じ所に隠す（35px は、タブ列の .title-row） */
  .area:not(.active) {
    position: absolute;
    inset: 35px 0 0;
    visibility: hidden;
  }

  p {
    display: grid;
    flex: 1;
    place-items: center;
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
  }

  .lit {
    position: absolute;
    /* 端末の canvas と、境目より上 */
    z-index: 4;
    box-sizing: border-box;
    border: 1px solid var(--accent);
    background: color-mix(in srgb, var(--accent) 15%, transparent);
    pointer-events: none;
  }
</style>
