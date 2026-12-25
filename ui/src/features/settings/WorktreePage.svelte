<script lang="ts">
  import { getSettings, getTranslate } from '../../app/context.ts';
  import SelectField from '../../components/SelectField.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { Project } from '../../domain/workspace.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** タスクの worktree を作ったときと消す前に動かすもの。 */
  let { project }: { project: Project } = $props();
  const t = getTranslate();
  const settings = getSettings();
  const own = $derived(settings.config.projects[project.path]?.worktree ?? {});
</script>

<Section>
  <Row label={t('settings-worktree-setup')} detail={t('settings-worktree-setup-detail')}>
    {#snippet wide()}<ValueField code label={t('settings-worktree-setup')} value={own.setup ?? ''} commit={(text) => settings.setWorktree(project.id, 'setup', text)} />{/snippet}
  </Row>
  <Row label={t('settings-worktree-cleanup')} detail={t('settings-worktree-cleanup-detail')}>
    {#snippet wide()}<ValueField code label={t('settings-worktree-cleanup')} value={own.cleanup ?? ''} commit={(text) => settings.setWorktree(project.id, 'cleanup', text)} />{/snippet}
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
