<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getHost, getTranslate } from '../../app/context.ts';
  import ContextMenu from '../../components/ContextMenu.svelte';
  import type { MenuItem } from '../../components/MenuList.svelte';

  /** やり取りの右クリックのメニュー。選んだ文字・リンク・発言を写す。 */
  let { chat, openLink, children }: { chat: Chat; openLink: (href: string) => void; children: Snippet } = $props();
  const t = getTranslate();
  const { copy } = getHost();
  /** 右クリックした所にあるもの。無ければ空 */
  let at = $state.raw({ chosen: '', link: '', said: '' });

  function aim({ target }: MouseEvent) {
    const [here, chosen] = [target as Element, getSelection()];
    const number = Number(here.closest<HTMLElement>('[data-number]')?.dataset.number);
    const said = chat.entries.find((entry) => entry.number === number);
    at = {
      // 選んだ所とは別の所を押したら、選んだものの話ではない
      chosen: chosen?.containsNode(here, true) ? chosen.toString() : '',
      link: here.closest('a')?.getAttribute('href') ?? '',
      said: said?.text ?? '',
    };
  }

  const items = $derived<MenuItem[]>([
    // 見た目の書式も一緒に写す（⌘C と同じ）
    ...(at.chosen ? [{ label: t('chat-copy-chosen'), icon: 'copy' as const, onclick: () => void (document.execCommand('copy') || copy(at.chosen)) }] : []),
    ...(at.link
      ? [
          { label: t('chat-link-open'), icon: 'box-out' as const, onclick: () => openLink(at.link) },
          { label: t('chat-link-copy'), icon: 'link' as const, onclick: () => copy(at.link) },
        ]
      : []),
    ...(at.said ? [{ label: t('chat-copy-said'), icon: 'copy' as const, lined: !!(at.chosen || at.link), onclick: () => copy(at.said) }] : []),
  ]);
</script>

<ContextMenu label={t('chat-said-menu')} {items}>
  <div role="presentation" oncontextmenu={aim}>{@render children()}</div>
</ContextMenu>

<style>
  div {
    display: contents;
  }
</style>
