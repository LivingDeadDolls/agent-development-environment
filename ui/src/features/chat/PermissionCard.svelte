<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import type { Permission } from '../../domain/chat.ts';
  import ToolDetail from './ToolDetail.svelte';

  /** 許可の確認。計画の確認も、これで来る。頼まれた中身を全部見せる。 */
  let { chat, permission, busy, openLink, onAnswer }: { chat: Chat; permission: Permission; busy: boolean; openLink: (href: string) => void; onAnswer: (option: string) => void } = $props();
  const t = getTranslate();
  const tool = $derived.by(() => {
    const item = chat.item(permission.tool);
    return item?.type === 'tool' ? item : null;
  });
  /** エージェントが書いた名前だけでは、選んだ後にどうなるかが読み取りにくい。種類を、こちらの言葉で添える */
  const kind = (kind: string): string =>
    kind === 'allow_once' ? t('chat-allow-once') : kind === 'allow_always' ? t('chat-allow-always') : kind === 'reject_always' ? t('chat-reject-always') : t('chat-reject-once');
</script>

<b>{tool?.kind === 'switch_mode' ? t('chat-permission-plan') : t('chat-permission-title')}</b>
{#if tool}
  <div class="what">
    <!-- 書かれたまま見せる。` を除くと、コマンドの意味が違って見える -->
    {#if tool.title}<pre>{tool.title}</pre>{/if}
    <ToolDetail {chat} number={permission.tool} changes={0} title={tool.title} asking {openLink} />
  </div>
{/if}
<div class="options">
  {#each permission.options as option (option.id)}
    <button type="button" tabindex="0" class={{ allow: option.kind === 'allow_once' }} disabled={busy} onclick={() => onAnswer(option.id)}>
      <span class="kind">{kind(option.kind)}</span><span class="name">{option.name}</span>
    </button>
  {/each}
</div>

<style>
  b {
    font-weight: 600;
  }

  /* 縮めない。頼まれた中身が見えないまま、許可を押せてしまう */
  .what {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: var(--space-2);
    overflow: auto;
    max-height: 40vh;
  }

  pre {
    margin: 0;
    font-family: ui-monospace, Menlo, monospace;
    font-size: var(--text-m);
    line-height: 1.6;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }

  .options {
    display: grid;
    flex: none;
    gap: var(--space-1);
  }

  button {
    display: flex;
    gap: var(--space-2);
    align-items: baseline;
    padding: 6px var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    font-size: var(--text-m);
    text-align: start;
  }

  button:hover:enabled {
    background: var(--raised);
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }

  .allow {
    border-color: var(--focus);
  }

  .kind {
    flex: none;
    font-weight: 600;
  }

  .name {
    min-width: 0;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
</style>
