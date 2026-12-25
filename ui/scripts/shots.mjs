// 直す前（既定は HEAD）と今の作業ツリーの画面を撮り、違う画素を数える: mise run shots [コミット] [言語] [幅,高さ]
// 例: mise run shots HEAD en 720,480（英語で、いちばん狭い窓）。画像は target/verify/shots に残る。前の版で場面の作り方が合わないと、撮れずに失敗する。
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createServer } from 'vite';
import { root } from './repo.mjs';

const SCENES = ['empty', 'welcome', 'welcome-again', 'list', 'stopped', 'files', 'ports', 'ports-stop', 'find', 'quick-open', 'file', 'file-changes', 'view-markdown', 'view-table', 'split', 'status', 'symbols', 'icons', 'theme', 'background', 'zoom', 'terminal-find', 'terminal-menu', 'page', 'browser', 'browser-new', 'browser-notes', 'browser-ask', 'browser-menu', 'browser-size', 'browser-problem', 'chat', 'chat-work', 'chat-ask', 'chat-question', 'chat-attach', 'chat-suggest', 'chat-next', 'chat-many', 'chat-excerpt', 'chat-secret', 'chat-new', 'chat-setup', 'chat-queue', 'chat-stopped', 'chat-rich', 'chat-find', 'chat-rewound', 'chat-rewind', 'chat-subagents', 'chat-subagent', 'chat-switched', 'chat-quota', 'rows', 'changes', 'changes-split', 'changes-doing', 'changes-branch', 'changes-discard', 'changes-menu', 'changes-notes', 'changes-find', 'changes-message', 'changes-failed', 'changes-inside', 'history', 'history-menu', 'history-pick', 'no-tabs', 'close-tab', 'dialog', 'menu', 'tab-menu', 'tab-list', 'plugin-menu', 'quick-menu', 'quick-allow', 'quick-allow-long', 'remove', 'fold', 'search', 'arranged', 'archived', 'hidden', 'chosen', 'note', 'snooze', 'stop', 'tooltip', 'select', 'palette', 'palette-typed', 'palette-inside', 'palette-none', 'palette-numbers', 'quit-again', 'project-add', 'project-clone', 'project-new', 'project-inside', 'project-cloning', 'project-drop', 'worktrees', 'new-task', 'new-task-branch', 'new-task-used', 'new-task-agent', 'new-task-many', 'move-out', 'making', 'making-stopped', 'running', 'update', 'updating', 'settings', 'settings-search', 'settings-found', 'settings-language', 'settings-update', 'settings-tasks', 'settings-appearance', 'settings-pick', 'settings-theme', 'settings-theme-end', 'settings-theme-remove', 'settings-terminal', 'settings-import', 'settings-terminal-end', 'settings-browser', 'settings-changes', 'settings-chat', 'settings-notifications', 'settings-worktree', 'settings-shortcuts', 'settings-shortcuts-change', 'settings-quick', 'settings-quick-edit', 'settings-plugins', 'settings-plugin', 'settings-agents', 'settings-project', 'settings-project-named', 'settings-project-worktree', 'settings-project-environment', 'settings-project-plugins'];
const MODES = { dark: 0, light: 1 };
const [commit = 'HEAD', locale = 'ja', size = '1000,640'] = process.argv.slice(2);
const CHROME = '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const out = join(root, 'target/verify/shots');
const old = join(root, 'target/verify/old');
const run = (command, ...args) => execFileSync(command, args, { cwd: root, stdio: ['ignore', 'pipe', 'inherit'], encoding: 'utf8' });

/** 1 つの作業ツリーの、全部の場面を撮る。 */
async function shoot(tree, name) {
  const messages = ['brand', locale].map((f) => readFileSync(join(tree, `messages/${f}.ftl`), 'utf8')).join('\n');
  const scene = readFileSync(new URL('./shots-scene.js', import.meta.url), 'utf8');
  const page = {
    name: 'shots',
    enforce: 'pre',
    resolveId: (id) => (id === '/shots-scene.js' ? id : undefined),
    load: (id) => (id === '/shots-scene.js' ? scene : undefined),
    configureServer: (s) =>
      void s.middlewares.use('/shot', (req, res) => {
        const shot = JSON.stringify({ scene: req.url.slice(2), locale, messages });
        res.setHeader('content-type', 'text/html').end(`<!doctype html><meta charset="utf-8"><div id="app"></div><script>window.shot = ${shot}</script><script type="module" src="/shots-scene.js"></script>`);
      }),
  };
  const server = await createServer({ root: join(tree, 'ui'), logLevel: 'error', plugins: [page], server: { host: '127.0.0.1', port: 0, hmr: false } });
  await server.listen();
  const { port } = server.httpServer.address();
  const shots = SCENES.flatMap((scene) => Object.entries(MODES).map(([mode, value]) => ({ scene, mode, value })));
  const shootNext = async () => {
    for (let shot = shots.pop(); shot; shot = shots.pop()) {
      const { scene, mode, value } = shot;
      const profile = mkdtempSync(join(tmpdir(), 'shots-'));
      const flags = ['--headless=new', '--no-first-run', '--hide-scrollbars', `--window-size=${size}`, '--virtual-time-budget=6000', `--user-data-dir=${profile}`, `--blink-settings=preferredColorScheme=${value}`, '--enable-logging=stderr'];
      const chrome = spawn(CHROME, [...flags, `--screenshot=${join(out, `${name}-${scene}-${mode}.png`)}`, `http://127.0.0.1:${port}/shot?${scene}`], { timeout: 40_000, stdio: ['ignore', 'ignore', 'pipe'] });
      let said = '';
      chrome.stderr.on('data', (data) => (said += data));
      await new Promise((done, fail) => chrome.on('close', done).on('error', fail));
      // 時間切れで止めると、補助のプロセスが残る
      spawnSync('pkill', ['-f', profile]);
      rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
      // 撮れていても、画面の中では落ちていることがある（描き直しが終わらないなど）
      const [problem] = said.match(/"Uncaught[^\n]*/) ?? [];
      if (problem && name === 'after') console.log(`${scene} ${mode} 画面の中で落ちた: ${problem}`);
    }
  };
  // 全部を一度に開くと、CPU が足りず、描き終わらないうちに撮ってしまう
  await Promise.all(Array.from({ length: 8 }, shootNext));
  await server.close();
}

/** 画素（1 つ 4 バイト）。真っ白・真っ黒の画像は、読み込みに失敗したもの。比べると「違い 0」になってしまうので止める。 */
function pixels(name) {
  const file = join(out, name);
  run('sips', '-s', 'format', 'bmp', `${file}.png`, '--out', `${file}.bmp`);
  const bmp = readFileSync(`${file}.bmp`);
  rmSync(`${file}.bmp`);
  const step = bmp.readUInt16LE(28) / 8;
  const data = bmp.subarray(bmp.readUInt32LE(10));
  const at = (i) => data.readUIntLE(i, 3);
  const values = [];
  for (let i = 0; i + step <= data.length; i += step) values.push(at(i));
  if (new Set(values).size < 10) throw new Error(`${file}.png に何も描かれていない。shots-scene.js が動いているか確かめる`);
  return values;
}

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
if (existsSync(old)) run('git', 'worktree', 'remove', '--force', old);
// f: target/ ごと消されると、登録だけが残っていて断られる
run('git', 'worktree', 'add', '-qf', '--detach', old, commit);
try {
  run('pnpm', '-C', join(old, 'ui'), 'install', '--frozen-lockfile', '--prefer-offline', '--silent');
  await shoot(old, 'before');
  await shoot(root, 'after');
} finally {
  run('git', 'worktree', 'remove', '--force', old);
}
for (const scene of SCENES)
  for (const mode of Object.keys(MODES)) {
    const [before, after] = ['before', 'after'].map((name) => pixels(`${name}-${scene}-${mode}`));
    const different = after.filter((p, i) => p !== before[i]).length;
    console.log(`${scene.padEnd(8)} ${mode.padEnd(5)} 違う画素 ${different} / ${after.length}`);
  }
console.log(`画像: ${out}`);
