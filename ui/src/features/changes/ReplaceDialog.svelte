<script lang="ts">
  import type { Replacement, TaskChanges } from '../../app/changes.svelte.ts';
  import { onMount } from 'svelte';
  import { getAttempt, getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import type { Commit } from '../../domain/changes.ts';

  /** 書き換えた後の push の確認。リモートから外れるコミットを見せる。 */
  let { changes, seen, onClose }: { changes: TaskChanges; seen: Replacement; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  /** リモートから外れるコミット。読み終えるまで null */
  let lost = $state.raw<Commit[] | null>(null);
  let error = $state<string | null>(null);
  const moved = $derived(changes.now?.upstream?.lease !== seen.lease || lost?.length === 0);
  onMount(async () => void (error = await attempt(async () => void (lost = await seen.lost()))));
</script>

<Dialog
  title={t('change-replace-title', { branch: seen.name })}
  submit={t('change-replace-submit')}
  cancel={t('dialog-cancel')}
  danger
  disabled={!lost || moved}
  run={async () => {
    if (!lost || moved) return t('error-change-moved');
    // 時間がかかるので、閉じてから行う。途中でやめるボタンと、できなかった理由は、コミットの欄に出る
    seen.run();
    return null;
  }}
  {onClose}
>
  <p>{t('change-replace-detail', { count: seen.behind })}</p>
  {#if lost}
    <ul>
      {#each lost as { id, subject, author } (id)}<li><code>{id.slice(0, 7)}</code> {subject} <small>{author}</small></li>{/each}
    </ul>
  {/if}
  {#if moved}<p role="alert">{t('error-change-moved')}</p>{:else if error}<p role="alert">{error}</p>{/if}
</Dialog>

<style>
  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
  }

  ul {
    overflow-y: auto;
    max-height: 30vh;
    margin: 0;
    padding: 0;
    font-size: var(--text-m);
    list-style: none;
  }

  li {
    padding-block: 2px;
    overflow-wrap: anywhere;
  }

  code,
  small {
    color: var(--muted);
    font-size: var(--text-s);
  }

  [role='alert'] {
    color: var(--err);
  }
</style>
