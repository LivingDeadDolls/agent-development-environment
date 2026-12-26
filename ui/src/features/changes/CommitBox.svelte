<script lang="ts">
  import type { TaskChanges } from '../../app/changes.svelte.ts';
  import { onMount, untrack } from 'svelte';
  import { getFormat, getReviews, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Spinner from '../../components/Spinner.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import TextArea from '../../components/TextArea.svelte';
  import type { ChangeAct, Changes, Next } from '../../domain/changes.ts';

  /** コミットメッセージの欄と、次にすることのボタン。できなかった理由も、ここに出す。 */
  let { changes, now }: { changes: TaskChanges; now: Changes } = $props();
  const t = getTranslate();
  const format = getFormat();
  const review = untrack(() => getReviews().of(changes.task));
  // 打ちかけは、アプリを開き直しても残す。修正の間は、前のコミットのものなので、残さない
  onMount(() => void review.ready.then(() => (changes.message ||= review.now.draft)));
  $effect(() => {
    const { message, amending } = changes;
    if (!amending) untrack(() => review.keep(message));
  });
  const { next, upstream } = $derived(now);
  const committing = $derived(next === 'commit' || next === 'commit-all');
  const { amending } = $derived(changes);
  const { ahead, behind } = $derived(upstream ?? { ahead: 0, behind: 0 });
  /** 途中の操作の間は、続けるかやめるかを先に決めてもらう。書きかけがあれば、欄は消さない */
  const writing = $derived(committing || amending || !!changes.message);
  /** 今のコミットは、もう push してあるか、起点のブランチのもの */
  const pushed = $derived(upstream?.tip ? ahead === 0 : now.base?.ahead === 0);
  const staged = $derived(now.files.filter(({ area }) => area === 'staged').length);

  const labels = (next: Next): string =>
    ({ commit: t('change-commit'), 'commit-all': t('change-commit-all'), publish: t('change-publish'), push: t('change-push', { count: ahead }), pull: t('change-pull', { count: behind }), sync: t('change-sync', { ahead, behind }) })[next];
  /** 時間のかかることのある操作の、途中の表示。途中でやめられる */
  const doing = $derived.by(() => {
    const { busy } = changes;
    const long: Partial<Record<ChangeAct['do'], string>> = {
      commit: t('change-committing'),
      push: t('change-pushing'),
      replace: t('change-pushing'),
      pull: t('change-pulling'),
      sync: t('change-syncing'),
      fetch: t('change-fetching'),
      update: t('change-updating'),
      step: t('change-stepping'),
    };
    return busy && long[busy];
  });
  const ready = $derived(!changes.busy && (amending || !!next) && (!(committing || amending) || !!changes.message.trim()));

  function run() {
    if (!ready) return;
    if (committing || amending) void changes.commit();
    else if (next) void changes.act({ do: next === 'publish' ? 'push' : (next as 'push' | 'pull' | 'sync') });
  }

  function onkeydown(event: KeyboardEvent) {
    // 変換を確定する Enter では、コミットしない
    if (event.key !== 'Enter' || !event.metaKey || event.isComposing || event.keyCode === 229) return;
    event.preventDefault();
    if (committing || amending) run();
  }
</script>

<div class="box">
  {#if amending}
    <div class="doing">
      <span class={{ warn: pushed }}>{pushed ? t('change-amend-pushed') : t('change-amend-detail', { count: staged })}</span>
      <Button label={t('change-amend-stop')} size="small" disabled={!!changes.busy} onclick={() => changes.keep()} />
    </div>
  {/if}
  {#if writing}
    <div class="message"><TextArea label={t('change-message')} placeholder={t('change-message-hint')} bind:value={changes.message} disabled={changes.busy === 'commit'} {onkeydown} /></div>
  {/if}
  {#if doing}
    <div class="doing" role="status"><Spinner size={12} /><span>{doing}</span><Button label={t('change-stop')} size="small" onclick={changes.stop} /></div>
  {:else if amending || next}
    <Button label={amending || !next ? t('change-amend-submit') : labels(next)} size="wide" primary disabled={!ready} onclick={run} />
  {/if}
  {#if changes.failure}
    <div class="failure" role="alert">
      <span>{format(changes.failure.key, changes.failure.args)}</span>
      <IconButton icon="close" size={12} label={t('error-close')} onclick={() => (changes.failure = null)} />
    </div>
  {/if}
  {#if changes.discarded}
    <div class="doing" role="status">
      <span>{t('change-discarded', { count: changes.discarded.count })}</span>
      <Button label={t('change-restore')} size="small" disabled={!!changes.busy} onclick={() => void changes.restore()} />
    </div>
  {/if}
</div>

<style>
  .box {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: var(--space-2);
    padding: 0 var(--space-2) var(--space-2);
  }

  .box:empty {
    display: none;
  }

  .message {
    overflow-y: auto;
    max-height: 30vh;
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
    font-size: var(--text-m);
  }

  .message:focus-within {
    border-color: var(--focus);
  }

  .doing {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    min-height: 26px;
    color: var(--muted);
    font-size: var(--text-m);
  }

  .doing span {
    flex: 1;
    min-width: 0;
  }

  .warn {
    color: var(--warn);
  }

  .failure {
    display: flex;
    gap: var(--space-1);
    align-items: flex-start;
    padding: var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
    color: var(--err);
    font-size: var(--text-s);
    user-select: text;
  }

  /* git とフックの出力が、そのまま入る */
  .failure span {
    overflow: auto;
    flex: 1;
    min-width: 0;
    max-height: 30vh;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
</style>
