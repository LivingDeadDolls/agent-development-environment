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

  /** タスクの worktree の起点と、作ったときと消す前に動かすもの。 */
  let { project }: { project: Project } = $props();
  const t = getTranslate();
  const settings = getSettings();
  const own = $derived(settings.config.projects[project.path]?.worktree ?? {});

  const workspace = getWorkspace();
  const branches = new BranchList(workspace);
  /** 決めていないときに使うもの */
  let usual = $state('');
  $effect(() => {
    const { id } = project;
    untrack(() => void branches.load(id));
    usual = '';
    void workspace.defaultBase(id).then((name) => {
      if (id === project.id) usual = name;
    });
  });
  const base = $derived(settings.config.projects[project.path]?.base ?? '');
  /** 打っている途中のもの */
  let typed = $state<string | null>(null);
  async function setBase(name: string) {
    const own = name.trim() === usual ? '' : name.trim();
    if (own !== base) await settings.setOwn(project.id, 'changes.base', own || null);
    typed = null;
  }
</script>

<Section>
  <Row label={t('settings-worktree-base')} detail={t('settings-worktree-base-detail')}>
    <ComboField inline label={t('settings-worktree-base')} bind:value={() => typed ?? (base || usual), (name) => (typed = name)} placeholder={t('task-base-example')} note={branches.state === 'fetching' ? t('task-base-fetching') : branches.state === 'stale' ? t('task-base-stale') : undefined} onopen={() => void branches.refresh()} options={branches.all.map(({ name }) => ({ value: name }))} commit={(name) => void setBase(name)} />
  </Row>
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
</Section>
