<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { scopeLabel } from '../../../app/change-label.ts';
  import { getChanges, getDiffs, getFiles, getFormat, getHost, getReviews, getSettings, getTerminals, getTranslate, getWorkspace } from '../../../app/context.ts';
  import type { DiffView, FileDiff } from '../../../app/diffs.svelte.ts';
  import { listed } from '../../../app/listed.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import ContextMenu from '../../../components/ContextMenu.svelte';
  import FileCounts from '../../../components/FileCounts.svelte';
  import Icon from '../../../components/Icon.svelte';
  import IconButton from '../../../components/IconButton.svelte';
  import MenuList, { type MenuItem } from '../../../components/MenuList.svelte';
  import { holdPlace, nearbyIn, type Nearby } from '../../../components/nearby.ts';
  import { amounts, samePath, sortOf, type Commit } from '../../../domain/changes.ts';
  import { changesIn, diffData, sameScope, type Scope } from '../../../domain/patch.ts';
  import { hitsIn, placeOf, type Note } from '../../../domain/review.ts';
  import DiffFind from './DiffFind.svelte';
  import DiffTree from './DiffTree.svelte';
  import FileSection from './FileSection.svelte';
  import NotesMenu from './NotesMenu.svelte';

  /** 差分のペイン。変わったファイルを、1 つの画面に続けて見せる。 */
  let { task, data, focused, onData }: { task: number; data: unknown; focused: boolean; onData: (data: unknown) => void } = $props();
  const t = getTranslate();
  const format = getFormat();
  const settings = getSettings();
  const folder = getFiles();
  const store = getDiffs();
  const terminals = getTerminals();
  const workspace = getWorkspace();
  const host = getHost();
  const changes = untrack(() => getChanges().of(task));
  const review = untrack(() => getReviews().of(task));
  const id = $props.id();
  /** ファイルの見出しの高さ（px）。FileSection の CSS と同じ */
  const HEADER = 30;

  const at = $derived(diffData(data));
  let view = $state.raw<DiffView>(untrack(() => store.of(task, at.scope)));
  const { split, wrap, spaces, tests, files: beside } = $derived(settings.config.changes);
  /** 見せるファイル。一覧から選んで開いたものは、隠している種類でも見せる */
  const files = $derived(tests ? view.files : view.files.filter(({ file, forced }) => sortOf(file.path) !== 'test' || file.path === at.path || forced));
  const font = $derived(settings.config.terminal.font);
  const size = $derived(settings.config.terminal.font_size);
  const height = $derived(Math.round(size * 1.5));

  let box = $state<HTMLElement>();
  let content = $state<HTMLElement>();
  let nearby = $state.raw<Nearby>();
  const sections: Record<string, ReturnType<typeof FileSection>> = $state({});
  /** 「次の変更箇所」で来た所 */
  let spot = $state.raw<{ key: string; row: number | null } | null>(null);
  const parts = $derived(amounts(files.map(({ file }) => file)));
  const added = $derived(parts.reduce((all, one) => all + one.added, 0));
  const deleted = $derived(parts.reduce((all, one) => all + one.deleted, 0));
  const sorts = $derived({ code: t('diff-sort-code'), test: t('diff-sort-test'), generated: t('diff-sort-generated') });
  /** 種類ごとの内訳。1 種類だけなら、出さない */
  const detail = $derived(parts.length > 1 ? listed(parts.map(({ sort, added, deleted }) => t('diff-sort-amount', { sort: sorts[sort], added, deleted }))) : undefined);

  onMount(() => changes.follow());
  // 範囲が替わったら、その範囲で見ていた所に戻る
  $effect.pre(() => {
    const { scope } = at;
    untrack(() => {
      if (!sameScope(view.scope, scope)) {
        view = store.of(task, scope);
        spot = null;
      }
      void view.load(null);
    });
  });
  $effect(() => {
    if (!box || !content) return;
    const { nearby: watch, stop } = nearbyIn(box);
    nearby = watch;
    const { stop: release } = holdPlace(box, content, HEADER);
    return () => {
      stop();
      release();
    };
  });
  // 前に見ていた所に戻す
  $effect(() => {
    const now = view;
    void tick().then(() => box && (box.scrollTop = now.scroll));
  });
  // 作業フォルダが変わったら、読み直す
  let round = untrack(() => changes.round);
  $effect(() => {
    if (changes.round === round) return;
    round = changes.round;
    untrack(() => void view.load(changes.touched));
  });
  let spaced = untrack(() => spaces);
  $effect(() => {
    if (spaces === spaced) return;
    spaced = spaces;
    untrack(() => view.refresh());
  });
  $effect(() => void view.locate(review));
  // 一覧でファイルを押した。変わったばかりで、まだ読んでいないものなら、読んでから
  $effect(() => {
    const [now, wanted] = [view, at];
    untrack(() => goto(wanted.path) || void now.load(null).then(() => at === wanted && goto(wanted.path)));
  });
  /** ファイルへ移る。無ければ false */
  function goto(path: string | null | undefined): boolean {
    const one = view.files.find(({ file }) => file.path === path);
    if (!one) return !path;
    one.folded = false;
    one.wanted = !one.patch;
    void tick().then(() => sections[one.key]?.show());
    return true;
  }
  $effect(() => {
    // もう中にいれば、そのまま（メモを書く欄を押して、ここに来たなど）
    if (focused && !box?.contains(document.activeElement)) box?.focus({ preventScroll: true });
  });

  /** 前か次の変更箇所へ。折りたたんだファイルは飛ばす */
  async function step(by: 1 | -1) {
    const open = files.filter((one) => !one.folded && !one.large);
    const top = topRow();
    const from = open.findIndex(({ key }) => key === (spot?.key ?? top.key));
    // 送ってあれば、見えている一番上の行から
    let [i, row] = [Math.max(from, 0), spot ? (spot.row ?? -1) : by === 1 ? top.row - 1 : top.row];
    for (; open[i]; i += by, row = by === 1 ? -1 : Infinity) {
      const one = open[i]!;
      const all = changesIn(await rowsOf(one));
      const next = by === 1 ? all.find((start) => start > row) : all.findLast((start) => start < row);
      if (next === undefined && (all.length || spot?.key === one.key)) continue;
      spot = { key: one.key, row: next ?? null };
      if (next === undefined) sections[one.key]?.show();
      else await sections[one.key]?.reveal(next);
      return;
    }
  }

  /** 検索の欄を出している */
  let finding = $state(false);
  let finder = $state<ReturnType<typeof DiffFind>>();
  let typed = $state('');
  const word = $derived(finding ? typed.trim().toLowerCase() : '');
  /** 見つかった行。ファイルの順 */
  let hits = $state.raw<{ key: string; row: number }[]>([]);
  const hit = $derived(spot ? hits.findIndex(({ key, row }) => key === spot!.key && row === spot!.row) + 1 : 0);
  onMount(() =>
    host.onMenu((command) => {
      if (command !== 'find' || !focused || document.querySelector('dialog[open]')) return;
      if (finding) finder?.focus();
      finding = true;
    }),
  );
  /** 全部のファイルから探す。まだ読んでいないものは、読んでから（大きいものは、開いてある分だけ） */
  async function seek(): Promise<void> {
    const wanted = word;
    await Promise.all(files.filter((one) => !one.patch && !one.large).map((one) => view.want(one)));
    await tick();
    if (wanted === word) hits = files.flatMap(({ key }) => hitsIn(sections[key]?.now() ?? [], word).map((row) => ({ key, row })));
  }
  // 打ち終えてから探す
  $effect(() => {
    if (!word) return void (hits = []);
    const timer = setTimeout(() => void seek().then(async () => void (hits.length && (await move(1, true)))), 200);
    return () => clearTimeout(timer);
  });
  /** 次か前の、見つかった行へ。here なら、今いる行も含めて */
  async function move(by: 1 | -1, here = false): Promise<void> {
    // 差分が読み直されて、行がずれていることがある
    if (!here) await seek();
    const order = new Map(files.map(({ key }, i) => [key, i]));
    const at = spot ? { file: order.get(spot.key) ?? 0, row: spot.row ?? -1 } : { file: order.get(topRow().key ?? '') ?? 0, row: topRow().row - 1 };
    const after = ({ key, row }: { key: string; row: number }) => order.get(key)! - at.file || row - at.row;
    const next = by === 1 ? (hits.find((one) => (here ? after(one) >= 0 : after(one) > 0)) ?? hits[0]) : (hits.findLast((one) => after(one) < 0) ?? hits.at(-1));
    const one = files.find(({ key }) => key === next?.key);
    if (!next || !one) return;
    one.folded = false;
    spot = { key: next.key, row: next.row };
    await sections[next.key]?.reveal(next.row);
  }
  function endFind() {
    finding = false;
    box?.focus({ preventScroll: true });
  }

  /** 見ているファイル。横の木に出す */
  let seen = $state<string | null>(null);
  let waiting = 0;
  /** 木で押したばかり。終わりのほうのファイルは一番上まで来ないので、自分で送るまで、押したものを指しておく */
  let pinned = false;
  function pick(path: string) {
    goto(path);
    [seen, pinned] = [path, true];
  }
  function look() {
    if (!beside || pinned) return;
    cancelAnimationFrame(waiting);
    waiting = requestAnimationFrame(() => (seen = files.find(({ key }) => key === topRow().key)?.file.path ?? null));
  }
  $effect(() => {
    void [beside, files];
    untrack(look);
  });

  /** 差分の行。まだ読んでいなければ、読んで待つ */
  async function rowsOf(one: FileDiff) {
    if (!one.patch) await view.want(one);
    await tick();
    return sections[one.key]?.now() ?? [];
  }

  /** 一番上に見えているファイルと、その中の行。行が見えていなければ 0 */
  function topRow(): { key: string | undefined; row: number } {
    const top = (box?.getBoundingClientRect().top ?? 0) + HEADER;
    const below = (el: Element) => el.getBoundingClientRect().bottom > top + 1;
    const section = [...(content?.querySelectorAll<HTMLElement>('section') ?? [])].find(below);
    const row = [...(section?.querySelectorAll<HTMLElement>('[data-row]') ?? [])].find(below);
    return { key: view.files.find(({ file }) => file.path === section?.dataset.path)?.key, row: Number(row?.dataset.row ?? 0) };
  }

  function onkeydown(event: KeyboardEvent) {
    if (!focused) return;
    // 今いる変更箇所に、メモを付ける
    if (event.key === 'Enter' && event.target === box && spot?.row != null) sections[spot.key]?.comment(spot.row);
    else if (event.key === 'F7') void step(event.shiftKey ? -1 : 1);
    else return;
    event.preventDefault();
  }

  /** メモのある所を見せる。この範囲に無ければ、ファイルを開く */
  async function showNote(note: Note) {
    const one = view.files.find(({ file }) => samePath(file.path, note.path)) ?? view.files.find(({ file }) => file.old && samePath(file.old, note.path));
    if (!one) return openFile(note.path, placeOf(note, view.places)?.[0] ?? note.from);
    one.folded = false;
    one.forced = true;
    // 隠していたテストなら、ここで出る
    await tick();
    await rowsOf(one);
    await sections[one.key]?.showNote(note);
  }

  const base = $derived(changes.now?.base?.name ?? null);
  let commits = $state.raw<Commit[]>([]);
  /** メニューを開くときに聞く。起点から進んだものが無ければ、最近のもの */
  async function ask() {
    const own = base ? await changes.port.commits(task, base, 'HEAD').catch(() => []) : [];
    commits = own.length ? own : await changes.port.commits(task, null, 'HEAD').catch(() => []);
  }
  const choose = (scope: Scope) => onData({ scope, path: null, turn: at.turn });
  const scopes = $derived.by((): MenuItem[] => {
    const one = (scope: Scope) => ({ label: scopeLabel(t, scope, base), selected: sameScope(scope, at.scope), onclick: () => choose(scope) });
    const items: MenuItem[] = [one({ kind: 'uncommitted' }), one({ kind: 'staged' }), one({ kind: 'unstaged' })];
    if (base || at.scope.kind === 'branch') items.push({ ...one({ kind: 'branch', base: null }), lined: true }, one({ kind: 'committed', base: null }));
    if (commits.length)
      items.push({
        label: t('diff-scope-commits'),
        submenu: commits.map(({ id, subject }) => ({ label: `${id.slice(0, 7)} ${subject}`, selected: at.scope.kind === 'commit' && at.scope.id === id, onclick: () => choose({ kind: 'commit', id }) })),
      });
    return items;
  });
  const set = (change: Partial<typeof settings.config.changes>) => void settings.set('changes', change);
  const fold = (folded: boolean) => files.forEach((one) => (one.folded = folded));
  const views = $derived<MenuItem[]>([
    { label: t('diff-inline'), selected: !split, onclick: () => set({ split: false }) },
    { label: t('diff-split'), selected: split, onclick: () => set({ split: true }) },
    // 左右に並べるときは、いつも折り返す
    ...(split ? [] : [{ label: t('diff-wrap'), selected: wrap, lined: true, onclick: () => set({ wrap: !wrap }) }]),
    { label: t('diff-spaces'), selected: !spaces, lined: split, onclick: () => set({ spaces: !spaces }) },
    { label: t('diff-tests'), selected: !tests, onclick: () => set({ tests: !tests }) },
    { label: t('diff-beside'), selected: beside, lined: true, onclick: () => set({ files: !beside }) },
    { label: t('diff-fold-all'), lined: true, onclick: () => fold(true) },
    { label: t('diff-unfold-all'), onclick: () => fold(false) },
  ]);

  /** ファイルの見出しのほかでは、メニューを出さない */
  function oncontextmenu(event: MouseEvent) {
    if ((event.target as Element).closest('header')) return;
    event.preventDefault();
    event.stopPropagation();
  }

  function openFile(path: string, line?: number) {
    const now = changes.now;
    if (!now) return;
    void terminals.openLink(task, 0, `${now.top}/${path}`, line ? [line] : []).catch((e) => (workspace.error = toMessage(e)));
  }

  /** 開いて、変わった所を見ながら直す。作業フォルダの外にあるものは、絶対パスで渡す */
  function edit(path: string, line: number) {
    const now = changes.now;
    if (!now) return;
    const place = path.startsWith(now.prefix) ? path.slice(now.prefix.length) : `${now.top}/${path}`;
    void folder.port.show(task, place, { line, column: 0, changes: true }, false).catch((e) => (workspace.error = toMessage(e)));
  }

  /** 右クリックしたファイル */
  let pointed = $state.raw<FileDiff | null>(null);
  const menu = $derived.by((): MenuItem[] => {
    const file = pointed?.file;
    const now = changes.now;
    if (!file || !now) return [];
    const items: MenuItem[] = [];
    if (file.kind !== 'deleted' && !file.submodule) items.push({ label: t('change-open-file'), onclick: () => openFile(file.path) });
    items.push({ label: t('file-copy-path'), onclick: () => host.copy(`${now.top}/${file.path}`) }, { label: t('file-copy-relative'), onclick: () => host.copy(file.path) });
    return items;
  });
</script>

<svelte:window {onkeydown} />
<div class="bar">
  <button type="button" class="scope" popovertarget="{id}-scope" aria-haspopup="menu" aria-label="{t('diff-scope')}: {scopeLabel(t, at.scope, base)}" onpointerdowncapture={(event) => event.preventDefault()} onclick={ask}>
    <span>{scopeLabel(t, at.scope, base)}</span><Icon name="chevron-down" size={11} />
  </button>
  <MenuList id="{id}-scope" label={t('diff-scope')} items={scopes} />
  {#if view.files.length}<small>{t('diff-files', { count: files.length })}</small><span data-tooltip={detail}><FileCounts {added} {deleted} /></span>{/if}
  <span class="space"></span>
  <NotesMenu {review} places={view.places} onShow={(note) => void showNote(note)} />
  <IconButton icon="arrow-up" label={t('diff-previous')} disabled={!view.files.length} onclick={() => void step(-1)} />
  <IconButton icon="arrow-down" label={t('diff-next')} disabled={!view.files.length} onclick={() => void step(1)} />
  <IconButton icon="split-right" label={split ? t('diff-inline') : t('diff-split')} aria-pressed={split} onclick={() => set({ split: !split })} />
  <IconButton icon="more" label={t('diff-menu')} popovertarget="{id}-view" aria-haspopup="menu" />
  <MenuList id="{id}-view" label={t('diff-menu')} items={views} />
</div>
{#if view.error}
  <p role="alert">{format(view.error.key, view.error.args)}</p>
{:else}
  {#if finding}<DiffFind bind:this={finder} bind:text={typed} found={{ count: hits.length, index: hit }} onStep={(by) => void move(by)} onClose={endFind} />{/if}
  <div class="body">
  {#if beside && files.length}<DiffTree {files} current={seen} onShow={pick} />{/if}
  <ContextMenu label={pointed ? t('file-menu', { file: pointed.file.path }) : t('diff-menu')} items={menu}>
    <!-- 押しただけで、上下のキーで送れるように、枠がキーボードを受け取る -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      bind:this={box}
      class="box"
      role="region"
      aria-label={scopeLabel(t, at.scope, base)}
      tabindex="-1"
      style:font-family="{font && `'${font}', `}Menlo, 'Terminal CJK', monospace"
      style:font-size="{size}px"
      onscroll={() => {
        view.scroll = box?.scrollTop ?? 0;
        look();
      }}
      onwheel={() => {
        spot = null;
        pinned = false;
      }}
      {oncontextmenu}
    >
      <div bind:this={content}>
        {#if nearby}
          {#each files as diff (diff.key)}
            <FileSection bind:this={sections[diff.key]} {view} {review} {diff} {split} {wrap} {height} {nearby} {word} current={spot?.key === diff.key ? spot.row : null} onmenu={() => (pointed = diff)} onEdit={(line) => edit(diff.file.path, line)} />
          {/each}
        {/if}
      </div>
      {#if view.more}<p>{t('file-tree-more', { count: view.more })}</p>{/if}
    </div>
  </ContextMenu>
  </div>
  {#if view.loaded && !view.files.length}<p class="none">{t('diff-none')}</p>{/if}
{/if}

<style>
  .bar {
    display: flex;
    flex: none;
    gap: var(--space-2);
    align-items: center;
    height: 32px;
    padding-inline: var(--space-2) var(--space-1);
    border-block-end: 1px solid var(--line);
  }

  .scope {
    display: flex;
    gap: var(--space-1);
    align-items: center;
    min-width: 0;
    height: 24px;
    padding-inline: var(--space-2);
    border-radius: var(--radius-s);
    font-size: var(--text-m);
  }

  .scope:hover {
    background: var(--raised);
  }

  .scope > :global(svg) {
    flex: none;
  }

  .scope span,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  small {
    color: var(--muted);
    font-size: var(--text-s);
  }

  .space {
    flex: 1;
  }

  .bar > :global(button) {
    margin-inline: -3px;
  }

  .body {
    display: flex;
    flex: 1;
    min-height: 0;
  }

  .box {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    min-height: 0;
    outline: none;
  }

  p {
    margin: 0;
    padding: var(--space-4);
    color: var(--muted);
    font-size: var(--text-m);
    text-align: center;
  }

  .none {
    position: absolute;
    inset: 32px 0 0;
    display: grid;
    place-items: center;
    pointer-events: none;
  }
</style>
