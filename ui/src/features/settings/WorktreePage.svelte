<script lang="ts">
  import { getSettings, getTranslate } from '../../app/context.ts';
  import SelectField from '../../components/SelectField.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { Project } from '../../domain/workspace.ts';
  import NamingRow from './NamingRow.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** タスクの worktree を作る場所と、名前の決まりと、作ったときと消す前に動かすもの。project が null なら、どのプロジェクトでも同じもの。 */
  let { project }: { project: Project | null } = $props();
  const t = getTranslate();
  const settings = getSettings();
  const own = $derived((project ? settings.config.projects[project.path] : undefined)?.worktree ?? {});
  /** 全体の、作る場所 */
  const shared = $derived(settings.config.worktree.folder);
</script>

<Section title={t('settings-section-place')}>
  <Row label={t('settings-worktree-folder')} detail={t('settings-worktree-folder-detail')}>
    {#snippet wide()}<ValueField wide label={t('settings-worktree-folder')} placeholder={project && shared ? t('settings-inherit-value', { value: shared }) : t('settings-worktree-folder-example')} value={project ? (own.folder ?? '') : shared} commit={(folder) => (project ? settings.setWorktree(project.id, 'folder', folder) : settings.set('worktree', { folder }))} />{/snippet}
  </Row>
</Section>
<Section title={t('settings-section-naming')}>
  <NamingRow {project} item="naming" example={t('settings-naming-worktree-example')} />
</Section>
{#if project}
  <Section title={t('settings-section-setup')}>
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
    <Row label={t('settings-worktree-setup')} detail={t('settings-worktree-setup-detail')}>
      {#snippet wide()}<ValueField wide label={t('settings-worktree-setup')} placeholder={t('settings-worktree-setup-example')} value={own.setup ?? ''} commit={(text) => settings.setWorktree(project.id, 'setup', text)} />{/snippet}
    </Row>
  </Section>
  <Section title={t('settings-section-cleanup')}>
    <Row label={t('settings-worktree-cleanup')} detail={t('settings-worktree-cleanup-detail')}>
      {#snippet wide()}<ValueField wide label={t('settings-worktree-cleanup')} placeholder={t('settings-worktree-cleanup-example')} value={own.cleanup ?? ''} commit={(text) => settings.setWorktree(project.id, 'cleanup', text)} />{/snippet}
    </Row>
  </Section>
{/if}
