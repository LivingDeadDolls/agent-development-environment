<script lang="ts">
  import { onMount } from 'svelte';
  import { getHost, getPlugins, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import type { Tabs } from '../../app/tabs.svelte.ts';
  import Badge from '../../components/Badge.svelte';
  import { single } from '../../components/clicks.ts';
  import ContextMenu from '../../components/ContextMenu.svelte';
  import Icon from '../../components/Icon.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import Menu from '../../components/Menu.svelte';
  import type { MenuItem } from '../../components/MenuList.svelte';
  import { marks, Reorder, slotAt, type Dragging } from '../../components/reorder.svelte.ts';
  import { panesOf, sideAt, type Group, type Pane, type Side } from '../../domain/layout.ts';
  import type { KindOf } from './kind.ts';
  import TabIcon from './TabIcon.svelte';
  import TabList from './TabList.svelte';

  /**
   * タブ列。ペイン 1 つがタブ 1 つで、一緒に見せるペイン（グループ）は枠で囲む。
   * ドラッグで、並べ替える・ほかのタブに重ねるか見えているペインの端へ落としてグループにする・グループの中の表示位置を変える。
   */
  let { task, kindOf, tabs }: { task: number; kindOf: KindOf; tabs: Tabs } = $props();
  const t = getTranslate();
  const plugins = getPlugins();
  const settings = getSettings();
  /** アイコンだけにする */
  const bare = $derived(!settings.config.appearance.tab_names);
  const workspace = getWorkspace();
  function run(plugin: string, command: string, ...args: string[]) {
    // 開いたタブは外からの変更として届くので、検索欄に残っていると、続きがそこに入る（TabArea の reload）
    workspace.toTerminal();
    void plugins.port.run(plugin, command, task, args).catch((e) => (workspace.error = toMessage(e)));
  }
  const face = (icon: string | null): MenuItem['icon'] => (icon ? { image: icon } : 'plug');
  const items = (commands: typeof plugins.openers, ...args: string[]): MenuItem[] =>
    commands
      .map(({ plugin, command, title, icon, picks }) => ({
        label: title,
        icon: face(icon),
        onclick: () => run(plugin, command, ...args),
        submenu: picks?.map((pick) => ({ label: pick.title || t('settings-none'), badge: pick.label, meter: pick.meter && { ...pick.meter, label: t('meter-label', { title: pick.meter.title, text: pick.meter.text }) }, selected: pick.selected, onclick: () => run(plugin, command, ...args, pick.value) })),
      }));
  const project = $derived(workspace.board.tasks.find(({ id }) => id === task)?.project ?? null);
  $effect(() => {
    // 設定が変わると読み直されるので、選べるものと今の値も聞き直す
    void plugins.all;
    void plugins.askPicks(project);
  });
  /** プラグインごとに 1 行。1 つ目のコマンドが行そのもので、残りは、右端の「›」で横に開く */
  const openers = $derived<MenuItem[]>([
    { label: t('browser-title'), icon: 'globe', onclick: () => void tabs.add({ kind: 'browser' }) },
    ...[...new Set(plugins.openers.map(({ plugin }) => plugin))].flatMap((id): MenuItem[] => {
      const all = items(plugins.openers.filter(({ plugin }) => plugin === id));
      const [first, ...rest] = all;
      // 1 つ目が選ばせるものだと、行を押して動かせないので、まとめない
      if (!rest.length || first.submenu) return all;
      return [{ ...first, more: { label: t('tab-new-more', { name: first.label }), items: rest.map((item) => ({ ...item, icon: undefined })) } }];
    }),
    ...plugins.pages.filter(({ menu }) => menu === 'tab-new').map(({ kind, title, icon }): MenuItem => ({ label: title, icon: face(icon), onclick: () => void tabs.add({ kind }) })),
  ]);
  /** 開いたときのメニュー。開いている間に調べ直したものが届いても、行が増えたり減ったりするなら、押す行をずらさないために替えない */
  let opened = $state.raw<MenuItem[]>([]);
  const lines = (items: MenuItem[]): unknown => items.map(({ label, more, submenu }) => [label, more && lines(more.items), submenu && lines(submenu)]);
  const steady = $derived(!opened.length || JSON.stringify(lines(opened)) === JSON.stringify(lines(openers)) ? openers : opened);
  /** ショートカットで選ばれた、プラグインのコマンド。右クリックのメニューのものは、使っているタブで、メニューに出るときだけ動かす */
  const host = getHost();
  onMount(() =>
    host.onMenu((called) => {
      if (!called.includes('.') || document.querySelector('dialog[open]')) return;
      const is = ({ plugin, command }: (typeof plugins.openers)[number]) => `${plugin}.${command}` === called;
      const opener = plugins.openers.find(is);
      if (opener) return run(opener.plugin, opener.command);
      const { front } = tabs;
      const pane = front && panesOf(front).find(({ id }) => id === front.focused);
      const action = pane && plugins.actionsOf(tabs.label(pane).command).find(is);
      if (action) run(action.plugin, action.command, `${task}.${pane.id}`);
    }),
  );
  const groups = $derived(tabs.layout?.groups ?? []);
  const divided = (group: Group) => 'split' in group.root;
  const ids = (group: Group) => panesOf(group).map((pane) => pane.id);
  /** 1 つずつのタブに出すもの */
  const tabsOf = (group: Group) =>
    panesOf(group).map((pane) => {
      const [kind, label] = [kindOf(pane), tabs.label(pane)];
      const [title, badge] = [kind.title(label), tabs.badge(pane)];
      return {
        pane,
        title,
        badge,
        // アイコンだけのときの、乗せたときの説明と読み上げ
        full: badge ? `${title} ${badge}` : title,
        command: label.command,
        icon: kind.icon,
        passing: kind.passing,
        status: tabs.status(pane),
        message: tabs.message(pane),
        active: group.id === tabs.layout?.active && pane.id === group.focused,
      };
    });
  const sections = $derived(groups.map((group) => ({ group, entries: tabsOf(group) })));

  let row: HTMLDivElement;
  let strip: HTMLDivElement;
  /** タブが入りきらない */
  let crowded = $state(false);
  const measure = () => {
    const now = strip.scrollWidth > strip.clientWidth + 1;
    // 一覧ごと消える前に閉じて、フォーカスを戻す
    if (crowded && !now) row.querySelector<HTMLElement>(':scope > :popover-open')?.hidePopover();
    crowded = now;
  };
  $effect(() => {
    // 名前が変わると、並びの大きさは同じでも、中身の幅が変わる
    void sections;
    measure();
  });
  $effect(() => {
    const resized = new ResizeObserver(measure);
    resized.observe(strip);
    return () => resized.disconnect();
  });
  /** つかんだタブ */
  let held = 0;
  /** グループの中で動かしているタブ。グループごと動かしているときは null */
  let inside = $state.raw<Dragging | null>(null);
  const reorder = new Reorder(
    'x',
    () => groups.map((group) => group.id),
    () => row.querySelectorAll('.group'),
    (group, index) => void tabs.move(group, index),
    { over, drop, leave },
  );

  /**
   * タブ列の上なら、並べ替え。ほかのグループのタブの真ん中に重ねたら、その右に並べる。ペインの上なら、端のときだけ、そこへ落とせる。
   * 分割したグループのタブは、枠の中と、そのグループのペインの上にいる間は、1 つだけで動く。
   */
  function over({ clientX, clientY }: PointerEvent, id: number): boolean {
    leave();
    const under = document.elementFromPoint(clientX, clientY);
    const frame = row.querySelector<HTMLElement>(`[data-group="${id}"]`);
    const alone = !!frame && groups.some((group) => group.id === id && divided(group));
    const inRow = row.contains(under);
    if (alone && inRow) {
      const { left, right } = frame.getBoundingClientRect();
      if (left <= clientX && clientX <= right) {
        const others = [...frame.querySelectorAll<HTMLElement>('.tab')].filter((el) => Number(el.dataset.tab) !== held);
        inside = { id: held, index: slotAt('x', others, clientX) };
        return true;
      }
    }
    const tab = under?.closest<HTMLElement>('[data-tab]');
    if (tab && !frame?.contains(tab)) {
      const { left, width } = tab.getBoundingClientRect();
      if (sideAt((clientX - left) / width, 0.5) === null) {
        tabs.dropAt = { pane: Number(tab.dataset.tab), side: 'right' };
        return true;
      }
    }
    const target = under?.closest<HTMLElement>('[data-pane]');
    // 見えているペインは、前に出ているグループのもの
    const own = id === tabs.layout?.active;
    if (target && own && alone) inside = { id: held, index: null };
    // 自分自身の隣には落とせない
    if (target && (own ? alone && Number(target.dataset.pane) !== held : true)) {
      const { left, top, width, height } = target.getBoundingClientRect();
      const side = sideAt((clientX - left) / width, (clientY - top) / height);
      if (side) tabs.dropAt = { pane: Number(target.dataset.pane), side };
    }
    return !inRow;
  }

  /** 最後にマウスが動いた場所 */
  let spot = '';
  /** 乗せたタブのペインに印を出す（TabArea）。押している間と、押した後は出さない */
  function point({ target, buttons, clientX, clientY }: PointerEvent) {
    // 幅が変わったり列が送られたりすると、WebKit は、止まっているマウスの下に来たタブも知らせる
    if (spot === `${clientX},${clientY}`) return;
    const tab = (target as Element).closest<HTMLElement>('[data-tab]');
    tabs.pointed = tab && !buttons ? Number(tab.dataset.tab) : null;
  }

  function drop(group: number) {
    const { dropAt } = tabs;
    if (inside && inside.index !== null) void tabs.movePane(inside.id, inside.index);
    else if (inside && dropAt) void tabs.placeBeside(inside.id, dropAt.pane, dropAt.side);
    else if (dropAt) void tabs.merge(group, dropAt.pane, dropAt.side);
  }

  function leave() {
    tabs.dropAt = null;
    inside = null;
  }

  const sides = (act: (side: Side) => void): MenuItem[] => [
    { label: t('side-right'), icon: 'panel-right', onclick: () => act('right') },
    { label: t('side-left'), icon: 'panel-left', onclick: () => act('left') },
    { label: t('side-down'), icon: 'panel-down', onclick: () => act('down') },
    { label: t('side-up'), icon: 'panel-up', onclick: () => act('up') },
  ];
  const menu = (group: Group, pane: Pane, command: string | null): MenuItem[] => [
    { label: t('tab-split'), icon: 'split-right', submenu: sides((side) => tabs.split(pane.id, side)) },
    ...(divided(group)
      ? ([
          { label: t('pane-place'), icon: 'move', submenu: sides((side) => tabs.place(pane.id, side)) },
          { label: t('pane-detach'), icon: 'box-out', onclick: () => tabs.detach(pane.id) },
        ] satisfies MenuItem[])
      : []),
    ...items(plugins.actionsOf(command), `${task}.${pane.id}`).map((item, i) => ({ ...item, lined: i === 0 })),
    { label: t('pane-close'), icon: 'close', lined: true, onclick: () => tabs.closePane(pane) },
    ...(groups.length > 1 || divided(group) ? [{ label: t('pane-close-others'), icon: 'close', onclick: () => tabs.closeOthers(pane) } satisfies MenuItem] : []),
    ...(divided(group) ? [{ label: t('group-close'), icon: 'close', onclick: () => tabs.closeGroup(group) } satisfies MenuItem] : []),
  ];

  /** 名前が後から届くと、幅が変わって、見える所から外れる */
  const titles = $derived(sections.flatMap(({ entries }) => entries).flatMap(({ title, badge }) => [title, badge]).join('\n'));
  /** 前に出ているタブを、手で送って見えなくした。その間は、名前や並びが変わっても、列を戻さない */
  let away = false;
  const reveal = (el: HTMLElement) => {
    const show = () => el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    away = false;
    show();
    $effect(() => {
      // 数のボタンが出入りすると、列の幅が変わる。名前を出すかを替えると、タブの幅が変わる
      void [titles, crowded, bare];
      // 窓を広げて全部入ったときなど、送らなくても、また見えていることがある
      away &&= hidden();
      if (!away) show();
    });
  };
  const hidden = () => {
    const [tab, box] = [strip.querySelector('.active'), strip].map((el) => el?.getBoundingClientRect());
    return !!tab && !!box && (tab.left < box.left - 1 || tab.right > box.right + 1);
  };

  const close = single((pane: Pane) => void tabs.closePane(pane));
</script>

<svelte:window onpointermove={({ clientX, clientY }) => (spot = `${clientX},${clientY}`)} />

<!-- 空いている所をつかむと、窓が動く -->
<div class="title-row" data-tauri-drag-region bind:this={row}>
  <!-- 押しても、ターミナルからキーボードを奪わない -->
  <div
    bind:this={strip}
    class="strip"
    role="tablist"
    tabindex="-1"
    onmousedown={(event) => event.preventDefault()}
    onscroll={() => (away = hidden())}
    onpointerover={point}
    onpointerdown={() => (tabs.pointed = null)}
    onpointerleave={() => (tabs.pointed = null)}
  >
    {#each sections as { group, entries } (group.id)}
      <div
        class={['group', { framed: divided(group), front: group.id === tabs.layout?.active }, !inside && reorder.classes(group.id)]}
        role="presentation"
        data-group={group.id}
        onpointerdown={(event) => (event.target as Element).closest('.tab') && reorder.press(event, group.id)}
        onclickcapture={reorder.swallow}
      >
        {#each entries as { pane, title, badge, full, command, icon, passing, status, message, active } (pane.id)}
          <ContextMenu label={t('tab-menu', { tab: title })} items={menu(group, pane, command)}>
            <!-- 閉じるボタンはタブの外に置く。中に置くと、WebKit の読み上げの操作でタブを押したときに、閉じるほうが押される -->
            <div class={['tab', { active, bare, target: tabs.dropAt?.pane === pane.id }, inside && ids(group).includes(inside.id) && marks(inside, ids(group), pane.id)]} role="presentation" data-tab={pane.id} {@attach active && reveal} onpointerdown={() => (held = pane.id)}>
              <button type="button" role="tab" aria-selected={active} data-tooltip={bare ? full : undefined} onclick={() => tabs.pick(pane.id)}>
                <TabIcon {icon} {command} {status} {message} corner={bare} size={bare ? 16 : 13} /><span class={['name', { passing }]} data-tooltip={title}>{bare ? full : title}</span>{#if badge && !bare}<Badge text={badge} />{/if}
              </button>
              <!-- アイコンだけのときは、押し間違えないように、右クリックのメニューと ⌘W で閉じる -->
              <button type="button" class="close" hidden={bare} aria-label={t('tab-close', { tab: title })} data-tooltip={t('tab-close', { tab: title })} onpointerdown={(event) => event.stopPropagation()} onclick={(event) => close(event, pane)}>
                <Icon name="close" size={12} />
              </button>
            </div>
          </ContextMenu>
        {/each}
      </div>
    {/each}
  </div>
  <IconButton icon="plus" label={t('tab-new')} onclick={() => tabs.add()} />
  <Menu icon="chevron-down" label={t('tab-new-other')} items={steady} onopen={() => {
        opened = openers;
        void plugins.askPicks(project);
      }} />
  {#if crowded}<TabList {kindOf} {tabs} />{/if}
</div>

<style>
  .title-row {
    gap: var(--space-1);
    min-width: 0;
    padding-inline: var(--lights) var(--space-2);
    background: var(--bg-veil);
  }

  .strip {
    display: flex;
    flex: 0 1 auto;
    gap: var(--space-1);
    align-items: center;
    align-self: stretch;
    min-width: 0;
    padding-inline: var(--space-1);
    overflow-x: auto;
    scrollbar-width: none;
  }

  .group {
    position: relative;
    display: flex;
    flex: none;
    gap: 2px;
    box-sizing: border-box;
    /* 右の「+」（IconButton）と同じ高さ */
    height: 24px;
  }

  .framed {
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
  }

  .framed.front {
    border-color: color-mix(in srgb, var(--fg) 15%, var(--line));
    background: var(--raised);
  }

  .tab {
    position: relative;
    display: flex;
    flex: none;
    align-items: center;
    padding-inline-end: var(--space-1);
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-s);
  }

  .tab:hover {
    background: color-mix(in srgb, var(--raised) 40%, transparent);
    color: var(--fg);
  }

  .active,
  .active:hover {
    background: var(--raised);
    color: var(--fg);
  }

  /* 枠の中は、もう .active と同じ色で塗ってある */
  .framed .active,
  .framed .active:hover {
    background: color-mix(in srgb, var(--fg) 12%, var(--raised));
  }

  /* ここで放すと、このタブと同じグループになる */
  .target {
    outline: 1px solid var(--accent);
    outline-offset: -1px;
  }

  .dragged {
    opacity: 0.4;
  }

  /* ドラッグしたものが入る場所 */
  .before::before,
  .after::after {
    position: absolute;
    inset-block: 0;
    width: 2px;
    background: var(--accent);
    content: '';
  }

  .before::before {
    inset-inline-start: -3px;
  }

  .after::after {
    inset-inline-end: -3px;
  }

  [role='tab'] {
    display: flex;
    gap: var(--space-1);
    align-items: center;
    align-self: stretch;
    padding-inline: var(--space-2) var(--space-1);
  }

  .name {
    overflow: hidden;
    max-width: 200px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .passing {
    font-style: italic;
  }

  .bare {
    padding: 0;
  }

  .bare [role='tab'] {
    padding-inline: var(--space-2);
  }

  /* 読み上げには残す */
  .bare .name {
    position: absolute;
    width: 1px;
    clip-path: inset(50%);
  }

  .close:not([hidden]) {
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    border-radius: var(--radius-s);
    color: var(--muted);
    opacity: 0.6;
  }

  .close:hover {
    background: var(--line);
    color: var(--fg);
    opacity: 1;
  }
</style>
