<script lang="ts" module>
  import type { Status } from '../domain/layout.ts';
  import type { IconName } from './icons.ts';

  /** 選べるもの 1 つ。 */
  export interface PickRow {
    /** ほかの行と重ならないもの */
    id: string;
    label: string;
    /** 名前の後ろに薄く出すもの（場所など） */
    detail?: string;
    /** 表のアイコンか、画像の URL か、プロジェクトの画像（無ければ、名前の頭文字） */
    icon: IconName | { image: string } | { project: string; image: string | null };
    status?: { status: Status; label: string } | null;
    /** 色の見本 */
    colors?: string[];
    /** 同じことをするキー（⌘T など） */
    keys?: string | null;
    /** 選ぶと閉じずに、続けて選ぶものを出す */
    deeper?: boolean;
  }

  export interface PickGroup<R> {
    /** 見出し。空なら出さない */
    title: string;
    rows: R[];
  }
</script>

<script lang="ts" generics="R extends PickRow">
  import { onMount, type Snippet } from 'svelte';
  import { dropSecond } from './clicks.ts';
  import Icon from './Icon.svelte';
  import IconButton from './IconButton.svelte';
  import ProjectImage from './ProjectImage.svelte';
  import StatusMark from './StatusMark.svelte';
  import Swatches from './Swatches.svelte';

  /** 打って探し、1 つを選ぶ画面。置くと開く。何を出すかは、使う側が value から決める。 */
  interface Props {
    /** 入力欄の、読み上げの名前。空のときに薄く出す文字にもなる */
    label: string;
    /** 空のときに薄く出す文字が、label と違うなら */
    hint?: string;
    value: string;
    groups: PickGroup<R>[];
    /** 1 つも無いときの文 */
    none: string;
    /** 上から順に、その行を選ぶキー（⌘1 など）。⌘ を押している間だけ見せる。選ぶのは、使う側が pickAt で行う */
    numbers?: (string | null)[];
    /** groups は、まだ前に打ったものの答え。この間の Enter は、答えが届いてから、1 つ目を選ぶ */
    stale?: boolean;
    /** 行の中身を、使う側で描くなら */
    content?: Snippet<[row: R]>;
    /** 続けて選んでいる途中なら、何を選んでいるか（label の代わりに出す）と、戻る口 */
    inside?: { title: string; back: string; onBack: () => void } | null;
    /** 閉じた後に呼ばれる（deeper の行なら、開いたまま） */
    onPick: (row: R) => void;
    /** 選ばずに閉じた */
    onClose: () => void;
  }
  let { label, hint = label, value = $bindable(), groups, none, numbers = [], stale = false, content, inside = null, onPick, onClose }: Props = $props();
  const id = $props.id();
  const asking = $derived(inside?.title ?? label);
  let dialog: HTMLDialogElement;
  let list: HTMLDivElement;
  onMount(() => dialog.showModal());

  const rows = $derived(groups.flatMap((group) => group.rows));
  /** 見出しごとの行と、全部を通した番号 */
  const parts = $derived.by(() => {
    let last = 0;
    return groups.map(({ title, rows }) => ({ title, own: rows.map((row) => ({ row, n: last++ })) }));
  });
  /** 利用者が選んだ行。後から行が足されても、同じ行のままにする。無ければ 1 つ目 */
  let chosen = $state<string | null>(null);
  const at = $derived(Math.max(0, rows.findIndex((row) => row.id === chosen)));
  // 打ち直したら、1 つ目から
  $effect(() => {
    void [value, inside];
    chosen = null;
    list.scrollTop = 0;
  });
  function choose(row: R) {
    chosen = row.id;
    requestAnimationFrame(() => list.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' }));
  }

  /** 閉じ終わったら渡すもの */
  let picked: R | null = null;
  export const close = () => dialog.close();
  /** 上から n 番目（0 から）を選ぶ */
  export const pickAt = (n: number) => pick(rows[n]);
  /** ⌘ を押している */
  let held = $state(false);
  /** 押し続けている Enter の続きを捨てる。閉じた後に、下のターミナル（エージェントの確認など）へ届かないように */
  function dropHeld() {
    const drop = (event: KeyboardEvent) => {
      if (!event.repeat) return end();
      event.preventDefault();
      event.stopImmediatePropagation();
    };
    const end = () => {
      removeEventListener('keydown', drop, true);
      removeEventListener('keyup', end, true);
    };
    addEventListener('keydown', drop, true);
    addEventListener('keyup', end, true);
  }
  function pick(row: R | undefined) {
    if (!row || picked) return;
    dropHeld();
    if (row.deeper) return onPick(row);
    picked = row;
    close();
  }

  /** 答えが届いたら、1 つ目を選ぶ */
  let wanted = $state(false);
  $effect(() => {
    if (stale || !wanted) return;
    wanted = false;
    pick(rows[0]);
  });

  function onkeydown(event: KeyboardEvent) {
    // 日本語を変換している途中のキー（WebKit では、確定の Enter に、keyCode の 229 だけが残る）
    if (event.isComposing || event.keyCode === 229) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step && rows.length) choose(rows[(at + step + rows.length) % rows.length]);
    else if (inside && (event.key === 'Escape' || (event.key === 'Backspace' && !value))) inside.onBack();
    // ほかに、キーボードを移す所は無い
    else if (event.key !== 'Tab') return;
    event.preventDefault();
  }

  /** 最後にマウスが動いた場所。一覧が替わると、WebKit は、止まっているマウスの下に来た行も知らせる。キーで選んだ行を奪わないように */
  let spot = '';
  function onpointermove({ clientX, clientY }: PointerEvent, row: R) {
    const now = `${clientX},${clientY}`;
    if (spot && spot !== now) chosen = row.id;
    spot = now;
  }
</script>

<svelte:window onkeydowncapture={({ metaKey }) => (held = metaKey)} onkeyupcapture={({ metaKey }) => (held = metaKey)} onblur={() => (held = false)} />
<!-- 外側（背景）を押しても閉じる。mousedown を止めるのは、閉じて元の所に戻ったキーボードが、続きの mousedown で外れるため（Dialog.svelte と同じ） -->
<dialog
  bind:this={dialog}
  aria-label={label}
  onclose={() => (picked ? onPick(picked) : onClose())}
  onmousedown={(event) => event.target === dialog && event.preventDefault()}
  onpointerdown={(event) => event.target === dialog && close()}
>
  <!-- Enter は form の送信で受ける（日本語の変換を確定する Enter では送信されない） -->
  <form
    onsubmit={(event) => {
      event.preventDefault();
      if (stale) wanted = true;
      else pick(rows[at]);
    }}
  >
    {#if inside}<IconButton icon="chevron-left" size={16} label={inside.back} onclick={inside.onBack} />{/if}
    <!-- 打ったとおりに入れる（macOS は、先頭を大文字にしたり綴りを直したりする） -->
    <input
      bind:value
      type="text"
      role="combobox"
      aria-label={asking}
      aria-expanded="true"
      aria-autocomplete="list"
      aria-controls="{id}-list"
      aria-activedescendant={rows.length ? `${id}-${at}` : undefined}
      placeholder={inside ? asking : hint}
      autocomplete="off"
      autocapitalize="off"
      autocorrect="off"
      spellcheck={false}
      {onkeydown}
    />
  </form>
  <!-- 押しても、入力欄からキーボードを奪わない -->
  <div bind:this={list} id="{id}-list" class="list" role="listbox" tabindex="-1" aria-label={asking} onmousedown={(event) => event.preventDefault()}>
    {#each parts as { title, own }, g (g)}
      <div role="group" aria-labelledby={title ? `${id}-title-${g}` : undefined}>
        {#if title}<h2 id="{id}-title-{g}">{title}</h2>{/if}
        {#each own as { row, n } (n)}
          <!-- svelte-ignore a11y_click_events_have_key_events: キーは入力欄が受ける -->
          <div role="option" id="{id}-{n}" class="row" tabindex="-1" aria-selected={n === at} onpointermove={(event) => onpointermove(event, row)} onclick={() => {
              dropSecond();
              pick(row);
            }}>
            {#if content}{@render content(row)}{:else}
            <span class="icon">
              {#if typeof row.icon === 'string'}<Icon name={row.icon} size={16} />{:else if 'project' in row.icon}<ProjectImage src={row.icon.image} name={row.icon.project} />{:else}<img src={row.icon.image} alt="" width="16" height="16" draggable="false" />{/if}
            </span>
            <span class="label">{row.label}</span>
            {#if row.detail}<span class="detail">{row.detail}</span>{/if}
            <span class="end">
              {#if row.status}<StatusMark {...row.status} />{/if}
              {#if row.colors?.length}<Swatches colors={row.colors} />{/if}
              {#if held && numbers[n]}<kbd>{numbers[n]}</kbd>{:else if row.keys}<kbd>{row.keys}</kbd>{/if}
              {#if row.deeper}<Icon name="chevron-right" size={14} />{/if}
            </span>
            {/if}
          </div>
        {/each}
      </div>
    {/each}
  </div>
  {#if !rows.length && none}<p role="status">{none}</p>{/if}
</dialog>

<style>
  dialog {
    box-sizing: border-box;
    overflow: hidden;
    width: min(620px, 94vw);
    /* 数が変わっても、入力欄の場所が動かないように、上からの位置で置く */
    margin-block: min(14vh, 120px) auto;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-xl);
    background: var(--panel);
    box-shadow: var(--shadow-dialog);
    color: var(--fg);
  }

  dialog::backdrop {
    background: var(--scrim);
  }

  form {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    padding: var(--space-3) var(--space-4);
  }

  input {
    flex: 1;
    min-width: 0;
    padding: 0;
    border: 0;
    outline: none;
    background: none;
    color: inherit;
    font: inherit;
    font-size: var(--text-xl);
    line-height: 24px;
  }

  input::placeholder {
    color: var(--muted);
  }

  .list {
    overflow-y: auto;
    max-height: min(420px, 60vh);
    padding: 0 var(--space-2);
    outline: none;
  }

  /* 線は、下に何かがあるときだけ */
  .list:not(:empty),
  p {
    border-block-start: 1px solid var(--line);
  }

  .list:not(:empty) {
    padding-block: var(--space-2);
  }

  h2 {
    margin: 0;
    padding: var(--space-1) var(--space-2);
    color: var(--muted);
    font-size: var(--text-s);
    font-weight: normal;
  }

  [role='group'] + [role='group'] {
    padding-block-start: var(--space-2);
  }

  .row {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    box-sizing: border-box;
    height: 32px;
    padding-inline: var(--space-2);
    border-radius: var(--radius-m);
    /* 見出しと、上下の余白も見える所まで送る */
    scroll-margin-block: 32px var(--space-2);
  }

  .row[aria-selected='true'] {
    background: var(--raised);
  }

  .icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 20px;
    color: var(--muted);
  }

  .icon > :global(span) {
    margin: 0;
  }

  .label,
  .detail {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .label {
    flex: 0 1 auto;
  }

  /* 先に、場所のほうを縮める */
  .detail {
    flex: 0 1000 auto;
    min-width: 48px;
    color: var(--muted);
    font-size: var(--text-m);
  }

  .end {
    display: flex;
    flex: 1 0 auto;
    gap: var(--space-2);
    align-items: center;
    justify-content: flex-end;
    color: var(--muted);
  }

  kbd {
    font: inherit;
    font-size: var(--text-m);
  }

  p {
    margin: 0;
    padding: var(--space-4);
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
