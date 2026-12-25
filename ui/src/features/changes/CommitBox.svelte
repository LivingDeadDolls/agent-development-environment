<script lang="ts">
  import type { TaskChanges } from '../../app/changes.svelte.ts';
  import { onMount, untrack } from 'svelte';
  import { getFormat, getPlugins, getReviews, getSettings, getTranslate } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import SplitButton from '../../components/SplitButton.svelte';
  import TextArea from '../../components/TextArea.svelte';
  import type { Changes, Next } from '../../domain/changes.ts';
  import { fenced } from '../../domain/document.ts';
  import AskButton from './AskButton.svelte';
  import ShipDialog from './ShipDialog.svelte';

  /** コミットメッセージの欄と、次にすることのボタン。できなかった理由も、ここに出す。 */
  let { changes, now }: { changes: TaskChanges; now: Changes } = $props();
  const t = getTranslate();
  const format = getFormat();
  /** 直してもらうときに渡す、ファイルの名前の数 */
  const LISTED = 50;
  const plugins = getPlugins();
  const settings = getSettings();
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
  const writer = $derived(plugins.writer(settings.config));
  const blank = $derived(!changes.message.trim());
  const said = $derived(changes.failure ? format(changes.failure.key, changes.failure.args) : '');
  /** 自分で打ったものは、書き直させない */
  const writable = $derived(!!writer && committing && !amending && (blank || changes.message === changes.written));

  const labels = (next: Next): string =>
    ({ commit: t('change-commit'), 'commit-all': t('change-commit-all'), publish: t('change-publish'), push: t('change-push', { count: ahead }), pull: t('change-pull', { count: behind }), sync: t('change-sync', { ahead, behind }) })[next];
  /** 時間のかかることのある操作の、途中の表示。途中でやめられる */
  const doing = $derived.by(() => {
    const { busy } = changes;
    const long: Partial<Record<NonNullable<typeof busy>, string>> = {
      write: t('change-writing'),
      name: t('change-naming'),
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

  /** プッシュした後に動かす、プラグインのコマンド */
  type Then = (typeof plugins.changers)[number] | null;
  /** 起点のブランチに直接プッシュしてよいかを、確かめている */
  let asking = $state.raw<{ branch: string; then: Then } | null>(null);
  /** コミットして、プッシュする */
  function ship(then: Then) {
    if (!now.branch) return;
    if (now.direct) asking = { branch: now.branch, then };
    else void go(null, now.branch, then);
  }
  /** branch は、先に作るブランチ（ship と同じ）。from は、押したときのブランチ */
  async function go(branch: string | null, from: string, then: Then) {
    const done = await changes.ship(branch, from);
    // 自分で移ったので、「前は … でした」とは知らせない
    if (branch !== null && changes.now?.branch) void review.act({ do: 'branch', name: changes.now.branch });
    if (done && then) await plugins.port.run(then.plugin, then.command, changes.task, []).catch((e) => (changes.failure = toMessage(e)));
  }
  const ships = $derived.by(() => {
    if (!committing || amending || !now.remote || !now.branch || (blank && !writer)) return [];
    const label = blank ? t('change-ship-write') : t('change-ship');
    return [{ label, onclick: () => ship(null) }, ...plugins.changers.map((then) => ({ label: t('change-ship-then', { first: label, then: then.title }), onclick: () => ship(then) }))];
  });

  /** 失敗を、エージェントに直してもらうときの指示 */
  function request(): string {
    const what = { commit: t('change-commit'), push: t('change-push-now'), replace: t('change-push-now'), pull: t('change-pull-now'), sync: t('change-sync-now'), fetch: t('change-fetch'), update: t('change-update-submit') }[changes.tried as string] ?? 'git';
    const files = now.files.filter(({ area }) => area === 'staged' || (!staged && area !== 'conflicted')).map(({ path }) => `- ${path}`);
    const more = changes.tried === 'commit' && [changes.message.trim() && t('change-fix-message', { message: changes.message.trim() }), files.length && t('change-fix-files', { files: files.slice(0, LISTED).join('\n') })];
    return [t('change-fix-request', { what }), fenced(said), ...(more || [])].filter(Boolean).join('\n\n');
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
    <div class="message">
      <div><TextArea label={t('change-message')} placeholder={t('change-message-hint')} bind:value={changes.message} disabled={changes.busy === 'commit'} {onkeydown} /></div>
      {#if writable && writer}<IconButton icon="sparkle" label={t('change-write', { name: writer.name })} disabled={!!changes.busy} onclick={() => void changes.write()} />{/if}
    </div>
  {/if}
  {#if doing}
    <div class="doing" role="status"><span>{doing}</span><Button label={t('change-stop')} size="small" onclick={changes.stop} /></div>
  {:else if ships.length && next}
    <SplitButton label={labels(next)} disabled={!ready} onclick={run} more={t('change-ship-more')} items={ships} />
  {:else if amending || next}
    <Button label={amending || !next ? t('change-amend-submit') : labels(next)} size="wide" primary disabled={!ready} onclick={run} />
  {/if}
  {#if changes.failure}
    <div class="failure" role="alert">
      <span>{said}</span>
      <IconButton icon="close" size={12} label={t('error-close')} onclick={() => (changes.failure = null)} />
      <!-- git かフックの言ったこと。ほかは、画面で直せる -->
      {#if changes.failure.key === 'error-change-failed'}<div><AskButton task={changes.task} label={t('change-fix')} text={request} /></div>{/if}
    </div>
  {/if}
  {#if changes.discarded}
    <div class="doing" role="status">
      <span>{t('change-discarded', { count: changes.discarded.count })}</span>
      <Button label={t('change-restore')} size="small" disabled={!!changes.busy} onclick={() => void changes.restore()} />
    </div>
  {/if}
</div>
{#if asking}<ShipDialog branch={asking.branch} ship={(branch) => void go(branch, asking!.branch, asking!.then)} onClose={() => (asking = null)} />{/if}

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
    display: flex;
    align-items: flex-start;
    padding: 2px 2px 2px 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
    font-size: var(--text-m);
  }

  .message > div {
    overflow-y: auto;
    flex: 1;
    min-width: 0;
    max-height: 30vh;
    padding: 2px var(--space-2);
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
    flex-wrap: wrap;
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

  .failure div {
    flex-basis: 100%;
    margin-block-start: var(--space-1);
    color: var(--fg);
  }

  /* git とフックの出力が、そのまま入る */
  .failure span {
    overflow: auto;
    flex: 1;
    min-width: calc(100% - 28px);
    max-height: 30vh;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
</style>
