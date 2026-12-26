<script lang="ts">
  import { onMount } from 'svelte';
  import { getFormat, getHost, getPlugins, getSettings, getTranslate } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import type { MessageCall } from '../../domain/messages.gen.ts';
  import { textOf, type Label, type Shortcut } from '../../domain/shortcut.ts';
  import type { Message } from '../../domain/translate.ts';
  import Section from './Section.svelte';
  import ShortcutRow from './ShortcutRow.svelte';

  /** ショートカット。行を押すと、次に打ったキーに変わる。 */
  const t = getTranslate();
  const format = getFormat();
  const host = getHost();
  const settings = getSettings();
  const plugins = getPlugins();
  let all = $state.raw<Shortcut[]>([]);
  /** 新しいキーを待っている操作。待つたびに作り直し、前に待っていた分の答えと見分ける */
  let waiting = $state.raw<{ id: string } | null>(null);
  /** 変えられなかった操作と、その理由 */
  let refused = $state.raw<{ id: string; reason: string } | null>(null);

  const load = async () => void (all = await settings.shortcuts());
  $effect(() => {
    // 変わったら（CLI から変えたときも）、読み直す
    void [settings.config, plugins.all];
    void load();
  });

  const name = (label: Label) => textOf(format, label);
  const groups = $derived.by(() => {
    const byTitle = new Map<string, Shortcut[]>();
    for (const row of all) {
      const title = name(row.group);
      const rows = byTitle.get(title);
      if (rows) rows.push(row);
      else byTitle.set(title, [row]);
    }
    return Array.from(byTitle, ([title, rows]) => ({ title, rows }));
  });
  /** ほかの操作のキーなら、設定ファイルでの名前ではなく、ここに出している名前で知らせる */
  function explain({ key, args }: Message): string {
    const other = key === ('error-shortcut-taken' satisfies MessageCall[0]) && all.find(({ id }) => id === args?.by);
    return other ? t('settings-shortcut-taken', { keys: args!.keys!, title: name(other.title) }) : format(key, args);
  }

  /** 空なら外し、null なら標準に戻す。変えられなければ false */
  async function set(id: string, keys: string | null): Promise<boolean> {
    try {
      await settings.setShortcut(id, keys);
    } catch (e) {
      refused = { id, reason: explain(toMessage(e)) };
      return false;
    }
    refused = null;
    await load();
    return true;
  }

  function stop() {
    waiting = null;
    host.stopKeys();
  }
  onMount(() => stop);

  /** 使えるキーが打たれるまで待つ。Esc か、ほかの所へ移るとやめる */
  async function change(id: string) {
    // ダブルクリックの 2 回目など
    if (waiting?.id === id) return;
    const mine = (waiting = { id });
    refused = null;
    while (waiting === mine) {
      const keys = await host.nextKeys();
      // 待つ間に、やめたか、別の行を押した
      if (waiting !== mine) return;
      if (keys === 'escape') refused = null;
      if (keys === null || keys === 'escape' || (await set(id, keys))) break;
    }
    if (waiting === mine) waiting = null;
  }
</script>

<p>{t('settings-shortcuts-note')}</p>
{#each groups as { title, rows } (title)}
  <Section {title}>
    {#each rows as { id, title, keys, changed, problem } (id)}
      <ShortcutRow
        title={name(title)}
        item="shortcuts.{id}"
        {keys}
        {changed}
        waiting={waiting?.id === id}
        error={refused?.id === id ? refused.reason : problem && explain(problem)}
        onChange={() => void change(id)}
        onLeave={stop}
        onClear={() => {
          stop();
          void set(id, '');
        }}
        onReset={() => {
          stop();
          void set(id, null);
        }}
      />
    {/each}
  </Section>
{/each}

<style>
  p {
    margin: 0 0 var(--space-3);
    color: var(--muted);
    font-size: var(--text-m);
    line-height: 1.5;
  }
</style>
