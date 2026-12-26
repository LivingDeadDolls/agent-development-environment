<script lang="ts">
  import { getSettings, getTranslate } from '../../app/context.ts';
  import ValueArea from '../../components/ValueArea.svelte';
  import type { Project } from '../../domain/workspace.ts';
  import Row from './Row.svelte';

  /** 名前を生成するときに従う決まり。project が null なら、どのプロジェクトでも同じもの。 */
  let { project, item, example }: { project: Project | null; item: 'naming' | 'branch_naming'; example: string } = $props();
  const t = getTranslate();
  const settings = getSettings();
  const shared = $derived(settings.config.worktree[item]);
  const own = $derived(project ? (settings.config.projects[project.path]?.worktree?.[item] ?? '') : shared);
</script>

<Row label={t('settings-naming')} detail={t('settings-naming-detail')}>
  {#snippet wide()}<ValueArea label={t('settings-naming')} placeholder={project && shared ? t('settings-inherit-value', { value: shared }) : example} value={own} commit={(text) => (project ? settings.setWorktree(project.id, item, text) : settings.set('worktree', { [item]: text }))} />{/snippet}
</Row>
