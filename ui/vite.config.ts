import { readdirSync, readFileSync } from 'node:fs';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig, type Plugin } from 'vite';

/** pdf.js が、要るときだけ読むもの（日本語の文字の表と、JPEG 2000 などの読み方）を、そのまま入れる。使うのは features/file/view/pdf.ts */
const pdfParts: Plugin = {
  name: 'pdf-parts',
  generateBundle() {
    for (const folder of ['cmaps', 'wasm']) {
      const from = new URL(`node_modules/pdfjs-dist/${folder}/`, import.meta.url);
      for (const name of readdirSync(from)) this.emitFile({ type: 'asset', fileName: `pdf/${folder}/${name}`, source: readFileSync(new URL(name, from)) });
    }
  },
};

// safari17 は macOS 14 から。変えたら、tauri.conf.template.json の minimumSystemVersion も
export default defineConfig({ plugins: [svelte(), pdfParts], build: { target: 'safari17' } });
