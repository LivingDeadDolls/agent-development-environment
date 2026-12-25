<script lang="ts" module>
  /** コミットからすること。pick の undo は、打ち消す */
  export type CommitAct = { do: 'branch' } | { do: 'detach' } | { do: 'pick'; undo: boolean } | { do: 'switch'; branch: string; remote: boolean };
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import type { TaskChanges } from '../../../app/changes.svelte.ts';
  import { getAttempt, getPanel, getReviews, getTranslate } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import Dialog from '../../../components/Dialog.svelte';
  import TextField from '../../../components/TextField.svelte';
  import type { ChangeAct } from '../../../domain/changes.ts';
  import type { Logged } from '../../../domain/history.ts';

  /** 履歴のコミットからすることの確認。branch は、今いるブランチ。 */
  let { changes, commit, act, branch, onClose }: { changes: TaskChanges; commit: Logged; act: CommitAct; branch: string; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const panel = getPanel();
  const review = untrack(() => getReviews().of(changes.task));
  let name = $state('');
  const short = $derived(commit.id.slice(0, 7));
  /** 切り替え先に持っていくもの */
  const dirty = $derived(!!changes.now?.files.some(({ area }) => area !== 'untracked'));
  const words = $derived.by((): { title: string; submit: string; detail?: string } => {
    if (act.do === 'branch') return { title: t('history-branch-title', { commit: short }), submit: t('change-branch-create') };
    if (act.do === 'switch') return { title: t('history-switch-title', { branch: act.branch }), submit: t('change-branch-switch') };
    if (act.do === 'detach') return { title: t('history-detach-title', { commit: short }), submit: t('history-detach-submit'), detail: t('history-detach-detail') };
    if (act.undo) return { title: t('history-undo-title', { commit: short }), submit: t('history-undo-submit'), detail: t('history-undo-detail', { branch }) };
    return { title: t('history-pick-title', { commit: short }), submit: t('history-pick-submit'), detail: t('history-pick-detail', { branch }) };
  });
  const wanted = $derived.by((): ChangeAct => {
    if (act.do === 'branch') return { do: 'branch', name: name.trim(), from: commit.id, switch: true };
    if (act.do === 'detach') return { do: 'detach', commit: commit.id };
    return act.do === 'pick' ? { ...act, commit: commit.id } : act;
  });

  const run = () =>
    attempt(async () => {
      try {
        await changes.must(wanted);
      } catch (e) {
        const { key } = toMessage(e);
        // 続きは、ソース管理でする
        if (key === 'error-change-conflicted') panel.show('changes');
        // 途中でやめた
        if (key !== 'error-change-stopped') throw e;
      }
      // 自分で切り替えたので、「前のブランチ」を知らせない
      if (act.do !== 'pick' && changes.now?.branch) await review.must({ do: 'branch', name: changes.now.branch });
    });
</script>

<Dialog title={words.title} submit={words.submit} cancel={t('dialog-cancel')} disabled={act.do === 'branch' && !name.trim()} {run} stop={changes.stop} {onClose}>
  {#if act.do === 'branch'}<TextField label={t('history-branch-name')} bind:value={name} />{/if}
  <p class="subject">{commit.subject}</p>
  {#if words.detail}<p>{words.detail}</p>{/if}
  {#if dirty && act.do !== 'pick'}<p>{t('change-branch-carry')}</p>{/if}
</Dialog>

<style>
  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
  }

  .subject {
    color: var(--fg);
  }
</style>
