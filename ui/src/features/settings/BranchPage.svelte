<script lang="ts">
  import { untrack } from 'svelte';
  import { BranchList } from '../../app/branch-list.svelte.ts';
  import { getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import ComboField from '../../components/ComboField.svelte';
  import type { Project } from '../../domain/workspace.ts';
  import NamingRow from './NamingRow.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** タスクのブランチの起点と、名前の決まり。project が null なら、どのプロジェクトでも同じもの。 */
  let { project }: { project: Project | null } = $props();
  const t = getTranslate();
  const settings = getSettings();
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
  const base = $derived((project ? settings.config.projects[project.path] : undefined)?.base ?? '');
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
  <NamingRow {project} item="branch_naming" example={t('settings-naming-branch-example')} />
</Section>
