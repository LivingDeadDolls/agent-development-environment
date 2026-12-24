<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { getDocuments, getHost, getOpenTabs, getTranslate } from '../../app/context.ts';
  import { fileData } from '../../domain/document.ts';
  import { arrange, half, panesOf } from '../../domain/layout.ts';
  import Border from './Border.svelte';
  import CloseTabDialog from './CloseTabDialog.svelte';
  import type { KindOf } from './kind.ts';
  import PaneView from './PaneView.svelte';
  import SaveDialog from './SaveDialog.svelte';
  import TabStrip from './TabStrip.svelte';

  /** タスクのタブと分割。タスクごとに作り直す。changes が増えたら、ほかで並びが変わったので、読み直す。called が増えたら、キーボードを向け直す。covered は、上にダイアログを出している間。 */
  let { task, kindOf, changes, called, covered }: { task: number; kindOf: KindOf; changes: number; called: number; covered: boolean } = $props();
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
  /** 番号の順に描く。画面の順だと、位置を変えたときに要素が並べ直され、使っているターミナルからキーボードが外れる */
  const drawn = $derived(arranged.panes.toSorted((a, b) => a.pane.id - b.pane.id));
  const percent = (part: number) => `${part * 100}%`;

  let area = $state<HTMLDivElement>();

  onMount(() => tabs.watchFronts());

  const documents = getDocuments();
  // もうどのタブも見せていないファイルの、編集の履歴などを忘れる
  $effect(() => {
    if (tabs.layout) documents.prune(task, tabs.layout.groups.flatMap(panesOf).flatMap(({ data }) => fileData(data)?.path ?? []));
  });

  const host = getHost();
  $effect(() => {
    void changes;
    void reload();
  });
  /** 外からの操作で使うペインが替わっても、サイドバーの検索欄やファイルの一覧で打っている続きが、ターミナルに入らないようにする */
  async function reload() {
    const at = document.activeElement;
    await tabs.load();
    await tick();
    if (at instanceof HTMLElement && (at instanceof HTMLInputElement || at.closest('aside')) && at.isConnected && !area?.contains(at)) at.focus();
  }
  const before = untrack(() => called);
  $effect(() => {
    if (called !== before) untrack(() => void tabs.refocus());
  });
  /**
   * 次のタブ・前のタブ。メニューにもあるが、このキーは WebKit からメニューへ戻らない。
   * ターミナルにも渡さない（Tab と Shift+Tab として送られ、Claude Code では許可の仕方が変わる）
   */
  function onkeydowncapture(event: KeyboardEvent) {
    if (event.key !== 'Tab' || !event.ctrlKey || document.querySelector('dialog[open]')) return;
    event.preventDefault();
    event.stopPropagation();
    void tabs.step(event.shiftKey ? -1 : 1);
  }
  onMount(() => {
    return host.onMenu((command) => {
      // ダイアログを出している間は、後ろのタブを動かさない
      if (document.querySelector('dialog[open]')) return;
      if (command === 'tab-new') void tabs.add();
      else if (command === 'tab-next') void tabs.step(1);
      else if (command === 'tab-previous') void tabs.step(-1);
      else if (command === 'pane-close') void tabs.closeFocused();
      else if (command === 'split-right' || command === 'split-down') tabs.splitFocused(command === 'split-right' ? 'right' : 'down');
      else if (command === 'pane-zoom') tabs.zoom();
      else if (command === 'pane-equalize') void tabs.equalize();
    });
  });
</script>

<svelte:window {onkeydowncapture} />
<TabStrip {task} {kindOf} {tabs} />
<div class="area" bind:this={area}>
  <!-- 確認や一覧を出している間は、どこにも向けない。閉じた後に向け直すと、消えたペインではなく、次に使うペインに打てる -->
  {#each drawn as { pane, at } (pane.id)}
    <PaneView {task} {pane} at={tabs.zoomed === pane.id ? WHOLE : at} {kindOf} {tabs} focused={front?.focused === pane.id && !tabs.closing && !tabs.picking && !covered} />
  {/each}
  {#each tabs.zoomed ? [] : arranged.borders as { split, at } (split.id)}
    <Border {split} {at} {area} {tabs} />
  {/each}
  {#if lit}
    <div class="lit" style:left={percent(lit.x)} style:top={percent(lit.y)} style:width={percent(lit.width)} style:height={percent(lit.height)}></div>
  {/if}
  {#if tabs.layout && !front}
    <p>{t('tab-none')}</p>
  {/if}
</div>
{#if tabs.closing?.unsaved.length}
  <SaveDialog {task} files={tabs.closing.unsaved} run={tabs.unsavedDone} onClose={() => tabs.closing?.unsaved.length && (tabs.closing = null)} />
{:else if tabs.closing}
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
