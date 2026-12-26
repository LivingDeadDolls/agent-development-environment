<script lang="ts">
  import { untrack } from 'svelte';
  import { BranchList } from '../../app/branch-list.svelte.ts';
  import { getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import ComboField from '../../components/ComboField.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { Project } from '../../domain/workspace.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** タスクの worktree の起点・作る場所と、作ったときと消す前に動かすもの。project が null なら、どのプロジェクトでも同じもの。 */
  let { project }: { project: Project | null } = $props();
  const t = getTranslate();
  const settings = getSettings();
  const saved = $derived(project ? settings.config.projects[project.path] : undefined);
  const own = $derived(saved?.worktree ?? {});
  /** 全体の、作る場所 */
  const shared = $derived(settings.config.worktree.folder);

  const workspace = getWorkspace();
  const branches = new BranchList(workspace);
  /** 決めていないときに使うもの */
  let usual = $state('');
  $effect(() => {
    if (!project) return;
    const { id } = project;
    untrack(() => void branches.load(id));
    usual = '';
    void workspace.defaultBase(id).then((name) => {
      if (id === project?.id) usual = name;
    });
  });
  const base = $derived(saved?.base ?? '');
  /** 打っている途中のもの */
  let typed = $state<string | null>(null);
  async function setBase(name: string) {
    if (!project) return;
    const own = name.trim() === usual ? '' : name.trim();
    if (own !== base) await settings.setOwn(project.id, 'changes.base', own || null);
    typed = null;
  }
</script>

<Section>
  {#if project}
    <Row label={t('settings-worktree-base')} detail={t('settings-worktree-base-detail')}>
      <ComboField inline label={t('settings-worktree-base')} bind:value={() => typed ?? (base || usual), (name) => (typed = name)} placeholder={t('task-base-example')} note={branches.state === 'fetching' ? t('task-base-fetching') : branches.state === 'stale' ? t('task-base-stale') : undefined} loading={branches.state === 'fetching'} onopen={() => void branches.refresh()} options={branches.all.map(({ name }) => ({ value: name }))} commit={(name) => void setBase(name)} />
    </Row>
  {/if}
  <Row label={t('settings-worktree-folder')} detail={t('settings-worktree-folder-detail')}>
    {#snippet wide()}<ValueField code label={t('settings-worktree-folder')} placeholder={project && shared ? t('settings-inherit-value', { value: shared }) : t('settings-worktree-folder-example')} value={project ? (own.folder ?? '') : shared} commit={(folder) => (project ? settings.setWorktree(project.id, 'folder', folder) : settings.set('worktree', { folder }))} />{/snippet}
  </Row>
  {#if project}
    <Row label={t('settings-worktree-setup')} detail={t('settings-worktree-setup-detail')}>
      {#snippet wide()}<ValueField code label={t('settings-worktree-setup')} placeholder={t('settings-worktree-setup-example')} value={own.setup ?? ''} commit={(text) => settings.setWorktree(project.id, 'setup', text)} />{/snippet}
    </Row>
    <Row label={t('settings-worktree-cleanup')} detail={t('settings-worktree-cleanup-detail')}>
      {#snippet wide()}<ValueField code label={t('settings-worktree-cleanup')} placeholder={t('settings-worktree-cleanup-example')} value={own.cleanup ?? ''} commit={(text) => settings.setWorktree(project.id, 'cleanup', text)} />{/snippet}
    </Row>
    <Row label={t('settings-worktree-run')}>
      <SelectField
        inline
        label={t('settings-worktree-run')}
        bind:value={() => own.run ?? 'auto', (run) => void settings.setWorktree(project.id, 'run', run)}
        options={[
          { value: 'auto', label: t('settings-worktree-run-auto') },
          { value: 'ask', label: t('settings-worktree-run-ask') },
          { value: 'never', label: t('settings-worktree-run-never') },
        ]}
      />
    </Row>
  {/if}
</Section>
