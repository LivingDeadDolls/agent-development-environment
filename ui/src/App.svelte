<script lang="ts">
  import { setTranslate } from './app/translate-context.ts';
  import type { Translate } from './domain/translate.ts';
  import Home from './features/home/Home.svelte';

  let { t }: { t: Translate } = $props();
  setTranslate((key, ...args) => t(key, ...args));
</script>

<Home />
