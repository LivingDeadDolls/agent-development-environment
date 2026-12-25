<script lang="ts">
  import { getPanel, getTranslate, getWorkspace } from '../../app/context.ts';
  import ContextMenu from '../../components/ContextMenu.svelte';
  import Icon from '../../components/Icon.svelte';
  import { Reorder } from '../../components/reorder.svelte.ts';
  import { inOrderOf } from '../../domain/layout.ts';
  import PanelGrip from './PanelGrip.svelte';
  import type { PanelView } from './view.ts';

  /** 右のサイドパネル。上のタブで中身を選ぶ。タブは、ドラッグで並べ替え、右クリックで出すものを選べる。右上の角は、開け閉めのボタン（App.svelte）のために空けておく。 */
  let { views }: { views: PanelView[] } = $props();
  const t = getTranslate();
  const panel = getPanel();
  const workspace = getWorkspace();
  /** もう無いもの（無効にしたプラグインのものなど）を覚えていたら、先頭のもの */
  const all = $derived(inOrderOf(views, panel.order));
  const current = $derived(all.find(({ id }) => id === panel.view) ?? all.find(({ id }) => !panel.hidden.includes(id)) ?? all[0]);
  /** 隠していても、キーで出している間は、タブに出す */
  const shown = $derived(all.filter((view) => view === current || !panel.hidden.includes(view.id)));

  let strip = $state<HTMLElement>();
  /** 番号は、views の中のもの */
  const numberOf = (id: string) => views.findIndex((view) => view.id === id);
  const reorder = new Reorder(
    'x',
    () => shown.map(({ id }) => numberOf(id)),
    () => strip?.querySelectorAll('[role="tab"]') ?? [],
    (id, index) => {
      const moved = views[id].id;
      const order = shown.map((view) => view.id).filter((one) => one !== moved).toSpliced(index, 0, moved);
      // 隠しているものは、後ろに置く
      panel.arrange({ order: [...order, ...all.map((view) => view.id).filter((one) => !order.includes(one))] });
    },
  );
  function toggle(id: string) {
    const { hidden } = panel;
    // 出しているものを隠したら、隣のものを出す
    if (id === current.id && !hidden.includes(id)) panel.show(all.find((view) => view.id !== id && !hidden.includes(view.id))!.id);
    panel.arrange({ hidden: hidden.includes(id) ? hidden.filter((one) => one !== id) : [...hidden, id] });
  }
  const items = $derived(
    all.map(({ id, title }) => {
      const on = !panel.hidden.includes(id);
      // 最後の 1 つは、隠さない
      return { label: title, selected: on, onclick: () => (!on || all.filter((view) => !panel.hidden.includes(view.id)).length > 1) && toggle(id) };
    }),
  );
  /** 開いているタスクの作業フォルダは、まだできていない */
  const homeless = $derived(workspace.making !== null && workspace.making.plan.place.kind !== 'project');
  let frame: HTMLElement;
  // 中身に受け取る所が無くても（ファイルが 1 つも無いなど）、キーボードはここに来る。来ないままだと、
  // ターミナルで打っている途中に中身が現れたとき、そこから奪う。中身の $effect は、これより先に動く
  $effect(() => {
    if (panel.focused && !frame.contains(document.activeElement)) frame.focus();
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<aside bind:this={frame} aria-label={t('panel-label')} tabindex="-1" style:--width="{panel.width}px" onfocusout={() => (panel.focused = false)}>
  <div class="title-row" data-tauri-drag-region>
    <!-- 押しても、ターミナルからキーボードを奪わない -->
    <ContextMenu label={t('panel-choose')} {items}>
    <div bind:this={strip} class="tabs" role="tablist" tabindex="-1" onmousedown={(event) => event.preventDefault()} onclickcapture={reorder.swallow}>
      {#each shown as { id, title, icon } (id)}
        <button type="button" role="tab" class={reorder.classes(numberOf(id))} aria-selected={id === current.id} aria-label={title} data-tooltip={id === current.id ? undefined : title} onpointerdown={(event) => reorder.press(event, numberOf(id))} onclick={() => panel.show(id)}>
          {#if typeof icon === 'string'}<Icon name={icon} size={14} />{:else}<img src={icon.image} alt="" width="14" height="14" draggable="false" />{/if}
          {#if id === current.id}<span>{title}</span>{/if}
        </button>
      {/each}
    </div>
    </ContextMenu>
  </div>
  {#if workspace.task === null || homeless}
    <p>{homeless ? t('panel-making') : t('panel-no-task')}</p>
  {:else}
    {#key `${workspace.task} ${current.id}`}
      <current.view task={workspace.task} kind={current.id} focused={panel.focused} data={panel.data(current.id)} onData={(data) => panel.keep(current.id, data)} />
    {/key}
  {/if}
  <PanelGrip />
</aside>

<style>
  aside {
    position: relative;
    display: flex;
    flex: none;
    flex-direction: column;
    box-sizing: border-box;
    outline: none;
    /* 窓を狭めても、タブの側に 200px は残す（左の帯とサイドバーが 300px） */
    width: min(var(--width), max(200px, 100vw - 500px));
    border-inline-start: 1px solid var(--line);
    background: var(--panel-veil);
  }

  .title-row {
    box-sizing: border-box;
    padding-inline: var(--space-1) 36px;
    background: var(--bg-veil);
  }

  .tabs {
    display: flex;
    gap: 2px;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
  }

  button {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    height: 24px;
    padding-inline: var(--space-2);
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-s);
  }

  .dragged {
    opacity: 0.4;
  }

  /* 入る場所の線 */
  .before {
    box-shadow: -2px 0 var(--accent);
  }

  .after {
    box-shadow: 2px 0 var(--accent);
  }

  button:hover {
    background: color-mix(in srgb, var(--raised) 40%, transparent);
    color: var(--fg);
  }

  button[aria-selected='true'] {
    background: var(--raised);
    color: var(--fg);
  }

  p {
    display: grid;
    flex: 1;
    place-items: center;
    margin: 0;
    padding: var(--space-4);
    color: var(--muted);
    font-size: var(--text-m);
    text-align: center;
  }
</style>
