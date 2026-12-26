<script lang="ts">
  import { getPlugins, getSettings, getTranslate } from '../../app/context.ts';
  import { statusLabel } from '../../app/status-label.ts';
  import FileIcon from '../../components/FileIcon.svelte';
  import Icon from '../../components/Icon.svelte';
  import StatusMark from '../../components/StatusMark.svelte';
  import type { Status } from '../../domain/layout.ts';
  import type { TabKind } from './kind.ts';

  /** タブのアイコン。動いているコマンドのものがあれば、それを出す。状態は、アイコンの代わりに出すか、corner なら隅に重ねる（名前が無いとき、何が動いているか分かるように）。 */
  interface Props {
    icon: TabKind['icon'];
    command: string | null;
    status?: Status | null;
    /** 状態の説明。乗せたときに出す */
    message?: string | null;
    corner?: boolean;
    size?: number;
  }
  let { icon, command, status = null, message = null, corner = false, size = 13 }: Props = $props();
  const t = getTranslate();
  const plugins = getPlugins();
  const settings = getSettings();
  const image = $derived(plugins.iconOf(command) ?? (typeof icon === 'object' && 'image' in icon ? icon.image : null));
</script>

{#if status && !corner}
  <StatusMark {status} label={statusLabel(t, status)} detail={message} {size} />
{:else}
  <span>
    {#if image}<img src={image} alt="" width={size} height={size} />{:else if typeof icon === 'string'}<Icon name={icon} {size} />{:else if 'file' in icon}<FileIcon name={icon.file} {size} />{/if}
    {#if status}<i><StatusMark {status} label={statusLabel(t, status)} detail={message} size={settings.config.appearance.status_marks === 'symbol' ? 11 : 9} /></i>{/if}
  </span>
{/if}

<style>
  span {
    position: relative;
    display: grid;
    flex: none;
  }

  i {
    position: absolute;
    inset-block-end: -3px;
    inset-inline-end: -5px;
    border-radius: 50%;
    background: var(--bg);
    outline: 1.5px solid var(--bg);
  }
</style>
