<script lang="ts">
  import { untrack } from 'svelte';
  import { getLayouts, getPlugins, getTranslate } from '../../../app/context.ts';
  import { NoteMenu } from '../../../app/note-menu.svelte.ts';
  import type { TaskReview } from '../../../app/reviews.svelte.ts';
  import CountMenu from '../../../components/CountMenu.svelte';
  import type { Note, Places } from '../../../domain/review.ts';

  /** 差分に付けたメモの数と、エージェントに渡すメニュー。places は、メモの今の行。onShow は、メモのある所を見せる。 */
  let { review, places, onShow }: { review: TaskReview; places: Places; onShow: (note: Note) => void } = $props();
  const t = getTranslate();
  const menu = untrack(() => new NoteMenu(review, getPlugins(), getLayouts(), t));
</script>

{#if review.now.notes.length}
  <CountMenu icon="chat" count={menu.left} label={t('note-menu', { count: menu.left })} items={menu.items(places, onShow)} disabled={menu.sending} onOpen={menu.look} />
{/if}
