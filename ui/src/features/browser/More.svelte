<script lang="ts">
  import { getHost, getTranslate } from '../../app/context.ts';
  import Menu from '../../components/Menu.svelte';
  import type { MenuItem } from '../../components/MenuList.svelte';
  import type { Look, Page } from '../../domain/page.ts';
  import type { PageAct } from '../../ports/pages.ts';

  /** ページの上の行の「⋯」。 */
  interface Props {
    page: Page;
    look: Look;
    onAct: (act: PageAct, fresh?: boolean) => void;
    onFind: () => void;
    onZoom: (step: 'in' | 'out' | 'reset') => void;
    onSize: (size: Look['size'], mobile: boolean) => void;
    /** 大きさを、数字で決める */
    onSizeDialog: () => void;
    onScheme: (scheme: Look['scheme']) => void;
    /** 同じページを、もう 1 つのタブで開く */
    onCopy: () => void;
  }
  let { page, look, onAct, onFind, onZoom, onSize, onSizeDialog, onScheme, onCopy }: Props = $props();
  const t = getTranslate();
  const host = getHost();

  const one = (label: string, width: number, height: number, mobile = false): MenuItem => ({
    label,
    detail: `${width} × ${height}`,
    selected: look.size?.[0] === width && look.size[1] === height,
    onclick: () => onSize([width, height], mobile),
  });
  const sizes = $derived<MenuItem[]>([
    { label: t('page-size-full'), selected: !look.size, onclick: () => onSize(null, false) },
    one(t('page-size-phone-small'), 320, 568, true),
    one(t('page-size-phone'), 390, 844, true),
    one(t('page-size-phone-large'), 430, 932, true),
    one(t('page-size-tablet'), 820, 1180),
    one(t('page-size-laptop'), 1280, 800),
    one(t('page-size-desktop'), 1920, 1080),
    ...(look.size ? [{ label: t('page-size-turn'), icon: 'rotate-left' as const, lined: true, onclick: () => onSize([look.size![1], look.size![0]], look.mobile) }] : []),
    { label: t('page-size-other'), lined: !look.size, onclick: onSizeDialog },
  ]);
  const scheme = (label: string, scheme: Look['scheme']): MenuItem => ({ label, selected: look.scheme === scheme, onclick: () => onScheme(scheme) });
  const schemes = $derived([scheme(t('page-scheme-system'), 'system'), scheme(t('page-scheme-light'), 'light'), scheme(t('page-scheme-dark'), 'dark')]);
  const zooms = $derived<MenuItem[]>([
    { label: t('page-zoom-in'), onclick: () => onZoom('in') },
    { label: t('page-zoom-out'), onclick: () => onZoom('out') },
    { label: t('page-zoom-reset'), onclick: () => onZoom('reset') },
  ]);
  const items = $derived<MenuItem[]>([
    { label: t('page-find-open'), icon: 'search', onclick: onFind },
    { label: t('page-size'), icon: 'device', submenu: sizes },
    ...(look.size ? [] : [{ label: t('page-zoom', { zoom: page.zoom }), icon: 'expand' as const, submenu: zooms }]),
    { label: t('page-scheme'), icon: 'eye', submenu: schemes },
    { label: page.muted ? t('page-unmute') : t('page-mute'), icon: page.muted ? 'speaker' : 'speaker-off', onclick: () => onAct(page.muted ? 'unmute' : 'mute') },
    { label: t('page-refresh'), icon: 'reload', lined: true, onclick: () => onAct('reload', true) },
    { label: t('page-duplicate'), icon: 'copy', onclick: onCopy },
    { label: t('page-outside'), icon: 'box-out', onclick: () => onAct('outside') },
    { label: t('page-copy-url'), onclick: () => host.copy(page.url) },
    { label: t('page-print'), lined: true, onclick: () => onAct('print') },
    { label: t('page-devtools'), icon: 'command', onclick: () => onAct('devtools') },
  ]);
</script>

<Menu label={t('page-menu')} {items} />
