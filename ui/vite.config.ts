import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

// safari17 は macOS 14 から。変えたら、tauri.conf.template.json の minimumSystemVersion も
export default defineConfig({ plugins: [svelte()], build: { target: 'safari17' } });
