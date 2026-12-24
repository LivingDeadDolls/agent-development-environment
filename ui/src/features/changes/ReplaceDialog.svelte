<script lang="ts">
  import type { TaskChanges } from '../../app/changes.svelte.ts';
  import { onMount } from 'svelte';
  import { getAttempt, getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import type { Commit, Upstream } from '../../domain/changes.ts';

  /** 書き換えた後の push の確認。リモートから外れるコミットを見せる。 */
  let { changes, upstream, onClose }: { changes: TaskChanges; upstream: Upstream; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  /** リモートから外れるコミット。読み終えるまで null */
  let lost = $state.raw<Commit[] | null>(null);
  let error = $state<string | null>(null);
  onMount(async () => void (error = await attempt(async () => void (lost = await changes.port.commits(changes.task, 'HEAD', upstream.tip ?? '')))));
</script>

<Dialog
  title={t('change-replace-title', { branch: upstream.name })}
  submit={t('change-replace-submit')}
  cancel={t('dialog-cancel')}
  danger
  disabled={!lost}
  run={async () => {
    // 時間がかかるので、閉じてから行う。途中でやめるボタンと、できなかった理由は、コミットの欄に出る
    void changes.act({ do: 'replace', tip: upstream.tip ?? '' });
    return null;
  }}
  {onClose}
>
  <p>{t('change-replace-detail', { count: upstream.behind })}</p>
  {#if lost}
    <ul>
      {#each lost as { id, subject, author } (id)}<li><code>{id.slice(0, 7)}</code> {subject} <small>{author}</small></li>{/each}
    </ul>
  {/if}
  {#if error}<p role="alert">{error}</p>{/if}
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
