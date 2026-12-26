<script lang="ts">
  import { getHost, getPages, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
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
    /** 開いているプロファイルの ID と、別のプロファイルで開く口 */
    profile: string;
    onProfile: (profile: string) => void;
    onHistory: () => void;
    recording: boolean;
    onRecord: () => void;
  }
  let { page, look, onAct, onFind, onZoom, onSize, onSizeDialog, onScheme, onCopy, profile, onProfile, onHistory, recording, onRecord }: Props = $props();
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
    { label: t('page-zoom-fit'), onclick: () => onAct('fit') },
    { label: t('page-zoom-reset'), onclick: () => onZoom('reset') },
  ]);
  const { port } = getPages();
  const settings = getSettings();
  const workspace = getWorkspace();
  const profiles = $derived<MenuItem[]>(
    [['', t('settings-browser-profile-usual')], ...Object.entries(settings.config.browser.profiles), ['private', t('page-private')]].map(([id, label]) => ({ label: label!, selected: id === profile, onclick: () => id !== profile && onProfile(id!) })),
  );
  const forget = (hours: number) => void port.forgetHistory(hours ? Math.floor(Date.now() / 1000) - hours * 3600 : 0).catch((e) => (workspace.error = toMessage(e)));
  const forgets = $derived<MenuItem[]>([
    { label: t('history-forget-hour'), onclick: () => forget(1) },
    { label: t('history-forget-day'), onclick: () => forget(24) },
    { label: t('history-forget-all'), onclick: () => forget(0) },
  ]);
  const items = $derived<MenuItem[]>([
    { label: t('page-find-open'), icon: 'search', onclick: onFind },
    { label: t('page-size'), icon: 'device', submenu: sizes },
    ...(look.size ? [] : [{ label: t('page-zoom', { zoom: page.zoom }), icon: 'expand' as const, submenu: zooms }]),
    { label: t('page-scheme'), icon: 'eye', submenu: schemes },
    { label: page.muted ? t('page-unmute') : t('page-mute'), icon: page.muted ? 'speaker' : 'speaker-off', onclick: () => onAct(page.muted ? 'unmute' : 'mute') },
    { label: t('page-refresh'), icon: 'reload', lined: true, onclick: () => onAct('reload', true) },
    { label: t('page-duplicate'), icon: 'files', onclick: onCopy },
    { label: t('page-apart'), icon: 'box-out', onclick: () => onAct('apart') },
    { label: t('page-profile'), icon: 'person', submenu: profiles },
    { label: t('page-outside'), icon: 'globe', onclick: () => onAct('outside') },
    { label: t('page-copy-url'), icon: 'copy', onclick: () => host.copy(page.url) },
    { label: t('history-open'), icon: 'history', lined: true, onclick: onHistory },
    { label: t('history-forget'), icon: 'eraser', submenu: forgets },
    { label: recording ? t('page-record-stop') : t('page-record'), icon: 'record', lined: true, onclick: onRecord },
    { label: t('page-print'), icon: 'file', onclick: () => onAct('print') },
    { label: t('page-devtools'), icon: 'command', onclick: () => onAct('devtools') },
  ]);
</script>

<Menu label={t('page-menu')} {items} />
