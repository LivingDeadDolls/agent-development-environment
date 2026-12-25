<script lang="ts">
  import { getProjects } from '../../app/context.ts';
  import CloneDialog from './CloneDialog.svelte';
  import InsideDialog from './InsideDialog.svelte';
  import NewProjectDialog from './NewProjectDialog.svelte';

  /** プロジェクトを足す画面のうち、今出すもの。 */
  const projects = getProjects();
  const onClose = () => (projects.asking = null);
</script>

{#if projects.asking?.kind === 'clone'}<CloneDialog {onClose} />
{:else if projects.asking?.kind === 'new'}<NewProjectDialog {onClose} />
{:else if projects.asking?.kind === 'inside'}<InsideDialog folder={projects.asking.folder} inside={projects.asking.inside} {onClose} />{/if}
