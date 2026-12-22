// shots.mjs が開くページの中身。core の代わりに決まったデータを渡して、場面を 1 つ描く。
// 画面や状態を足したら、ここと shots.mjs の SCENES に場面を足す。
import { mount } from 'svelte';
import App from '/src/App.svelte';
import '/src/app.css';
import { Workspace } from '/src/app/workspace.svelte.ts';
import { createFormat } from '/src/domain/translate.ts';

const { scene, messages } = window.shot;
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const board = {
  projects: [
    { id: 1, name: 'web-app', path: '/work/web-app' },
    { id: 2, name: '日本語 フォルダ', path: '/work/japanese' },
  ],
  tasks: [
    { id: 1, project: 1, title: 'ログインを直す' },
    { id: 2, project: 1, title: 'とても長い名前のタスクは、末尾が省略されるはずです' },
    { id: 3, project: 2, title: 'second' },
  ],
};
const workspace = new Workspace({
  // 1 つ目だけ画像がある（周りに透明の余白があるもの）
  projectImage: async (id) => (id === 1 ? `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect x="1" y="1" width="8" height="8" rx="2" fill="teal"/><path fill="orange" d="M5 3h2v4H5z"/></svg>')}` : null),
  addTask: () => Promise.reject({ key: 'error-task-title-blank' }),
});
if (scene === 'empty') workspace.error = { key: 'error-store-failed' };
else workspace.board = board;
if (scene === 'stopped') workspace.task = 1;

const terminals = {
  async open(...args) {
    const sink = args.at(-1);
    sink.redraw(new TextEncoder().encode('$ echo 日本語 \x1b[31mred \x1b[33myellow \x1b[37mwhite\x1b[m'), new Uint8Array(), () => {});
    sink.exit();
    return { write() {}, resize() {}, detach() {} };
  },
};
mount(App, { target: document.getElementById('app'), props: { app: { format: createFormat([{ locale: 'ja', source: messages }]), workspace, terminals } } });

// 保存に失敗したダイアログ
if (scene === 'dialog') {
  await wait(100);
  document.querySelector('nav .project > button:last-child').click();
  await wait(100);
  const input = document.querySelector('dialog input');
  input.value = 'x';
  input.dispatchEvent(new Event('input', { bubbles: true }));
  await wait(50);
  document.querySelector('dialog form').requestSubmit();
}

// 一番下のタスクのメニュー、そこから開いた削除の確認。前の版に無ければ、何もしない
if (scene === 'menu' || scene === 'remove') {
  await wait(100);
  const more = [...document.querySelectorAll('nav li .more button')].filter((b) => b.popoverTargetElement).at(-1);
  more?.click();
  await wait(50);
  if (scene === 'remove') more?.popoverTargetElement.querySelector('button:last-child').click();
}

// 1 つ目のプロジェクトを折りたたむ。前の版に無ければ、何もしない
if (scene === 'fold') document.querySelector('nav [aria-expanded][aria-label*="折りたたむ"]')?.click();
if (scene === 'search') {
  const input = document.querySelector('nav input');
  if (input) input.value = 'second';
  input?.dispatchEvent(new Event('input', { bubbles: true }));
}
