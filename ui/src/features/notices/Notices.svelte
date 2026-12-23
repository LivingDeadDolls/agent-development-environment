<script lang="ts">
  import { onMount } from 'svelte';
  import { getHost, getTranslate, getWorkspace } from '../../app/context.ts';
  import { statusLabel } from '../../app/status-label.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import StatusMark from '../../components/StatusMark.svelte';
  import type { Notice } from '../../ports/host.ts';

  /** 右下に出す、中のプログラムの状態の知らせ。しばらくすると消える。乗せている間は消えない。 */
  const t = getTranslate();
  const host = getHost();
  const workspace = getWorkspace();
  /** 1 件を出しておく時間（ミリ秒） */
  const STAY = 8000;
  /** 一度に出す数。超えたら、古いものから消す */
  const MOST = 3;

  let shown = $state.raw<Notice[]>([]);
  let held = $state(false);
  const drop = (notice: Notice) => (shown = shown.filter((one) => one !== notice));
  // 同じタブのものは、新しいものに替える
  onMount(() => host.onNotice((notice) => (shown = [...shown.filter(({ tab }) => tab !== notice.tab), notice].slice(-MOST))));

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
    drop(notice);
    held = false;
    workspace.toTerminal();
    await host.showTab(notice.tab).catch((e) => (workspace.error = toMessage(e)));
  }
</script>

<!-- 押しても、使っているターミナルからキーボードを奪わない -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="notices" role="status" onmousedown={(event) => event.preventDefault()} onpointerenter={() => (held = true)} onpointerleave={() => (held = false)}>
  {#each shown as notice (notice)}
    <div class="notice" {@attach fade(notice)}>
      <StatusMark status={notice.status} label={statusLabel(t, notice.status)} />
      <div class="text">
        <b>{statusLabel(t, notice.status)}</b>
        <span>{t('notice-place', { project: notice.project, task: notice.task })}</span>
        {#if notice.detail}<span>{notice.detail}</span>{/if}
      </div>
      <Button label={t('notice-open')} size="small" onclick={() => void open(notice)} />
      <IconButton icon="close" size={12} label={t('dialog-close')} onclick={() => drop(notice)} />
    </div>
  {/each}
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

  /* 1 行目の文字と、高さをそろえる */
  .notice > :global([role='img']) {
    margin-block-start: 2px;
  }

  .text {
    display: grid;
    flex: 1;
    min-width: 0;
  }

  b {
    font-weight: 600;
  }

  span {
    overflow: hidden;
    color: var(--muted);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
