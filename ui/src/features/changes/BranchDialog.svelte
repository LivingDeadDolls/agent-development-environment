<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import type { TaskChanges } from '../../app/changes.svelte.ts';
  import { getAttempt, getReviews, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import Icon from '../../components/Icon.svelte';
  import SearchField from '../../components/SearchField.svelte';
  import SwitchField from '../../components/SwitchField.svelte';
  import type { Branch, Changes } from '../../domain/changes.ts';

  /** ブランチを選んで切り替えるか、新しく作る。base なら、起点のブランチを選ぶ。 */
  let { changes, now, base = false, onClose }: { changes: TaskChanges; now: Changes; base?: boolean; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const review = untrack(() => getReviews().of(changes.task));
  const settings = getSettings();
  const { board } = getWorkspace();
  const task = board.tasks.find(({ id }) => id === changes.task);
  const project = board.projects.find(({ id }) => id === task?.project);
  /** 決めてある、プロジェクトの起点 */
  const usual = $derived(settings.config.projects?.[project?.path ?? '']?.base);
  /** プロジェクトの、すべてのタスクの起点にする */
  let everywhere = $state(untrack(() => !!usual && !review.now.base));
  /** 並べる数。多いときは、打って絞ってもらう */
  const LISTED = 100;
  const id = $props.id();
  let all = $state.raw<Branch[] | null>(null);
  let error = $state<string | null>(null);
  let typed = $state('');
  let at = $state(0);
  let list = $state<HTMLElement>();

  onMount(async () => void (error = await attempt(async () => void (all = await changes.port.branches(changes.task)))));

  const word = $derived(typed.trim().toLowerCase());
  /** 切り替えるときは、手元に同じ名前のものがあれば、リモートのものは出さない（起点なら、手元のものより新しいことがある） */
  const local = $derived(new Set(all?.filter(({ remote }) => !remote).map(({ name }) => name)));
  const ambiguous = $derived(new Set(all?.filter(({ remote, name }) => remote && local.has(name)).map(({ name }) => name)));
  // 手元の origin/fix とリモートの origin/fix は、表示でも起点の指定でも区別する
  const nameOf = ({ name, remote }: Branch) => ambiguous.has(name) ? `refs/${remote ? 'remotes' : 'heads'}/${name}` : name;
  const other = $derived(all?.filter((branch) => nameOf(branch).toLowerCase().includes(word) && !(!base && branch.remote && local.has(branch.name.slice(branch.name.indexOf('/') + 1)))) ?? []);
  const found = $derived([...other.filter(({ remote }) => !remote), ...other.filter(({ remote }) => remote)].slice(0, LISTED));
  /** 打った名前で、新しく作れる */
  const fresh = $derived(!base && !!word && all !== null && !all.some((branch) => branch.name.toLowerCase() === word || nameOf(branch).toLowerCase() === word));
  const count = $derived(found.length + Number(fresh));
  const usable = (branch: Branch | undefined) => !!branch && !branch.current && (base || !branch.elsewhere);
  /** 切り替え先に持っていくもの */
  const dirty = $derived(now.files.some(({ area }) => area !== 'untracked'));

  // 選べる最初のもの。打った名前と同じものが無ければ、新しく作る
  $effect(() => {
    const first = found.findIndex(usable);
    at = first < 0 && fresh ? found.length : Math.max(first, 0);
  });

  async function move(by: number) {
    at = (at + by + count) % Math.max(count, 1);
    await tick();
    list?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
  }

  function onkeydown(event: KeyboardEvent) {
    const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!by) return;
    event.preventDefault();
    void move(by);
  }

  /** 起点にする。null なら、自動 */
  async function choose(name: string | null): Promise<void> {
    if (everywhere && project) await review.port.usualBase(project.id, name);
    await review.must({ do: 'base', name: everywhere ? null : name });
    await changes.load();
  }
  /** 選んだものを、やめる */
  const reset = async () => void ((error = await attempt(() => choose(null))) ?? onClose());

  const run = () =>
    attempt(async () => {
      const branch = found[at];
      if (base) return choose(nameOf(branch!));
      try {
        if (branch) await changes.must({ do: 'switch', branch: branch.name, remote: branch.remote });
        else await changes.must({ do: 'branch', name: typed.trim(), from: null, switch: true });
        if (changes.now?.branch) await review.must({ do: 'branch', name: changes.now.branch });
      } catch (e) {
        // 途中でやめた
        if (toMessage(e).key !== 'error-change-stopped') throw e;
      }
    });
</script>

<Dialog title={base ? t('change-base-title') : t('change-branch-title')} submit={base ? t('change-base-submit') : at < found.length ? t('change-branch-switch') : t('change-branch-create')} cancel={t('dialog-cancel')} disabled={!count || (at < found.length && !usable(found[at]))} {run} stop={changes.stop} {onClose}>
  <SearchField label={base ? t('change-base-search') : t('change-branch-search')} bind:value={typed} {onkeydown} role="combobox" aria-expanded="true" aria-controls={id} aria-activedescendant={count ? `${id}-${at}` : undefined} />
  {#if error}<p role="alert">{error}</p>{/if}
  <div bind:this={list} {id} class="list" role="listbox" aria-label={t('change-branch-title')}>
    {#each found as branch, i (branch)}
      <button type={usable(branch) && at === i ? 'submit' : 'button'} id={`${id}-${i}`} role="option" aria-selected={at === i} aria-disabled={!usable(branch)} onpointerdown={() => (at = i)}>
        <Icon name="branch" size={13} />
        <span class="name">{nameOf(branch)}</span>
        <span class="note">{branch.current ? t('change-branch-current') : branch.elsewhere && !base ? t('change-branch-elsewhere') : branch.subject}</span>
      </button>
    {/each}
    {#if fresh}
      <button type={at === found.length ? 'submit' : 'button'} id={`${id}-${found.length}`} role="option" aria-selected={at === found.length} onpointerdown={() => (at = found.length)}>
        <Icon name="plus" size={13} /><span class="name">{t('change-branch-new', { name: typed.trim() })}</span>
      </button>
    {/if}
  </div>
  {#if base}
    <SwitchField label={t('change-base-all')} bind:checked={everywhere} />
    {#if everywhere ? usual : review.now.base}<Button label={t('change-base-auto')} size="small" onclick={reset} />{/if}
  {/if}
  {#if dirty && !base}<p>{t('change-branch-carry')}</p>{/if}
</Dialog>

<style>
  .list {
    overflow-y: auto;
    height: min(320px, 40vh);
    margin-inline: calc(-1 * var(--space-2));
  }

  button {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    width: 100%;
    padding: 6px var(--space-2);
    border-radius: var(--radius-m);
    font-size: var(--text-m);
    text-align: start;
  }

  button:hover {
    background: color-mix(in srgb, var(--raised) 50%, transparent);
  }

  [aria-selected='true'],
  [aria-selected='true']:hover {
    background: var(--raised);
  }

  [aria-disabled='true'] {
    color: var(--muted);
  }

  .name {
    flex: none;
    max-width: 60%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .note {
    overflow: hidden;
    flex: 1;
    color: var(--muted);
    font-size: var(--text-s);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
  }

  [role='alert'] {
    color: var(--err);
  }
</style>
