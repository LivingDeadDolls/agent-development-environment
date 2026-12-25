<script lang="ts">
  import { onMount } from 'svelte';
  import { getProjects, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import Switch from '../../components/Switch.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { WorktreeConfig } from '../../domain/config.ts';
  import type { Project, Worktree } from '../../domain/workspace.ts';
  import { countIdle } from '../../domain/worktrees.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** 新しいタスクの worktree の作り方。project は、設定の対象（null なら、すべてのプロジェクト）。 */
  let { project }: { project: Project | null } = $props();
  const t = getTranslate();
  const settings = getSettings();
  const projects = getProjects();
  const workspace = getWorkspace();
  const usual = $derived(settings.config.worktree);
  /** 決めてあるもの。プロジェクトでは、全体と違うものだけ */
  const own = $derived<Partial<WorktreeConfig>>(project ? (settings.config.projects[project.path]?.worktree ?? {}) : usual);
  const inherited = (value: string) => t('settings-inherit-value', { value });
  const shown = (on: boolean) => (on ? t('settings-on') : t('settings-off'));
  /** 今ある worktree。調べ終えるまで null */
  let all = $state.raw<Worktree[] | null>(null);
  onMount(async () => void (all = await workspace.port.worktrees().catch(() => null)));
  /** 選ぶ前に、今いくつ当てはまるかを見せる */
  function spell(days: number): string {
    if (!days) return t('settings-off');
    return all ? t('settings-worktree-tidy-count', { days, count: countIdle(all, days, project?.id ?? null, Date.now()) }) : t('settings-worktree-tidy-days', { days });
  }

  /** null は、全体の設定に戻す。 */
  function set(change: { [K in keyof WorktreeConfig]?: WorktreeConfig[K] | null }): Promise<void> {
    if (!project) return settings.set('worktree', change as Partial<WorktreeConfig>);
    const [[key, value]] = Object.entries(change);
    return settings.setOwn(project.id, `worktree.${key}`, value);
  }
  /** 空欄は、全体の設定か、標準のもの */
  const write = (key: 'base' | 'place' | 'prefix') => (text: string) => set({ [key]: text || !project ? text : null });
  const hint = (value: string, standard: string) => (project ? inherited(value || standard) : standard);

  async function choose() {
    const folder = await projects.port.choose().catch((e) => void (settings.error = toMessage(e)));
    if (folder) await set({ place: folder });
  }
</script>

<Section>
  <Row own={!!project} label={t('settings-worktree-create')}>
    {#if project}
      <SelectField
        inline
        label={t('settings-worktree-create')}
        bind:value={() => own.create ?? null, (create) => void set({ create })}
        options={[null, true, false].map((value) => ({ value, label: value === null ? inherited(shown(usual.create)) : shown(value) }))}
      />
    {:else}
      <Switch label={t('settings-worktree-create')} checked={usual.create} onchange={(create) => void set({ create })} />
    {/if}
  </Row>
  <Row own={!!project} label={t('settings-worktree-base')}>
    <ValueField label={t('settings-worktree-base')} value={own.base ?? ''} placeholder={hint(usual.base, t('settings-worktree-base-usual'))} commit={write('base')} />
  </Row>
  <Row own={!!project} label={t('settings-worktree-place')} detail={t('settings-worktree-place-detail')}>
    <div>
      <ValueField label={t('settings-worktree-place')} value={own.place ?? ''} placeholder={hint(usual.place, t('settings-worktree-place-usual'))} commit={write('place')} />
      <Button size="small" label={t('project-place-choose')} onclick={() => void choose()} />
    </div>
  </Row>
  <Row own={!!project} label={t('settings-worktree-prefix')} detail={t('settings-worktree-prefix-detail')}>
    <ValueField label={t('settings-worktree-prefix')} value={own.prefix ?? ''} placeholder={hint(usual.prefix, project ? t('settings-none') : t('settings-worktree-prefix-usual'))} commit={write('prefix')} />
  </Row>
  <Row own={!!project} label={t('settings-worktree-tidy')} detail={t('settings-worktree-tidy-detail')}>
    <SelectField
      inline
      label={t('settings-worktree-tidy')}
      bind:value={() => own.tidy_days ?? null, (tidy_days) => void set({ tidy_days })}
      options={[...(project ? [null] : []), ...new Set([0, 7, 30, 90, own.tidy_days ?? 0])].map((days) => ({ value: days, label: days === null ? inherited(spell(usual.tidy_days)) : spell(days) }))}
    />
  </Row>
</Section>

<style>
  div {
    display: flex;
    gap: var(--space-2);
    align-items: center;
  }
</style>
