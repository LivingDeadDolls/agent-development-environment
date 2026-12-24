<script lang="ts">
  import { onMount } from 'svelte';
  import { getHost, getPages, getTranslate, getUpdates, getWorkspace } from '../../app/context.ts';
  import { statusLabel } from '../../app/status-label.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import Icon from '../../components/Icon.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import StatusMark from '../../components/StatusMark.svelte';
  import type { Notice } from '../../ports/host.ts';

  /** 右下に出す知らせ。中のプログラムの状態のものと、CLI から出したものは、しばらくすると消える（乗せている間は消えない）。新しい版のものは、閉じるまで出す。 */
  const t = getTranslate();
  const host = getHost();
  const workspace = getWorkspace();
  const updates = getUpdates();
  const pages = getPages();
  /** 1 件を出しておく時間（ミリ秒） */
  const STAY = 8000;
  /** 一度に出す数。超えたら、古いものから消す */
  const MOST = 3;

  let shown = $state.raw<Notice[]>([]);
  /** 押したもの。見えなくして少し置いてから消す。すぐに消すと、ダブルクリックの 2 回目が、詰まって来た隣の知らせや、下のターミナルに当たる */
  let pressed = $state.raw<Notice[]>([]);
  let held = $state(false);
  const drop = (notice: Notice) => (shown = shown.filter((one) => one !== notice));
  function close(notice: Notice) {
    pressed = [...pressed, notice];
    setTimeout(() => {
      drop(notice);
      pressed = pressed.filter((one) => one !== notice);
    }, 250);
  }
  // 同じもの（同じタブの状態など）は、新しいものに替える。上に足し、乗せている間は減らさない: 押そうとしている「開く」が、ほかの知らせのものに替わらないように
  onMount(() => host.onNotice((notice) => (shown = [notice, ...shown.filter(({ id }) => id !== notice.id)].slice(0, held ? undefined : MOST))));

  const fade = (notice: Notice) => () => {
    $effect(() => {
      if (held) return;
      let left = STAY;
      const timer = setInterval(() => {
        // ダイアログの後ろでは、読めず、押せない。閉じてから数え直す
        left = document.querySelector('dialog[open]') ? STAY : left - 1000;
        if (left <= 0) drop(notice);
      }, 1000);
      return () => clearInterval(timer);
    });
  };

  async function open(notice: Notice) {
    if (pressed.includes(notice)) return;
    close(notice);
    held = false;
    workspace.toTerminal();
    await host.openNotice(notice.id).catch((e) => (workspace.error = toMessage(e)));
  }
</script>

<!-- 押しても、使っているターミナルからキーボードを奪わない。
     pointerenter で見ないのは、WebKit が、止まっているマウスの下に出たときも知らせるため（打っている間、入力している所を覆ったまま消えない） -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="notices" role="status" {@attach pages.over} onmousedown={(event) => event.preventDefault()} onpointermove={() => (held = true)} onpointerleave={() => (held = false)}>
  {#each shown as notice (notice)}
    <div class={['notice', { pressed: pressed.includes(notice) }]} {@attach fade(notice)}>
      {#if notice.status}<StatusMark status={notice.status} label={statusLabel(t, notice.status)} />{:else}<Icon name="bell" size={13} />{/if}
      <div class={['text', { written: !notice.status }]}>
        <b>{notice.status ? statusLabel(t, notice.status) : notice.title}</b>
        <span>{t('notice-place', { project: notice.project, task: notice.task })}</span>
        {#if notice.detail}<span class="detail">{notice.detail}</span>{/if}
      </div>
      <Button label={t('notice-open')} size="small" onclick={() => void open(notice)} />
      <IconButton icon="close" size={12} label={t('dialog-close')} onclick={() => close(notice)} />
    </div>
  {/each}
  {#if updates.found && !updates.dismissed}
    <div class="notice">
      <p>{t('update-found', { version: updates.found })}</p>
      <Button label={t('update-open')} size="small" onclick={() => (updates.asking = true)} />
      <IconButton icon="close" size={12} label={t('dialog-close')} onclick={() => (updates.dismissed = true)} />
    </div>
  {/if}
</div>

<style>
  .notices {
    position: fixed;
    right: var(--space-4);
    bottom: var(--space-4);
    display: grid;
    gap: var(--space-2);
    width: 320px;
    max-width: calc(100vw - 2 * var(--space-4));
  }

  .notice {
    display: flex;
    gap: var(--space-2);
    align-items: flex-start;
    padding: var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--raised);
    box-shadow: var(--shadow-float);
    font-size: var(--text-m);
    line-height: 1.5;
  }

  .pressed {
    opacity: 0;
  }

  /* 1 行目の文字と、高さをそろえる */
  .notice > :global(:is([role='img'], svg)) {
    flex: none;
    margin-block-start: 2px;
  }

  .text {
    display: grid;
    flex: 1;
    min-width: 0;
  }

  p {
    flex: 1;
    min-width: 0;
    margin: 2px 0 0;
    /* 最後の 1 文字だけが、次の行に残らないように */
    text-wrap: balance;
  }

  b {
    font-weight: 600;
  }

  /* 高さも決める: nowrap でも折り返す文字（U+2028 など）があり、説明は中のプログラムが決める */
  span {
    overflow: hidden;
    height: 1lh;
    color: var(--muted);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* CLI から出したものは、ここでしか読めない */
  .written :is(b, .detail) {
    display: -webkit-box;
    overflow: hidden;
    height: auto;
    overflow-wrap: anywhere;
    white-space: normal;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
  }
</style>
