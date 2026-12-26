<script lang="ts" module>
  import type { Status } from '../domain/layout.ts';
  import type { IconName } from './icons.ts';

  /** 選ぶものの左に出す絵。表のアイコンか、画像の URL か、ファイル（名前から種類の絵を引く）か、プログラムの状態か、プロジェクトの画像（無ければ、名前の頭文字） */
  export type Picture = IconName | { image: string } | { file: string } | { status: Status; label: string } | { project: string; image: string | null };
</script>

<script lang="ts">
  import FileIcon from './FileIcon.svelte';
  import Icon from './Icon.svelte';
  import ProjectImage from './ProjectImage.svelte';
  import StatusMark from './StatusMark.svelte';

  /** 一覧の行と、選ぶ欄の、名前の左に出す絵。 */
  let { icon }: { icon: Picture } = $props();
</script>

{#if typeof icon === 'string'}<Icon name={icon} size={14} />{:else if 'file' in icon}<FileIcon name={icon.file} size={14} />{:else if 'status' in icon}<StatusMark {...icon} size={14} />{:else if 'project' in icon}<span><ProjectImage src={icon.image} name={icon.project} /></span>{:else}<img src={icon.image} alt="" width="14" height="14" draggable="false" />{/if}

<style>
  span {
    flex: none;
  }

  /* 一覧のほかの絵と、同じくらいの大きさにする */
  span > :global(span) {
    width: 16px;
    height: 16px;
    margin: 0;
  }
</style>
