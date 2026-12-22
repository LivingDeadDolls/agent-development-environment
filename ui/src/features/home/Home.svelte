<script lang="ts">
  import { getTranslate } from '../../app/translate-context.ts';

  const t = getTranslate();
</script>

<main>
  <h1>{t('app-name')}</h1>
  <p>{t('home-empty')}</p>
</main>

<style>
  main {
    display: grid;
    place-content: center;
    justify-items: center;
    min-height: 100vh;
    font: 14px system-ui;
  }
</style>
