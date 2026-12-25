import { readdirSync, readFileSync } from 'node:fs';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig, type Plugin } from 'vite';

/** pdf.js が、要るときだけ読むもの（日本語の文字の表・JPEG 2000 などの読み方・付箋の絵）を、そのまま入れる。使うのは features/file/view/pdf.ts */
const pdfParts: Plugin = {
  name: 'pdf-parts',
  generateBundle() {
    for (const folder of ['cmaps', 'wasm', 'web/images']) {
      const from = new URL(`node_modules/pdfjs-dist/${folder}/`, import.meta.url);
      // ほかの絵は、部品の道具のボタンのもので、使わない
      const names = readdirSync(from).filter((name) => folder !== 'web/images' || name.startsWith('annotation-'));
      for (const name of names) this.emitFile({ type: 'asset', fileName: `pdf/${folder}/${name}`, source: readFileSync(new URL(name, from)) });
    }
  },
};

// safari17 は macOS 14 から。変えたら、tauri.conf.template.json の minimumSystemVersion も
export default defineConfig({ plugins: [svelte(), pdfParts], build: { target: 'safari17' } });
