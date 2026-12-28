// アプリの各機能を、利用者と同じ操作で一通り確かめる。使い方は mise run e2e。前の試験の続きから始まるので、順に動かす。
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { basename, dirname, join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { after, beforeEach, test as run } from 'node:test';
import { act, asked, choose, cli, click, colorOf, coveredBy, data, gone, home, key, mainColor, menu, openLinkAtCursor, prepare, reopened, restart, root, rows, say, screen, sees, setVersion, shot, statusOf, type, until, wait } from './app.mjs';
import { serve } from './site.mjs';
import { distribute, installed, signed } from './update.mjs';
import { askedOf, gitHub, prepareGh, setGitHub, writtenTo } from '../plugins/github/gh.mjs';
import { repository } from '../plugins/github/world.mjs';

/** 落ちたら、そのときの画面を残す。 */
const test = (name, body) =>
  run(name, async () => {
    try {
      await body();
    } catch (e) {
      shot(`落ちた-${name.slice(0, 20)}`);
      const by = coveredBy();
      if (by) e.message = `試験用の窓が ${by} の窓に隠れていて、画面が止まっている。少しでも見えるようにするか、E2E_AT=<x>,<y> で空いている所に置く\n${e.message}`;
      throw e;
    }
  });
const config = () => readFileSync(join(data(), 'config.toml'), 'utf8');
const read = (tab) => cli(['tab', 'read', tab]);
const reads = (tab, text) =>
  until(() => {
    const output = read(tab);
    assert.ok(output.includes(text), `「${text}」が無い:\n${output}`);
  });
const front = (task) => rows('tab', 'list', '--task', task).find(([, is]) => is === 'true')?.[0];
const nextFront = (task, before) =>
  until(() => {
    const tab = front(task);
    assert.ok(tab && tab !== before, 'タブが開かない');
    return tab;
  });
const tabCount = (task) => rows('tab', 'list', '--task', task).length;
const has = (tab, status) => until(() => assert.equal(statusOf(tab), status));
/** worktree を作れるプロジェクト（2 番目）。 */
const project = join(home, 'work/日本語 フォルダ');
/** 先の試験が落ちて、まだリポジトリになっていなくても、外側（作業中のリポジトリ）に書かない。 */
const git = (...words) =>
  execFileSync('git', ['-C', project, '-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', ...words], { stdio: 'pipe', encoding: 'utf8', env: { ...process.env, GIT_CEILING_DIRECTORIES: join(home, 'work') } }).trim();
const settings = async (page) => {
  key(',', 'cmd');
  await sees('設定の分類');
  click('button', page);
};
/** 設定を開き、そのプロジェクトを対象にする。 */
const projectSettings = async (label) => {
  key(',', 'cmd');
  await sees('設定の分類');
  click('popupbutton', '設定の対象');
  click('statictext', label);
  await sees('アプリ内での名前です');
};
const close = () => key('escape');
/** 入力欄を、打った文字に置き換える。空なら、消すだけ */
const fill = (name, text) => {
  click('textfield', name);
  key('a', 'cmd');
  if (text) type(text);
  else key('delete');
  key('return');
};
/** 撮った画像の色は、モニターの設定で少しずれる */
const sameColor = (color, expected) => color.every((value, i) => Math.abs(value - expected[i]) < 12);
const similar = (color, expected) => assert.ok(sameColor(color, expected), `${color} が ${expected} でない`);
/** 窓で一番広い色（ターミナルの背景）。設定を開いていると、背景が暗くなっていて測れない */
const near = (expected) => until(() => similar(mainColor(), expected));
/** 1 画素の GIF。color は 16 進の 6 桁 */
const dot = (color) => Buffer.from(`47494638396101000100800000${color}0000002c00000000010001000002024401003b`, 'hex');

async function start() {
  prepare();
  // 下の試験は、日本語の文で探す
  cli(['config', 'set', 'general.language', 'ja']);
  cli(['config', 'set', 'plugins.claude.command', '~/bin/claude']);
  cli(['config', 'set', 'plugins.codex.command', '~/bin/codex']);
  await sees('web-app');
}
// before は選択 0 件でも動く。最初に選ばれた試験でだけ準備する
let started;
beforeEach(() => (started ??= start()));
after(() => {
  assert.ok(started, `E2E_ONLY に一致する試験がありません。試験名を確認してください（${process.env.E2E_ONLY}）`);
  shot('最後');
});

test('ターミナルに打つと動き、名前が変わる', async () => {
  cli(['task', 'open', 1]);
  await sees('Terminal');
  await reads('1.1', '%');
  type('echo hi');
  key('return');
  await reads('1.1', '\nhi');
  cli(['tab', 'send', '1.1', '--if-idle', '--enter', 'sleep 30']);
  await sees('sleep');
  assert.throws(() => cli(['tab', 'send', '1.1', '--if-idle', '--enter', 'echo unexpected']), /実行中か一時停止中/);
  assert.ok(!read('1.1').includes('unexpected'));
  // 動いているものは、確かめてから閉じる
  click('button', 'sleep を閉じる');
  await sees('「sleep」を閉じますか？');
  click('button', 'キャンセル');
  await gone('「sleep」を閉じますか？');
  key('c', 'ctrl');
  await sees('Terminal');
});

test('タスクを作り、名前を変え、探し、消す', async () => {
  click('button', '新しいタスク');
  await sees('作成');
  type('fix login');
  key('return');
  await gone('作成');
  await until(() => assert.equal(rows('task', 'list').length, 5));
  menu('AXButton', 'fix login');
  click('menuitem', '名前を変更');
  // その場で書き換える。初めは、全部を選んである
  await sees('"タスク" = "fix login"');
  type('done');
  key('return');
  await until(() => assert.deepEqual(rows('task', 'list').map(([, , title]) => title).includes('done'), true));
  click('textfield', 'プロジェクト・タスクを検索');
  type('don');
  await gone('second');
  await sees('done');
  key('escape');
  await sees('second');
  menu('AXButton', 'done');
  click('menuitem', '削除…');
  await sees('「done」を削除しますか？');
  act({ click: { role: 'button', name: '削除' } });
  await until(() => assert.equal(rows('task', 'list').length, 4));
});

/** 一覧の最後のタスクの、番号と worktree。できるまで待つ */
const made = () =>
  until(() => {
    const [id, , , folder] = rows('task', 'list').at(-1);
    assert.ok(folder, 'まだ worktree が無い');
    return [id, folder];
  }, 20000);
test('タスクに worktree を作り、そこで作業し、変更が残っていれば消さない', async () => {
  cli(['task', 'open', 1]);
  click('button', '新しいタスク');
  await sees('作成');
  assert.ok(!screen().includes('ワークツリー名'), 'git で管理していないフォルダ');
  key('escape');
  git('init', '-q');
  git('commit', '-q', '--allow-empty', '-m', 'first');
  // git が無視しているもののうち、書いてあるものだけが写る
  for (const [name, text] of [['.git/info/exclude', '.*\n'], ['.worktreeinclude', '.env\n'], ['.env', 'A=1'], ['.other', '']]) writeFileSync(join(project, name), text);
  cli(['plugin', 'enable', 'claude']);
  cli(['task', 'open', 3]);
  click('button', '新しいタスク');
  await sees('ワークツリー名');
  type('tree');
  // 作らないことにしても、欄は残る
  click('radiobutton', '作成しない');
  await sees('ワークツリー名');
  click('radiobutton', '新しく作成');
  click('textfield', 'ワークツリー名');
  type('own-tree');
  click('textfield', 'タスク');
  key('return');
  await until(() => assert.equal(rows('task', 'list').length, 5));
  const [id, folder] = await made();
  assert.ok(folder.endsWith('日本語 フォルダ.worktrees/own-tree'), folder);
  assert.equal(execFileSync('git', ['-C', folder, 'branch', '--show-current'], { encoding: 'utf8' }).trim(), 'fix/named');
  assert.equal(readFileSync(join(folder, '.env'), 'utf8'), 'A=1');
  assert.ok(!existsSync(join(folder, '.other')));
  // worktree を消すと、同じ相対パスにある元のプロジェクトの画像に戻る。
  const icon = (dir) => join(dir, '.task-icon.svg');
  const color = (rgb) => until(() => similar(colorOf('AXButton', basename(project), 10), rgb));
  for (const [dir, fill] of [[folder, '906070'], [project, '607090']]) {
    writeFileSync(icon(dir), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><rect width="9" height="9" fill="#${fill}"/></svg>`);
  }
  cli(['project', 'icon', 2, icon(folder)]);
  await color([0x90, 0x60, 0x70]);
  const tab = await until(() => front(id) ?? assert.fail('タブが無い'));
  cli(['tab', 'send', tab, '--enter', 'pwd; touch new']);
  await reads(tab, 'worktrees/own-tree');
  await until(() => assert.ok(existsSync(join(folder, 'new'))));
  const ask = async () => {
    menu('AXButton', 'tree');
    click('menuitem', '削除…');
    await sees('ワークツリーも削除');
  };
  const remove = async () => {
    await ask();
    act({ click: { role: 'button', name: '削除' } });
  };
  // 誤って Enter を押しても、何も起きない
  await ask();
  key('return');
  await gone('ワークツリーも削除');
  assert.equal(rows('task', 'list').length, 5);
  await remove();
  await sees('コミットしていない変更が残っています');
  click('button', 'キャンセル');
  rmSync(join(folder, 'new'));
  await remove();
  await until(() => assert.equal(rows('task', 'list').length, 4));
  assert.ok(!existsSync(folder));
  assert.equal(git('branch', '--list', 'fix/named'), '', 'フォルダの名前が違っても、作ったブランチは一緒に消える');
  assert.equal(rows('project', 'list')[1][3], icon(project));
  await color([0x60, 0x70, 0x90]);
  cli(['project', 'icon', 2, '']);
  rmSync(icon(project));
  cli(['plugin', 'disable', 'claude']);
});

test('選んだブランチから、エージェントとモデルを選んで作る。作る間もほかのタスクを使え、途中でやめられる', async () => {
  git('switch', '-q', '-c', 'dev');
  git('commit', '-q', '--allow-empty', '-m', 'from dev');
  git('switch', '-q', '-');
  // 許すまで、作り終わらないようにする
  const [go, hook] = [join(home, 'go'), join(project, '.git/hooks/post-checkout')];
  mkdirSync(dirname(hook), { recursive: true });
  writeFileSync(hook, `#!/bin/sh\nuntil [ -e '${go}' ]; do sleep 0.1; done\n`, { mode: 0o755 });
  cli(['plugin', 'enable', 'claude']);
  const count = rows('task', 'list').length;
  const ask = async () => {
    cli(['task', 'open', 3]);
    click('button', '新しいタスク');
    await sees('ベースブランチ');
  };
  try {
    await ask();
    // 既定のブランチが、初めから入っている
    await sees(git('branch', '--show-current'));
    type('fix it');
    click('popupbutton', 'エージェント');
    click('statictext', 'Claude Code');
    // ここで選んだモデルは、この起動だけで使う。effort は、そのモデルで選べるものに替わる
    await sees('モデル 指定なし');
    click('popupbutton', 'モデル');
    await sees('Haiku 9');
    click('statictext', 'Haiku 9');
    await sees('モデル Haiku 9');
    click('combobox', 'ベースブランチ');
    type('dev');
    shot('新しいタスク');
    key('return');
    await sees('Claude Code を起動');
    await sees('ワークツリーを作成');
    shot('準備中');
    // その間に、別のタスクを使う
    cli(['task', 'open', 1]);
    await gone('ワークツリーを作成');
    writeFileSync(go, '');
    const [id, folder] = await made();
    const tab = await until(() => rows('tab', 'list', '--task', id).find(([, , command]) => command === 'claude')?.[0] ?? assert.fail('claude が無い'), 15000);
    await reads(tab, '引数: --model|haiku');
    assert.doesNotMatch(config(), /haiku/, '設定は変わらない');
    assert.equal(rows('tab', 'list', '--task', id).length, 1, '1 つ目のタブで始まる');
    assert.equal(execFileSync('git', ['-C', folder, 'log', '-1', '--format=%s'], { encoding: 'utf8' }).trim(), 'from dev');
    // 画面が切り替わるなら、すぐに切り替わる
    await wait(1500);
    assert.ok(!screen().includes('Claude Code を閉じる'), '見ている所が変わった');
    cli(['task', 'remove', id, '--force']);
    // 起点を設定で決めておくと、選ばなくても、そこから作られる
    cli(['config', 'set', 'changes.base', 'dev', '--project', 2]);
    const usual = cli(['task', 'add', 'usual', '--project', 2, '--worktree']);
    const from = rows('task', 'list').find(([one]) => one === usual)[3];
    assert.equal(execFileSync('git', ['-C', from, 'log', '-1', '--format=%s'], { encoding: 'utf8' }).trim(), 'from dev');
    cli(['task', 'remove', usual, '--force']);
    await ask();
    await until(() => assert.match(screen(), /ベースブランチ[^\n]*dev/));
    key('escape');
    cli(['config', 'reset', 'changes.base', '--project', 2]);
    rmSync(go);
    await ask();
    type('slow');
    key('return');
    await sees('ワークツリーを作成');
    click('button', 'キャンセル');
    await until(() => assert.equal(rows('task', 'list').length, count));
    assert.equal(git('branch', '--list', 'slow', 'fix/named'), '');
  } finally {
    // 待たせているものを、先へ進める
    writeFileSync(go, '');
    rmSync(hook);
    cli(['plugin', 'disable', 'claude']);
  }
});

test('タスクをピン留めし、並べ替え、アーカイブし、元に戻す。サイドバーを隠す', async () => {
  const [a, b] = ['alpha', 'beta'].map((title) => cli(['task', 'add', title, '--project', 1]));
  const listed = () => rows('task', 'list').filter(([, project]) => project === '1').map(([id, , , , place]) => (place ? `${id} ${place}` : id));
  const shows = (...expected) => until(() => assert.deepEqual(listed(), expected));
  await shows('1', '2', a, b);
  menu('AXButton', 'beta');
  click('menuitem', 'ピン留め');
  await shows('1', '2', a, `${b} pinned`);
  cli(['task', 'open', a]);
  await until(() => assert.ok(front(a)));
  choose('タスク', '上へ移動');
  await shows('1', a, '2', `${b} pinned`);
  // アーカイブしても、中のものは動いたまま。開いていたら、次のタスクを開く
  cli(['tab', 'send', front(a), '--enter', 'sleep 300']);
  await until(() => assert.equal(rows('tab', 'list', '--task', a)[0][2], 'sleep'));
  await wait(1500);
  choose('タスク', 'アーカイブ・解除');
  await sees('sleep は動いたままです');
  await shows('1', `${a} archived`, '2', `${b} pinned`);
  assert.equal(rows('tab', 'list', '--task', a)[0][2], 'sleep');
  shot('アーカイブしたすぐ後');
  key('z', 'cmd');
  await shows('1', a, '2', `${b} pinned`);
  // アーカイブしたものも開け、続きを頼むと、一覧に戻る
  cli(['task', 'archive', a]);
  click('button', 'アーカイブ済み');
  await sees('実行中: sleep');
  click('button', 'alpha');
  await sees('sleep を閉じる');
  await wait(1500);
  await shows('1', `${a} archived`, '2', `${b} pinned`);
  shot('アーカイブ済み');
  key('c', 'ctrl');
  key('return');
  await shows('1', a, '2', `${b} pinned`);
  key('b', 'cmd');
  await gone('プロジェクト・タスクを検索');
  shot('サイドバーを隠す');
  key('b', 'cmd');
  await sees('プロジェクト・タスクを検索');
  for (const task of [a, b]) cli(['task', 'remove', task]);
});

test('worktree を作ったときと消す前に、決めたコマンドが動く', async () => {
  const removed = join(`${project}.worktrees`, 'removed');
  const add = (...words) => cli(['task', 'add', 'deps', '--project', 2, '--worktree', ...words]);
  const tab = (task) => rows('tab', 'list', '--task', task)[1]?.[0];
  const made = (task) => join(rows('task', 'list').find(([id]) => id === task)[3], 'made');
  cli(['config', 'set', 'notifications.done', 'false']);
  cli(['config', 'set', 'worktree.setup', 'touch made', '--project', 2]);
  const own = add('--wait');
  assert.ok(existsSync(made(own)), '終わるまで待つ');
  // リポジトリのファイルは、中身を見て許可するまで動かない
  cli(['config', 'reset', 'worktree.setup', '--project', 2]);
  writeFileSync(join(project, '.worktreesetup'), 'touch made\n');
  writeFileSync(join(project, '.worktreecleanup'), 'basename "$PWD" >> ../removed\n');
  git('add', '-f', '.worktreesetup', '.worktreecleanup');
  git('commit', '-q', '-m', 'setup');
  const asked = add();
  await until(() => assert.equal(statusOf(tab(asked)), 'blocked'));
  assert.notEqual(front(asked), tab(asked), '利用者が使うタブは、前に出たまま');
  cli(['tab', 'focus', tab(asked)]);
  await sees('確認待ち セットアップ');
  await reads(tab(asked), '1 touch made');
  await reads(tab(asked), '.worktreesetup を今すぐ実行');
  await reads(tab(asked), '両方を許可してセットアップを実行');
  assert.ok(!cli(['tab', 'read', tab(asked)]).includes('SETUP'), '内部の呼び方は見せない');
  assert.ok(!existsSync(made(asked)));
  shot('セットアップの許可');
  // CLI でタブを出しても、キーボードは、使っていた検索欄などに残る。利用者と同じように、ターミナルを押してから答える
  click('textarea', 'ターミナルの入力');
  key('return');
  await until(() => assert.ok(existsSync(made(asked))));
  // 許可したものは、中身が変わるまで聞かない
  const allowed = add('--wait');
  assert.ok(existsSync(made(allowed)));
  assert.equal(statusOf(tab(allowed)), 'done');
  for (const task of [own, asked, allowed]) {
    rmSync(made(task));
    cli(['task', 'remove', task]);
  }
  assert.equal(readFileSync(removed, 'utf8'), 'deps-2\ndeps-3\n');
  // 消す前のコマンドが失敗したら、消さずに止まり、強制削除を選べる
  cli(['config', 'set', 'worktree.cleanup', 'echo why; exit 1', '--project', 2]);
  const kept = add('--wait');
  rmSync(made(kept));
  await sees('完了deps');
  menu('AXButton', '完了deps');
  click('menuitem', '削除…');
  await sees('ワークツリーも削除');
  act({ click: { role: 'button', name: '削除' } });
  await sees('を削除できませんでした');
  await sees('why');
  shot('削除を止めた');
  assert.ok(rows('task', 'list').some(([id]) => id === kept));
  click('button', '強制削除');
  await until(() => assert.ok(!rows('task', 'list').some(([id]) => id === kept)));
  cli(['config', 'reset', 'worktree.cleanup', '--project', 2]);
  // リポジトリのファイルが変わっていたら、中身を見せ、その場で許可して動かせる
  writeFileSync(join(project, '.worktreecleanup'), 'echo again >> ../removed\n');
  git('commit', '-qam', 'cleanup');
  const changed = add('--branch', 'changed');
  await sees('確認待ちdeps');
  menu('AXButton', '確認待ちdeps');
  click('menuitem', '削除…');
  await sees('ワークツリーも削除');
  act({ click: { role: 'button', name: '削除' } });
  await sees('echo again');
  shot('消す前のファイルの許可');
  click('button', '許可して実行');
  await until(() => assert.ok(!rows('task', 'list').some(([id]) => id === changed)));
  assert.ok(readFileSync(removed, 'utf8').endsWith('again\n'));
  // 一緒に始めるエージェントがあっても、セットアップのタブは残る
  cli(['plugin', 'enable', 'claude']);
  const both = add('--agent', 'claude', '--wait', '--branch', 'both');
  const [prepared, started] = rows('tab', 'list', '--task', both);
  assert.equal(statusOf(prepared[0]), 'done');
  assert.equal(started[2], 'claude');
  rmSync(made(both));
  cli(['task', 'remove', both, '--force']);
  cli(['plugin', 'disable', 'claude']);
  // 残すと、後の試験の worktree でも動く
  git('rm', '-q', '.worktreesetup', '.worktreecleanup');
  git('commit', '-q', '-m', 'no setup');
  cli(['config', 'reset', 'notifications.done']);
});

test('プロジェクトを折りたたみ、広げる', async () => {
  // 両方に同名のタスクがあるので、プロジェクトの見出しで分けて調べる。
  const titles = (part) => [...part.matchAll(/AXButton "(first|second)"/g)].map(([, title]) => title);
  const check = (action, expected) => until(() => {
    const tree = screen().normalize();
    const from = tree.indexOf(`web-app のタスク一覧を${action}`);
    const to = tree.indexOf(`${basename(project)} のタスク一覧を折りたたむ`);
    assert.ok(from >= 0 && to > from, tree);
    assert.deepEqual(titles(tree.slice(from, to)), expected);
    assert.deepEqual(titles(tree.slice(to)), ['first', 'second']);
  });
  await check('折りたたむ', ['first', 'second']);
  click('button', 'web-app のタスク一覧を折りたたむ');
  await check('展開', []);
  click('button', 'web-app のタスク一覧を展開');
  await check('折りたたむ', ['first', 'second']);
});

test('プロジェクトを選ぶと、元のフォルダを、タスクと同じように開く', async () => {
  const homes = () => cli(['task', 'list']).split('\n').map((line) => line.split('\t')).filter((row) => row[4] === 'home' && row[1] === '1').map(([id]) => id);
  cli(['task', 'open', 1]);
  click('button', 'web-app');
  const [home] = await until(() => (homes().length ? homes() : assert.fail('まだ開いていない')));
  const tab = await until(() => front(home) ?? assert.fail('タブが無い'));
  cli(['tab', 'send', tab, '--enter', 'pwd']);
  await reads(tab, 'work/web-app');
  click('button', 'サイドパネルを開く');
  await sees('ファイルの一覧');
  shot('プロジェクトを選んだ所');
  click('button', 'サイドパネルを閉じる');
  // 選び直しても、増えない
  cli(['task', 'open', 1]);
  click('button', 'web-app');
  await until(() => assert.ok(cli(['tab', 'read', tab]).includes('work/web-app')));
  assert.deepEqual(homes(), [home]);
  cli(['task', 'open', 1]);
  cli(['task', 'remove', home]);
});

test('サイドパネルのファイルの一覧は、外で変わるとすぐに変わる', async () => {
  const web = join(home, 'work/web-app');
  mkdirSync(join(web, 'src/main'), { recursive: true });
  writeFileSync(join(web, 'src/main/a10.txt'), '');
  cli(['task', 'open', 1]);
  assert.ok(!screen().includes('ファイルの一覧'), '初めは、しまってある');
  click('button', 'サイドパネルを開く');
  await sees('ファイルの一覧');
  // 中身がフォルダ 1 つだけのフォルダは、つながって 1 行になる
  click('row', 'src/main');
  await sees('a10.txt');
  writeFileSync(join(web, 'src/main/a9.txt'), '');
  await until(() => assert.match(screen(), /a9\.txt.*a10\.txt/s, '数字は、大きさの順'));
  menu('AXRow', 'a10.txt');
  await sees('Finder で表示');
  shot('ファイルの一覧');
  key('escape');
  // ⌘L で開け閉めしても、打ったものはターミナルに入る
  key('l', 'cmd');
  await gone('ファイルの一覧');
  key('e', 'cmd', 'shift');
  await sees('ファイルの一覧');
  // 開き直した後も、外で変わると変わる
  writeFileSync(join(web, 'src/main/a8.txt'), '');
  await sees('a8.txt');
  key('l', 'cmd');
  type('abc');
  await reads(front(1), 'abc');
  key('u', 'ctrl');
  await gone('ファイルの一覧');
  assert.throws(() => cli(['panel', 'open', 'typo']), /使える名前: files/);
  rmSync(join(web, 'src'), { recursive: true });
});

test('その他を閉じると、差分だけならまとめて閉じ、実行中のタブがあれば確認中に増えたものを残す', async () => {
  const task = cli(['task', 'add', 'tabs', '--project', 1]);
  const tabs = () => rows('tab', 'list', '--task', task).map(([tab]) => tab);
  const diff = () => cli(['tab', 'open', '--task', task, '--kind', 'diff']);
  const closeOthers = () => {
    menu('AXRadioButton', 'Terminal');
    click('menuitem', 'その他を閉じる');
  };
  cli(['task', 'open', task]);
  const shell = await until(() => front(task) ?? assert.fail('タブが無い'));
  await reads(shell, '%');
  cli(['tab', 'send', shell, 'draft']);
  await reads(shell, '% draft');
  cli(['tab', 'split', diff(), '--kind', 'diff']);
  await sees('コミットしていない変更 を閉じる');
  {
    using db = new DatabaseSync(join(data(), 'state.db'), { timeout: 5000 });
    db.exec('CREATE TABLE saves(task); CREATE TRIGGER count_saves AFTER INSERT ON layouts BEGIN INSERT INTO saves VALUES(NEW.task); END');
    try {
      closeOthers();
      await gone('コミットしていない変更 を閉じる');
      assert.deepEqual(tabs(), [shell]);
      assert.equal(db.prepare('SELECT count(*) AS n FROM saves WHERE task = ?').get(Number(task)).n, 1);
    } finally {
      db.exec('DROP TRIGGER count_saves; DROP TABLE saves');
    }
  }
  await reads(shell, '% draft');

  const old = diff();
  const busy = cli(['tab', 'open', '--task', task]);
  cli(['tab', 'send', busy, '--enter', 'sleep 60']);
  await sees('sleep を閉じる');
  closeOthers();
  await sees('その他のタブを閉じますか？');
  await sees('タブ 2 件を閉じ');
  cli(['tab', 'close', old]);
  const added = diff();
  assert.ok(tabs().includes(busy));
  click('button', '閉じる');
  await until(() => assert.deepEqual(tabs(), [shell, added]));
  await reads(shell, '% draft');
  cli(['task', 'open', 1]);
  cli(['task', 'remove', task]);
});

test('ファイルを、名前でも、関数名でも、中身でも探して開ける', async () => {
  mkdirSync(join(home, 'work/web-app/src'), { recursive: true });
  writeFileSync(join(home, 'work/web-app/src/view.ts'), 'const a = 1;\nexport function showView() {}\n');
  writeFileSync(join(home, 'work/web-app/src/view.test.ts'), 'showView();\n');
  cli(['task', 'open', 1]);
  key('p', 'cmd');
  await sees('名前でファイルを開く');
  type('view:2');
  await sees('view.test.ts');
  key('return');
  await sees('2 行、1 列');
  key('w', 'cmd');
  key('p', 'cmd');
  await sees('名前でファイルを開く');
  // # は、⇧ と一緒に打つキー
  key('3', 'shift');
  type('showv');
  await sees('showView');
  key('return');
  await sees('2 行、17 列');
  key('w', 'cmd');
  key('f', 'cmd', 'shift');
  await sees('すべてのファイルから検索');
  type('showview');
  await sees('2 件（2 ファイル）');
  shot('中身の検索');
  click('row', 'export function showView() {}');
  await sees('2 行、17 列');
  // 仮のタブで見ている間も、続きは、検索の欄に打てる
  type('x');
  await sees('見つかりません');
  // 開き直した後も、探せる。前の語は、打てば置き換わる
  cli(['panel', 'close']);
  key('f', 'cmd', 'shift');
  await sees('すべてのファイルから検索');
  type('const');
  await sees('1 件（1 ファイル）');
  cli(['panel', 'close']);
  key('w', 'cmd');
  await gone('view.ts を閉じる');
  rmSync(join(home, 'work/web-app/src'), { recursive: true });
});

test('ファイルを開いて直すと保存でき、外で書き換えられていたら上書きせず、保存していない直しは残る', async () => {
  const at = join(home, 'work/web-app/note.txt');
  const text = () => readFileSync(at, 'utf8');
  writeFileSync(at, 'one\r\ntwo\r\n');
  cli(['task', 'open', 1]);
  const tab = cli(['file', 'open', 'work/web-app/note.txt:2', '--task', 1]);
  cli(['tab', 'focus', tab]);
  await sees('2 行、1 列');
  type('ab');
  await sees('● note.txt');
  key('s', 'cmd');
  await gone('● note.txt');
  assert.equal(text(), 'one\r\nabtwo\r\n', '直していない所と、改行の形は変えない');
  // 打つたびに、合う所へ移る。欄を離れても、もう一度押せば戻る
  key('f', 'cmd');
  await sees('このファイルを検索');
  type('two');
  await sees('1 / 1');
  // 閉じると、見つけた所が選ばれている。その手前へ
  key('escape');
  key('left');
  // 直していなければ、外での書き換えにそろう
  writeFileSync(at, 'agent\r\nabtwo\r\n');
  await sees('agent');
  type('c');
  await sees('● note.txt');
  writeFileSync(at, 'agent 2\r\nabtwo\r\n');
  await sees('ファイルが外部で変更されました');
  shot('ファイルを直す');
  key('s', 'cmd');
  await wait(500);
  assert.equal(text(), 'agent 2\r\nabtwo\r\n', '決めるまで、上書きしない');
  key('w', 'cmd');
  await sees('「note.txt」の変更を保存しますか？');
  assert.throws(() => cli(['tab', 'close', tab]), /保存していない変更があります/);
  click('button', 'キャンセル');
  await gone('変更を保存しますか？');
  // 差分と一緒に閉じても、直しを捨てる前に確かめる
  const diff = cli(['tab', 'open', '--task', 1, '--kind', 'diff']);
  await sees('コミットしていない変更 を閉じる');
  menu('AXRadioButton', 'Terminal');
  click('menuitem', 'その他を閉じる');
  await sees('「note.txt」の変更を保存しますか？');
  click('button', 'キャンセル');
  await gone('変更を保存しますか？');
  cli(['tab', 'close', diff]);
  cli(['tab', 'focus', tab]);
  restart();
  await sees('● note.txt');
  click('button', '上書き保存');
  await gone('● note.txt');
  assert.equal(text(), 'agent\r\nabctwo\r\n');
  // Enter で選ばれるのは、直しが失われないほう
  type('z');
  await sees('● note.txt');
  key('w', 'cmd');
  await sees('変更を保存しますか？');
  key('return');
  await gone('note.txt を閉じる');
  assert.match(text(), /z/);
  rmSync(at);
});

test('タブを足し、分割し、そろえ、広げ、外し、閉じる', async () => {
  cli(['task', 'open', 1]);
  await sees('Terminal');
  key('t', 'cmd');
  await until(() => assert.equal(tabCount(1), 2));
  menu('AXRadioButton', 'Terminal 2');
  await sees('タブを分割');
  click('menuitem', 'タブを分割');
  click('menuitem', 'ターミナル');
  await until(() => assert.equal(tabCount(1), 3));
  await sees('このタブだけを広げる');
  act({ click: { role: 'button', name: 'このタブだけを広げる', nth: 0 } });
  await sees('元の大きさに戻す');
  act({ click: { role: 'button', name: '元の大きさに戻す', nth: 0 } });
  menu('AXRadioButton', 'Terminal 3');
  click('menuitem', 'グループから外す');
  await gone('このタブだけを広げる');
  menu('AXRadioButton', 'Terminal 3');
  click('menuitem', 'その他を閉じる');
  await until(() => assert.equal(tabCount(1), 1));
  cli(['tab', 'open', '--task', 1]);
  // 隣のタブへ。ターミナルには届かない
  const [first, second] = rows('tab', 'list', '--task', 1).map(([tab]) => tab);
  await wait(500);
  key('tab', 'ctrl');
  await until(() => assert.equal(front(1), second));
  key('tab', 'ctrl', 'shift');
  await until(() => assert.equal(front(1), first));
});

test('キーで分割し、使うペインを閉じる', async () => {
  cli(['task', 'open', 1]);
  const before = tabCount(1);
  key('d', 'cmd');
  await until(() => assert.equal(tabCount(1), before + 1));
  key('w', 'cmd');
  await until(() => assert.equal(tabCount(1), before));
});

test('タブを、番号のキーで選ぶ', async () => {
  cli(['task', 'open', 1]);
  const tabs = rows('tab', 'list', '--task', 1).map(([tab]) => tab);
  const extra = tabs.length === 1 && cli(['tab', 'open', '--task', 1]);
  try {
    if (extra) await sees('Terminal 2 を閉じる');
    const last = extra || tabs.at(-1);
    assert.notEqual(last, tabs[0]);
    assert.equal(front(1), tabs[0]);
    key('9', 'cmd');
    await until(() => assert.equal(front(1), last));
    key('1', 'cmd');
    await until(() => assert.equal(front(1), tabs[0]));
  } finally {
    if (extra) cli(['tab', 'close', extra]);
  }
});

test('分割した隣へ、矢印のキーで移る', async () => {
  const left = front(1);
  key('d', 'cmd');
  await until(() => assert.notEqual(front(1), left));
  const right = front(1);
  key('left', 'cmd', 'option');
  await until(() => assert.equal(front(1), left));
  cli(['tab', 'close', right, '--force']);
});

test('タスクを、付けたキーで切り替え、続けて打てる', async () => {
  cli(['config', 'set', 'shortcuts.task-previous', 'ctrl+shift+k']);
  await wait(500);
  // 端の次は、反対の端
  const last = rows('task', 'list').at(-1)[0];
  key('k', 'ctrl', 'shift');
  await wait(800);
  key('x');
  await reads(front(last), '% x');
  key('c', 'ctrl');
  cli(['config', 'reset', 'shortcuts.task-previous']);
  cli(['task', 'open', 1]);
});

test('コマンドパレットで、前のタスクに戻り、ローマ字でも探して操作し、打った名前のタスクを作る', async () => {
  const palette = async (text) => {
    key('k', 'cmd');
    await sees('移動先・操作を検索');
    if (text) type(text);
  };
  cli(['task', 'open', 1]);
  cli(['task', 'open', 3]);
  await palette();
  shot('コマンドパレット');
  key('return');
  await gone('移動先・操作を検索');
  // 打った文字が届くターミナルで、どのタスクが前に出ているかが分かる
  type('x');
  await reads(front(1), '% x');
  key('u', 'ctrl');
  const before = tabCount(1);
  await palette('migi');
  await sees('右に分割');
  key('return');
  await until(() => assert.equal(tabCount(1), before + 1));
  key('w', 'cmd');
  // どれとも違う名前なら、一番下に、作る行が出る
  await palette('xyz');
  key('return');
  await sees('キャンセル');
  key('return');
  await until(() => assert.equal(rows('task', 'list').at(-1)[2], 'xyz'));
  assert.equal(tabCount(1), before);
  cli(['task', 'remove', rows('task', 'list').at(-1)[0], '--force']);
  cli(['task', 'open', 1]);
});

test('分割の割合とグループの中の順番を CLI から変えると、見えているターミナルも変わる', async () => {
  cli(['task', 'open', 1]);
  const first = front(1);
  const second = cli(['tab', 'split', first]);
  let asked = 0;
  const width = async (tab) => {
    const mark = `w${++asked}-`;
    cli(['tab', 'send', tab, '--enter', `echo ${mark}$(tput cols)`]);
    return until(() => Number(new RegExp(`\\n${mark}(\\d+)`).exec(read(tab))[1]));
  };
  const half = await width(second);
  cli(['tab', 'resize', second, 75]);
  await until(async () => assert.ok((await width(second)) > half * 1.4));
  assert.throws(() => cli(['tab', 'resize', second, 75, '--side', 'up']), /境目がありません/);
  const pair = () => rows('tab', 'list', '--task', 1).map(([tab]) => tab).filter((tab) => [first, second].includes(tab));
  assert.deepEqual(pair(), [first, second]);
  cli(['tab', 'move', second, 1, '--inside']);
  assert.deepEqual(pair(), [second, first]);
  assert.equal(front(1), first, '使っているタブは、前に出たまま');
  // 左の 25% に移った
  await until(async () => assert.ok((await width(second)) < half * 0.6));
  cli(['tab', 'close', second]);
});

test('ターミナルの中を検索する', async () => {
  const tab = front(1);
  cli(['tab', 'send', tab, '--enter', 'clear; echo find-me FIND-me']);
  await until(() => assert.match(read(tab), /^find-me/));
  click('textfield', 'ターミナルの入力');
  key('f', 'cmd');
  await sees('ターミナルを検索');
  type('find');
  await sees('/ 2');
  // もう一度 ⌘F で打ち直し、正規表現で探して、大文字と小文字を区別する
  key('f', 'cmd');
  type('f.nd');
  await sees('見つかりません');
  click('checkbox', '正規表現');
  await sees('/ 2');
  click('checkbox', '大文字と小文字を区別');
  await sees('/ 1');
  shot('検索');
  click('checkbox', '大文字と小文字を区別');
  click('checkbox', '正規表現');
  key('escape');
  await gone('ターミナルを検索');
});

test('ターミナルの右クリックで、分割し、画面を消せる', async () => {
  const tab = front(1);
  const count = () => rows('tab', 'list', '--task', 1).length;
  const before = count();
  const pick = (item) => {
    menu('AXTextArea', 'ターミナルの入力');
    click('menuitem', item);
  };
  cli(['tab', 'send', tab, '--enter', 'seq 100; echo end-$((40+2))']);
  await reads(tab, 'end-42');
  assert.match(cli(['tab', 'read', tab, '--lines', 200]), /^1\n2\n/m);
  pick('画面をクリア');
  // プロンプトの行だけが残る
  await until(() => assert.match(cli(['tab', 'read', tab, '--lines', 200]), /^[^\n]*% ?$/));
  menu('AXTextArea', 'ターミナルの入力');
  await sees('ターミナルをリセット');
  shot('ターミナルのメニュー');
  click('menuitem', '右に分割');
  await until(() => assert.equal(count(), before + 1));
  cli(['tab', 'close', front(1), '--force']);
  cli(['tab', 'send', tab, '--enter', 'less +G /etc/services']);
  await reads(tab, 'END');
  assert.throws(() => cli(['tab', 'clear', tab]), /全画面のプログラム/);
  cli(['tab', 'send', tab, 'q']);
});

test('⇧↩ などを、中のプログラムが頼んだ形で送り、落ちた後は元に戻る', async () => {
  const tab = front(1);
  const program = join(home, 'keys.sh');
  // 頼んで、届いたものを見せる。頼みを戻さずに落ちる
  writeFileSync(program, `printf '\\033[>1u\\033[?1003h'; stty -icanon -echo; echo waiting; dd bs=1 count=7 2> /dev/null | cat -v; echo; kill -9 $$\n`);
  // マウスを使うと言った後にクリックすると、その知らせも届く
  click('textfield', 'ターミナルの入力');
  cli(['tab', 'send', tab, '--enter', `sh ${program}`]);
  await reads(tab, 'waiting');
  key('return', 'shift');
  await reads(tab, '^[[13;2u');
  // 頼みが残っていると、⌃C は、記号としてプロンプトに入る
  await wait(1500);
  cli(['tab', 'send', tab, '--enter', 'stty sane; echo back-$((40+2))']);
  await reads(tab, 'back-42');
  key('c', 'ctrl');
  cli(['tab', 'send', tab, '--enter', 'echo typed-$((40+2))']);
  await reads(tab, '% echo typed');
  assert.ok(!read(tab).includes(';5u'), read(tab));
});

test('設定の画面は、どの分類も開き、変えたものが保存されて反映される', async () => {
  for (const [page, item] of [['一般', 'コマンドで操作'], ['表示', '画面の拡大率'], ['ターミナル', 'スクロールバックの行数'], ['通知', 'ほかのアプリの使用中'], ['ショートカット', '新しいタブ'], ['プラグイン', 'プラグインを追加']]) {
    await settings(page);
    await sees(item);
    close();
    await gone('設定の分類');
  }
  await settings('表示');
  click('checkbox', 'タブに名前を表示');
  await until(() => assert.match(config(), /tab_names = false/));
  // 上の操作で、ここまで送られている。隠れている欄を押すと、送る動きで、開いた一覧が閉じる
  click('popupbutton', '作業状態の表示');
  click('statictext', '記号');
  await until(() => assert.match(config(), /status_marks = "symbol"/));
  shot('設定');
  cli(['config', 'reset', 'appearance.tab_names']);
  cli(['config', 'reset', 'appearance.status_marks']);
  close();
  await gone('設定の分類');
});

test('CLI の使い方のスキルは、設定からも CLI からも入り、書き換えたものは上書きしない', async () => {
  mkdirSync(join(home, '.claude'), { recursive: true });
  assert.throws(() => cli(['skills', 'update']), /インストールされていません/);
  await settings('一般');
  click('button', 'インストール');
  await sees('インストール済み');
  shot('スキル');
  close();
  await gone('設定の分類');
  const [[name, state, file]] = rows('skills', 'installed');
  assert.deepEqual([state, file], ['current', join(home, `.agents/skills/${name}/SKILL.md`)]);
  const text = readFileSync(join(home, `.claude/skills/${name}/SKILL.md`), 'utf8');
  assert.equal(cli(['skills', 'get', name]), text.trimEnd());
  // 書いてある場所のもので、アプリの外からでも操作できる
  const line = text.split('\n').find((one) => one.startsWith('cli='));
  assert.match(execFileSync('/bin/sh', ['-c', `${line}; "$cli" project list`], { env: { HOME: home, PATH: '/usr/bin:/bin' }, encoding: 'utf8' }), /web-app/);
  writeFileSync(file, `${text}自分用のメモ\n`);
  assert.throws(() => cli(['skills', 'update']), /手動で変更されている/);
  cli(['skills', 'update', '--force']);
  assert.equal(readFileSync(file, 'utf8'), text);
});

test('コマンドパレットから設定の項目へ飛び、設定の中でも探し、テーマはその場で変える', async () => {
  // 見つけた項目の欄に移るので、そのまま打てる
  const change = async (value, expected) => {
    await wait(500);
    key('a', 'cmd');
    type(value);
    key('return');
    await until(() => assert.match(config(), expected));
  };
  key('k', 'cmd');
  await sees('移動先・操作を検索');
  type('gyou');
  await sees('行の高さ');
  key('return');
  await sees('設定の分類');
  await change('2', /line_height = 2/);
  key('f', 'cmd');
  type('yohaku');
  await sees('"余白"');
  shot('設定の検索');
  key('return');
  await change('4', /padding = 4/);
  for (const item of ['line_height', 'padding']) cli(['config', 'reset', `terminal.${item}`]);
  close();
  await gone('設定の分類');
  key('k', 'cmd');
  await sees('移動先・操作を検索');
  type('theme');
  key('return');
  type('da');
  await gone('"システム"');
  key('return');
  await until(() => assert.match(config(), /^theme = "dark"/m));
  cli(['config', 'reset', 'appearance.theme']);
});

test('ショートカットは、設定でキーを打つと変わり、ほかの操作のキーは奪わず、標準に戻せる', async () => {
  const tabs = () => rows('tab', 'list', '--task', 1).map(([tab]) => tab);
  const before = tabs();
  // 直に書いた、読めないもの。ほかは使える
  writeFileSync(join(data(), 'config.toml'), `${config().replace('[shortcuts]\n', '')}\n[shortcuts]\nfind = "cmd-k"\n`);
  await settings('ショートカット');
  await sees('書き方が違います: cmd-k');
  click('button', '新しいタブ ⌘T');
  // 待っている間に打ったキーは、その操作をしない
  key('w', 'cmd');
  await sees('⌘W は「タブを閉じる」に割り当て済みです');
  assert.deepEqual(tabs(), before);
  shot('ショートカット');
  key('n', 'ctrl', 'shift');
  await sees('新しいタブ ⌃⇧N');
  assert.match(config(), /\[shortcuts\]\nfind = "cmd-k"\ntab-new = "ctrl\+shift\+n"/);
  close();
  await gone('設定の分類');
  assert.deepEqual(tabs(), before);
  // 前のキーと、⇧ を足した別のキーは、何もしない
  for (const keys of [['t', 'cmd'], ['w', 'cmd', 'shift']]) {
    key(...keys);
    await wait(500);
    assert.deepEqual(tabs(), before);
  }
  key('n', 'ctrl', 'shift');
  await until(() => assert.equal(tabs().length, before.length + 1));
  await wait(500);
  const added = front(1);
  assert.ok(added && !before.includes(added));
  assert.deepEqual(tabs().filter((tab) => tab !== added), before);
  for (const id of ['tab-new', 'find']) cli(['config', 'reset', `shortcuts.${id}`]);
  // 外したキーは、ターミナルに届く
  cli(['config', 'set', 'shortcuts.tab-next', '']);
  cli(['tab', 'send', front(1), '--enter', 'cat -vt']);
  await wait(500);
  key('tab', 'ctrl');
  key('return');
  await reads(front(1), '^I');
  cli(['config', 'reset', 'shortcuts.tab-next']);
  cli(['tab', 'close', front(1), '--force']);
  assert.throws(() => cli(['config', 'set', 'shortcuts.find', 'cmd+w']), /shortcuts\.pane-close で使っています/);
});

test('テーマを選ぶと、窓の色が変わり、標準のものを選ぶと戻る', async () => {
  const choose = async (name, theme, chosen) => {
    await settings('表示');
    click('popupbutton', 'テーマ');
    click('statictext', name);
    await until(() => assert.match(config(), theme));
    await until(() => chosen(config()));
    close();
    await gone('設定の分類');
  };
  await choose('ブルーグレー', /^theme = "dark"/m, (text) => assert.match(text, /dark_theme = "colors.blue-gray"/));
  await near([0x3b, 0x42, 0x52]);
  shot('テーマ');
  // 「システム」なら、前に選んだものは使わず、標準のライトとダーク
  await choose('システム', /dark_theme = "colors.blue-gray"/, (text) => assert.doesNotMatch(text, /^theme =/m));
  assert.throws(() => cli(['config', 'set', 'appearance.dark_theme', 'colors.cream']), /設定「appearance\.dark_theme」に使えない値です: colors\.cream/);
  await choose('ダーク', /^theme = "dark"/m, (text) => assert.doesNotMatch(text, /dark_theme/));
  await near([0x15, 0x1a, 0x20]);
  cli(['config', 'reset', 'appearance.theme']);
});

test('テーマを作り、色と名前を変え、消すと標準に戻る', async () => {
  cli(['config', 'set', 'appearance.theme', 'dark']);
  await settings('表示');
  click('button', '作成');
  await sees('ターミナルの色');
  await until(() => assert.match(config(), /dark_theme = "custom-1"[^]*\[themes.custom-1\]\ntitle = "カスタム 1"\nbase = "dark"/));
  fill('ターミナルとダイアログの背景', '3b4252');
  await until(() => assert.match(config(), /panel = "#3b4252"/));
  // 色として読めないものは、元の値に戻る
  fill('ターミナルとダイアログの背景', 'red');
  await sees('"ターミナルとダイアログの背景" = "#3b4252"');
  fill('名前', 'night');
  await until(() => assert.match(config(), /title = "night"/));
  shot('テーマの編集');
  click('button', '表示', { nth: 1 });
  await sees('テーマ night');
  shot('テーマの一覧');
  close();
  await gone('設定の分類');
  await near([0x3b, 0x42, 0x52]);
  await settings('表示');
  click('button', '「night」を編集');
  click('button', '削除');
  await sees('「night」を削除しますか？');
  click('button', '削除');
  await gone('「night」');
  await until(() => assert.doesNotMatch(config(), /themes|dark_theme/));
  close();
  await gone('設定の分類');
  await near([0x15, 0x1a, 0x20]);
  cli(['config', 'reset', 'appearance.theme']);
});

test('背景の画像は、開いてあるターミナルでも透けて見え、外すと戻る', async () => {
  cli(['config', 'set', 'appearance.theme', 'dark']);
  const image = join(home, '背景.gif');
  writeFileSync(image, dot('607080'));
  cli(['config', 'set', 'appearance.background_image', image]);
  cli(['config', 'set', 'appearance.background_strength', 50]);
  await near([0x3a, 0x45, 0x50]);
  shot('背景の画像');
  assert.throws(() => cli(['config', 'set', 'appearance.background_image', join(home, '.zshrc')]), /背景画像に使えません: .*\/\.zshrc/);
  await settings('表示');
  await sees('背景.gif');
  fill('ウィンドウの透明度', '20');
  await until(() => assert.match(config(), /transparency = 20/));
  shot('背景の設定');
  cli(['config', 'reset', 'appearance.transparency']);
  click('button', '画像を外す');
  await gone('画像の不透明度');
  assert.doesNotMatch(config(), /background_image/);
  close();
  await gone('設定の分類');
  await near([0x15, 0x1a, 0x20]);
  cli(['config', 'reset', 'appearance.background_strength']);
  cli(['config', 'reset', 'appearance.theme']);
});

test('メールアドレスでアカウントを選ぶと、最初に一致した設定で起動する', async () => {
  cli(['task', 'open', 1]);
  for (const plugin of ['codex', 'claude']) {
    const folder = `mail-${plugin}`;
    mkdirSync(join(home, folder));
    writeFileSync(join(home, folder, 'who'), 'me@example.com\n');
    cli(['plugin', 'enable', plugin]);
    cli(['config', 'set', `plugins.${plugin}.accounts`, `~/unused, --仕事=~/${folder}, =`]);
    // 1 回目の検索で、普段のログインも含めて全件の結果が保存される。
    assert.throws(() => cli([plugin, 'start', '--account', 'missing@example.invalid'], { from: 1 }), /アカウントが見つかりません/);
    const tab = cli([plugin, 'start', '--account', 'me@example.com'], { from: 1 });
    await accounts(tab, folder);
    await badge(tab, '--仕事');
    cli(['tab', 'close', tab, '--force']);
    cli(['config', 'reset', `plugins.${plugin}.accounts`]);
    cli(['plugin', 'disable', plugin]);
  }
});

test('プラグインを有効にし、メニューから開くと、設定した引数が付く', async () => {
  await settings('プラグイン');
  click('checkbox', 'Claude Code');
  await until(() => assert.match(config(), /enabled = \["claude"\]/));
  click('button', 'Claude Code バージョン');
  // コマンドの一覧は、下の階層のページ。パンくずリストで戻る
  await gone('claude resume');
  click('button', 'コマンド');
  await sees('claude resume');
  click('button', 'Claude Code');
  await gone('claude resume');
  click('popupbutton', 'モデル');
  await sees('Opus 9.1');
  click('statictext', 'Haiku 9');
  await until(() => assert.match(config(), /model = "haiku"/));
  // effort は、選んだモデルで使えるものだけ
  await until(() => assert.deepEqual(rows('plugin', 'choices', 'claude', 'effort').map(([value]) => value), ['', 'low']));
  close();
  await gone('設定の分類');
  cli(['task', 'open', 2]);
  click('popupbutton', '種類を選んでタブを開く');
  click('menuitem', 'Claude Code');
  await until(() => assert.equal(tabCount(2), 2));
  await reads(front(2), '引数: --model|haiku');
  click('popupbutton', '種類を選んでタブを開く');
  // キーで横の一覧だけを閉じ、親の行からもう一度開ける
  key('down');
  key('right');
  await sees('会話を再開');
  key('left');
  await gone('会話を再開');
  click('menuitem', 'Claude Code のほかの項目');
  click('menuitem', '会話を再開');
  await until(() => assert.equal(tabCount(2), 3));
  await reads(front(2), '引数: --model|haiku|--resume');
});

test('ターミナルの見出しに、claude の情報が出る。名前を付けると、タブの名前にもなり、空にすると戻る', async () => {
  const tab = front(2);
  const status = { session_name: '費用を減らす', model: { display_name: 'Opus 9.1' }, effort: { level: 'low' }, context_window: { used_percentage: 41.6 }, version: '1' };
  cli(['tab', 'send', tab, '--enter', '--', `status ${JSON.stringify(status)}`]);
  await sees('Opus 9.1 / low');
  await sees('42%');
  shot('見出し');
  click('button', '費用を減らす の名前を変更');
  type('mine');
  key('return');
  await sees('mine の名前を変更');
  await until(() => assert.equal(screen().split('mine を閉じる').length, 3, 'タブと見出しの両方'));
  click('button', 'mine の名前を変更');
  key('delete');
  key('return');
  await sees('費用を減らす の名前を変更');
  await gone('mine を閉じる');
  // オフにすると、次に届いたときに消える
  cli(['config', 'set', 'plugins.claude.session_info', 'false']);
  cli(['tab', 'send', tab, '--enter', '--', `status ${JSON.stringify(status)}`]);
  await gone('Opus 9.1 / low');
  cli(['config', 'reset', 'plugins.claude.session_info']);
});

test('プラグインのコマンドにも、ショートカットを付けられる', async () => {
  for (const [id, keys] of [['start', 'ctrl+alt+c'], ['fork', 'ctrl+alt+f']]) cli(['config', 'set', `shortcuts.claude.${id}`, keys]);
  cli(['task', 'open', 1]);
  const before = rows('tab', 'list', '--task', 1).map(([tab]) => tab);
  const opened = (text) =>
    until(() => {
      const tab = front(1);
      assert.ok(tab && !before.includes(tab), 'タブが開かない');
      const output = read(tab);
      assert.ok(output.includes(text), output);
    });
  await wait(500);
  key('c', 'ctrl', 'option');
  await opened('引数: --model|haiku');
  // 右クリックのメニューのものは、使っているタブで動かす
  await sees('Claude Code を閉じる');
  key('f', 'ctrl', 'option');
  await opened('--fork-session');
  for (const [tab] of rows('tab', 'list', '--task', 1)) if (!before.includes(tab)) cli(['tab', 'close', tab, '--force']);
  for (const id of ['start', 'fork']) cli(['config', 'reset', `shortcuts.claude.${id}`]);
});
/** 何も動いていない。 */
const idle = (tab) => until(() => assert.equal(rows('tab', 'list').find(([name]) => name === tab)[2] ?? '', ''));
/** 最後に動いた、偽の claude・codex の会話の番号。 */
const talk = (tab) => /会話: (\w+)/.exec(read(tab).split('引数:').at(-2))[1];
/** これまでに動いた、偽の claude・codex の設定ディレクトリ（ホームからのパス。無ければ「なし」）。 */
const accounts = (tab, ...expected) => until(() => assert.deepEqual([...read(tab).matchAll(/設定: (.*)/g)].map(([, folder]) => folder.replace(`${home}/`, '')), expected));
/** タブの名前の後ろに出ている、短い文字。 */
const badge = (tab, expected) => until(() => assert.equal(JSON.parse(cli(['tab', 'list', '--json'])).find((one) => one.tab === tab).label, expected));
/** 「+」の隣のメニューから開き、前に出たタブ。横に開く一覧があれば、その行も渡す。 */
async function openFrom(task, ...items) {
  const before = front(task);
  click('popupbutton', '種類を選んでタブを開く');
  for (const item of items) click('menuitem', item);
  return nextFront(task, before);
}

test('会話を分岐し、別のタスクの worktree で任せる', async () => {
  cli(['task', 'open', 1]);
  const first = cli(['tab', 'open', '--task', 1]);
  cli(['tab', 'send', first, '--enter', 'mkdir -p sub && cd sub && ~/bin/claude']);
  await reads(first, '場所: sub');
  cli(['tab', 'focus', first]);
  await sees('Claude Code を閉じる');
  menu('AXRadioButton', 'Claude Code');
  click('menuitem', '会話を分岐');
  await until(() => assert.notEqual(front(1), first));
  const second = front(1);
  await reads(second, `|--resume|${talk(first)}|--fork-session`);
  await reads(second, '場所: sub');
  // スキルに書いてある形のまま、中のシェルで
  const shell = cli(['tab', 'open', '--task', 3]);
  const count = rows('task', 'list').length;
  cli(['tab', 'send', shell, '--enter', `id=$("$TASK_CLI" task add 'other' --worktree) && TASK_ID=$id "$TASK_CLI" claude start '直して'`]);
  await until(() => assert.equal(rows('task', 'list').length, count + 1), 20000);
  const [other, folder] = await made();
  const [third] = await until(() => rows('tab', 'list', '--task', other).find(([, , command]) => command === 'claude') ?? assert.fail('claude が無い'), 20000);
  await reads(third, `場所: ${basename(folder)}`);
  await reads(third, '|--|直して');
  assert.equal(front(1), second);
  for (const tab of [first, second, shell]) cli(['tab', 'close', tab, '--force']);
  cli(['task', 'remove', other, '--force']);
  assert.ok(!existsSync(folder));
});

test('アカウントを名前で選んで起動し、分岐と再開も、元のアカウントで開く', async () => {
  cli(['config', 'set', 'plugins.claude.accounts', '仕事=~/.claude-work, 個人=~/.claude-home']);
  await settings('プラグイン');
  click('button', 'Claude Code バージョン');
  await sees('"3 件"');
  click('button', 'アカウント');
  await sees('ログイン中のアカウント');
  await sees('見本の会社 · Ultra');
  await sees('81% 使用済み');
  await sees('"Fable"');
  // 並べ替えると、普段のログインも動き、「⌄」のメニューも同じ順になる
  const order = () => rows('plugin', 'page', 'claude', 'accounts').map(([value]) => value);
  const move = (row, place) => cli(['plugin', 'page', 'claude', 'accounts', '--action', 'move', '--row', row, '--text', place]);
  move('', 3);
  assert.deepEqual(order(), ['~/.claude-work', '~/.claude-home', '']);
  assert.match(config(), /accounts = "仕事=~\/\.claude-work, 個人=~\/\.claude-home, ="/);
  assert.deepEqual(rows('plugin', 'choices', 'claude', 'config_dir').map(([value]) => value), order());
  move('~/.claude-home', 1);
  assert.deepEqual(order(), ['~/.claude-home', '~/.claude-work', '']);
  move('', 1);
  move('~/.claude-work', 2);
  assert.deepEqual(order(), ['', '~/.claude-work', '~/.claude-home']);
  assert.match(config(), /accounts = "仕事=~\/\.claude-work, 個人=~\/\.claude-home"/);
  // 前の版で「設定ディレクトリ」に書いたものも並び、切り替えても残る
  cli(['config', 'set', 'plugins.claude.config_dir', '~/.mine']);
  assert.equal(order().at(-1), '~/.mine');
  cli(['plugin', 'page', 'claude', 'accounts', '--action', 'use', '--row', '']);
  assert.equal(order().at(-1), '~/.mine');
  cli(['plugin', 'page', 'claude', 'accounts', '--action', 'remove', '--row', '~/.mine']);
  assert.deepEqual(order(), ['', '~/.claude-work', '~/.claude-home']);
  // 使用量は、オフにすると聞かない
  cli(['config', 'set', 'plugins.claude.usage', 'false']);
  await gone('使用済み');
  cli(['config', 'reset', 'plugins.claude.usage']);
  await sees('42% 使用済み');
  // 追加は、途中でやめれば、何も残さない
  const added = () => (existsSync(join(data(), 'plugin-data/claude/accounts')) ? readdirSync(join(data(), 'plugin-data/claude/accounts')) : []);
  writeFileSync(join(home, 'bin/hold'), '');
  click('button', 'アカウントを追加');
  await sees('ブラウザーでログインしてください');
  await until(() => assert.equal(added().length, 1));
  click('button', 'キャンセル');
  await gone('ブラウザーでログインしてください');
  assert.deepEqual(added(), []);
  rmSync(join(home, 'bin/hold'));
  click('button', 'アカウントを追加');
  await sees('new@example.com');
  click('popupbutton', 'new@example.com のほかの操作');
  click('menuitem', '名前を変更');
  await sees('"名前"');
  type('extra');
  key('return');
  await until(() => assert.match(config(), /, extra=~\/Library\//));
  await sees('"extra"');
  shot('アカウントのページ');
  // 使っていたものを外すと、普段のログインに戻る。フォルダは残る
  click('button', '切り替え', { nth: 2 });
  await until(() => assert.match(config(), /config_dir = "~\/Library\//));
  await until(() => assert.equal(screen('切り替え').match(/切り替え/g).length, 3));
  click('popupbutton', 'new@example.com のほかの操作');
  click('menuitem', '登録を外す');
  await gone('new@example.com');
  assert.doesNotMatch(config(), /extra|config_dir = "~/);
  assert.equal(added().length, 1);
  click('button', '切り替え', { nth: 0 });
  await until(() => assert.match(config(), /config_dir = "~\/\.claude-work"/));
  close();
  await gone('設定の分類');
  cli(['task', 'open', 3]);
  const work = await openFrom(3, 'Claude Code');
  await accounts(work, '.claude-work');
  await badge(work, '仕事');
  await sees('"Claude Code 仕事"');
  shot('タブのアカウント');
  // このプロジェクトのものと違うアカウントを、メニューで選ぶ
  const usual = await openFrom(3, 'Claude Code のほかの項目', 'アカウント選択', 'me@example.com');
  await accounts(usual, 'なし');
  await badge(usual, null);
  const home2 = await openFrom(3, 'Claude Code のほかの項目', 'アカウント選択', '個人');
  await accounts(home2, '.claude-home');
  await badge(home2, '個人');
  cli(['tab', 'close', home2, '--force']);
  cli(['tab', 'focus', usual]);
  await sees('Claude Code 2 を閉じる');
  menu('AXRadioButton', 'Claude Code 2');
  click('menuitem', '会話を分岐');
  await until(() => assert.notEqual(front(3), usual));
  const forked = front(3);
  await reads(forked, `|--resume|${talk(usual)}|--fork-session`);
  await accounts(forked, 'なし');
  // 会話の中から任せると、同じアカウントになる。別のプロジェクトなら、そこに決めたもの
  const [same, elsewhere] = [3, 1].map((from) => cli(['claude', 'start', '頼む'], { from, tab: usual }));
  await accounts(same, 'なし');
  await accounts(elsewhere, '.claude-work');
  for (const tab of [same, elsewhere]) cli(['tab', 'close', tab, '--force']);
  cli(['tab', 'send', work, '\x03']);
  await idle(work);
  await badge(work, null);
  // 自分で打って起動しても、出る
  cli(['tab', 'send', work, '--enter', 'CLAUDE_CONFIG_DIR=~/.claude-work ~/bin/claude']);
  await badge(work, '仕事');
  // 名前でも、会話の ID だけでも、そのアカウントで開く
  const named = cli(['claude', 'start', '--account', '個人', '直して'], { from: 3 });
  await reads(named, '|--|直して');
  await accounts(named, '.claude-home');
  await badge(named, '個人');
  assert.throws(() => cli(['claude', 'start', '--account', 'しごと'], { from: 3 }), /アカウントが見つかりません: しごと/);
  mkdirSync(join(home, '.claude-home/projects/x'), { recursive: true });
  writeFileSync(join(home, '.claude-home/projects/x/s7.jsonl'), '');
  const resumed = cli(['claude', 'resume', 's7'], { from: 3 });
  await accounts(resumed, '.claude-home');
  for (const tab of [work, usual, forked, named, resumed]) cli(['tab', 'close', tab, '--force']);
  for (const item of ['config_dir', 'accounts']) cli(['config', 'reset', `plugins.claude.${item}`]);
  // 選べるものが無くなれば、メニューに並べない
  click('popupbutton', '種類を選んでタブを開く');
  click('menuitem', 'Claude Code のほかの項目');
  await sees('会話を再開');
  await gone('アカウント選択');
  key('escape');
  key('escape');
});

test('モデルの一覧は、版が変わったときだけ聞き直す', async () => {
  const before = asked();
  cli(['plugin', 'choices', 'claude', 'model']);
  assert.equal(asked(), before);
  setVersion('2');
  assert.match(cli(['plugin', 'choices', 'claude', 'model']), /Opus 9\.1/);
  assert.equal(asked(), before + 1);
});

test('作業の状態が、タブとサイドバーに出て、見ると消える', async () => {
  const [, first, second] = rows('tab', 'list', '--task', 2).map(([tab]) => tab);
  cli(['tab', 'focus', second]);
  say(first, 'working');
  await has(first, 'working');
  await sees('作業中 Claude Code');
  say(first, 'blocked', 'ok?');
  await sees('確認待ち Claude Code');
  cli(['task', 'open', 1]);
  await sees('確認待ちsecond');
  // 折りたたむと、プロジェクトの側に出る
  click('button', 'web-app のタスク一覧を折りたたむ');
  await sees('web-app 確認待ち');
  click('button', 'web-app のタスク一覧を展開');
  say(first, 'done');
  await sees('完了second');
  cli(['tab', 'focus', first]);
  key('shift');
  await has(first, '');
  // 何も言わずに終わったものの「作業中」は残らない
  say(first, 'working');
  await has(first, 'working');
  key('c', 'ctrl');
  await has(first, '');
  cli(['tab', 'send', first, '--enter', '~/bin/claude restarted']);
  await reads(first, '引数: restarted');
});

test('見出しには会話の名前と実行時間、タブには短い名前が出る。同じ名前には番号が付く', async () => {
  const [, first, second] = rows('tab', 'list', '--task', 2).map(([tab]) => tab);
  cli(['tab', 'focus', first]);
  // 題に並ぶプログラムの名前と、回る印は除く
  say(first, 'title', '⠙ claude | fix login');
  await sees('fix login の名前を変更');
  assert.ok(!/⠙|claude \|/.test(screen()), '回る印か、プログラムの名前が残った');
  await sees('Claude Code 2 を閉じる');
  cli(['tab', 'name', first, 'ログインの修正']);
  await sees('ログインの修正 を閉じる');
  await gone('Claude Code 2 を閉じる');
  // タスクに紐付けた番号があれば、それ
  cli(['task', 'label', 2, '#7']);
  await sees('#7 を閉じる');
  await sees('#7 2 を閉じる');
  shot('タブの名前');
  cli(['task', 'label', 2, '']);
  await gone('#7');
  say(first, 'working');
  await until(() => assert.match(screen(), /作業中[^\n]*\n?[^\n]*[1-9]s/));
  say(first, 'idle');
  await sees('中断');
  shot('実行時間');
  // 終わったものの名前と時間は残らない
  key('c', 'ctrl');
  await gone('ログインの修正');
  await gone('中断');
  cli(['tab', 'send', first, '--enter', '~/bin/claude']);
  await sees('Claude Code 2 を閉じる');
});

/** アプリの中に出す通知は、試験用の窓にキーを送り、使用中かどうかの判定を待ってから出す。 */
async function focusForNotice() {
  key('shift');
  await wait(1500);
}

test('別のタスクの確認待ちは、アプリの中で知らせ、押すとそこへ移る', async () => {
  const [, tab] = rows('tab', 'list', '--task', 2).map(([tab]) => tab);
  cli(['task', 'open', 1]);
  await focusForNotice();
  cli(['project', 'rename', 1, 'site']);
  say(tab, 'blocked', 'run ls');
  await sees('run ls');
  assert.ok(screen().includes('site ・ second'), 'プロジェクトの表示名が出ていない');
  shot('アプリ内通知');
  cli(['project', 'rename', 1, '']);
  click('button', '開く');
  await until(() => assert.equal(front(2), tab));
  await gone('run ls');
  // 見ているタブのことは、知らせない
  await wait(1500);
  say(tab, 'blocked', 'again');
  await wait(3500);
  assert.ok(!screen('again').includes('AXStaticText = "again"'), '見ているタブのことを知らせた');
});

test('プロジェクトの表示名とアイコンは、CLI からも設定からも変えられ、空にすると戻る', async () => {
  const folder = join(home, 'work/web-app');
  const png = (name, color, ...size) => {
    writeFileSync(join(folder, `${name}.gif`), dot(color));
    execFileSync('sips', ['-s', 'format', 'png', ...size, `${name}.gif`, '--out', `${name}.png`], { cwd: folder, stdio: 'ignore' });
  };
  // 選ぶ画像は、縦長のもの
  png('tall', '906070', '-z', '40', '10');
  png('favicon', '607090');
  const first = () => rows('project', 'list')[0];
  const icon = (name, expected) => until(() => similar(colorOf('AXButton', name, 10), expected));
  cli(['project', 'rename', 1, 'site']);
  cli(['project', 'icon', 1, 'tall.png'], { cwd: folder });
  const tall = [0x90, 0x60, 0x70];
  await icon('site', tall);
  assert.ok(!sameColor(colorOf('AXButton', 'site', 3), tall), '縦長の画像が、枠からはみ出している');
  shot('プロジェクトの表示名とアイコン');
  await projectSettings('site');
  await sees('"アイコン" = "tall.png"');
  shot('プロジェクトの設定');
  fill('表示名', 'page');
  await until(() => assert.equal(first()[1], 'page'));
  fill('表示名', '');
  await until(() => assert.equal(first()[1], 'web-app'));
  click('button', '画像を外す');
  await gone('tall.png');
  assert.equal(first()[3], '');
  close();
  await icon('web-app', [0x60, 0x70, 0x90]);
  for (const name of ['tall', 'favicon']) for (const type of ['gif', 'png']) rmSync(join(folder, `${name}.${type}`));
});

test('通知の種類と内容は、設定で変わる', async () => {
  const [, tab] = rows('tab', 'list', '--task', 2).map(([tab]) => tab);
  const notice = async (state, message) => {
    say(tab, 'idle');
    cli(['task', 'open', 1]);
    await focusForNotice();
    say(tab, state, message);
    await wait(3500);
    return screen();
  };
  // 説明が無ければ、タブの名前と同じ題を出す
  say(tab, 'title', 'fix login');
  assert.ok((await notice('blocked')).includes('fix login'));
  click('button', '閉じる');
  cli(['config', 'set', 'notifications.content', 'false']);
  const hidden = await notice('blocked', 'secret');
  assert.ok(hidden.includes('web-app ・ second') && !/secret|fix login/.test(hidden));
  click('button', '閉じる');
  say(tab, 'title');
  cli(['config', 'set', 'notifications.blocked', 'false']);
  assert.ok(!(await notice('blocked', 'x')).includes('web-app ・ second'));
  assert.ok((await notice('error', 'x')).includes('web-app ・ second'));
  click('button', '閉じる');
  // 完了の後に、要約を付けてもう一度知らせるものがある。2 回は出さない
  assert.ok((await notice('done')).includes('web-app ・ second'));
  click('button', '閉じる');
  say(tab, 'done', 'summary');
  await wait(3500);
  assert.ok(!screen().includes('web-app ・ second'), '同じ完了を 2 回知らせた');
  cli(['config', 'set', 'notifications.active', 'off']);
  assert.ok(!(await notice('done', 'x')).includes('web-app ・ second'));
  for (const item of ['content', 'blocked', 'active']) cli(['config', 'reset', `notifications.${item}`]);
  say(tab, 'idle');
});

test('スクリプトから出した通知は、押すと、そのタブかタスクに移る', async () => {
  const [other, tab] = rows('tab', 'list', '--task', 2).map(([tab]) => tab);
  cli(['tab', 'focus', other]);
  cli(['task', 'open', 1]);
  await gone('Claude Code を閉じる');
  await focusForNotice();
  cli(['notice', 'show', 'ビルドが終わりました', '--detail', '警告が 3 件あります', '--tab', tab]);
  await sees('ビルドが終わりました');
  await sees('警告が 3 件あります');
  await sees('web-app ・ second');
  shot('スクリプトからの通知');
  click('button', '開く');
  await sees('Claude Code を閉じる');
  await until(() => assert.equal(front(2), tab));
  await gone('ビルドが終わりました');
  cli(['task', 'open', 1]);
  await gone('Claude Code を閉じる');
  // 中のターミナルからは、書かなければ、そのタブのもの。タスクの出来事のスクリプトからは、そのタスクのもの
  await focusForNotice();
  cli(['notice', 'show', 'タスクの通知'], { from: 2 });
  await sees('タスクの通知');
  click('button', '開く');
  await sees('Claude Code を閉じる');
  cli(['config', 'set', 'notifications.content', 'false']);
  try {
    await focusForNotice();
    cli(['notice', 'show', 'タイトル', '--detail', '本文', '--task', 1]);
    await sees('タイトル');
    assert.ok(!screen().includes('本文'));
    click('button', '閉じる');
  } finally {
    cli(['config', 'reset', 'notifications.content']);
  }
});

test('プラグインは、作業が終わったときに 1 回だけ動き、自分のしたことでは動かない', async () => {
  const folder = join(data(), 'plugins/watcher');
  const log = () => readFileSync(join(data(), 'plugin-data/watcher/log'), 'utf8').trim().split('\n');
  const events = ['task-added', 'tab-done', 'tab-error'].map((on) => `[[events]]\non = "${on}"\nrun = "./go.sh"\n`);
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, 'plugin.toml'), `id = "watcher"\n${events.join('')}`);
  // タスクを作ると、もう 1 つ作る
  const script = ['echo "$TASK_EVENT ${TASK_TAB-$TASK_ID}" >> "$TASK_PLUGIN_DATA/log"', '[ "$TASK_EVENT" != tab-error ] || { echo why >&2; exit 3; }', '[ "$TASK_EVENT" != task-added ] || "$TASK_CLI" task add again'];
  writeFileSync(join(folder, 'go.sh'), `#!/bin/sh\n${script.join('\n')}\n`, { mode: 0o755 });
  cli(['plugin', 'enable', 'watcher']);
  const count = rows('task', 'list').length;
  const made = cli(['task', 'add', 'loop', '--project', 1]);
  await until(() => assert.equal(rows('task', 'list').length, count + 2));
  // 見ているタブでも動く。作業の途中で、一瞬だけ完了になっても、最後の 1 回だけ
  cli(['task', 'open', 1]);
  const tab = front(1);
  const say = (state) => `printf '\\e]7501;state=${state}\\a'`;
  cli(['tab', 'send', tab, '--enter', `for i in 1 2 3 4 5; do ${say('working')}; sleep 0.3; ${say('done')}; sleep 0.3; done`]);
  await until(() => assert.deepEqual(log(), [`task-added ${made}`, `tab-done ${tab}`]), 15000);
  // 失敗の理由は、記録に残る
  cli(['tab', 'send', tab, '--enter', say('error')]);
  await until(() => assert.match(readFileSync(join(data(), 'log.txt'), 'utf8'), /the event tab-error failed in the plugin watcher: exit status: 3: why/));
  await wait(2500);
  assert.deepEqual(log(), [`task-added ${made}`, `tab-done ${tab}`, `tab-error ${tab}`]);
  assert.equal(rows('task', 'list').length, count + 2);
  for (const [task] of rows('task', 'list').slice(count)) cli(['task', 'remove', task]);
  cli(['plugin', 'disable', 'watcher']);
});

test('入りきらないタブは、状態の印と一緒に一覧に出る', async () => {
  const [, tab] = rows('tab', 'list', '--task', 2).map(([tab]) => tab);
  cli(['config', 'set', 'appearance.status_marks', 'symbol']);
  say(tab, 'blocked');
  for (let i = 0; i < 12; i++) cli(['tab', 'open', '--task', 2]);
  cli(['task', 'open', 2]);
  await sees('開いているタブ（15）');
  shot('記号');
  click('popupbutton', '開いているタブ');
  await until(() => assert.match(screen('確認待ち'), /AXMenuItem "確認待ち Claude Code"/));
  key('escape');
  for (const [extra] of rows('tab', 'list', '--task', 2).slice(3)) cli(['tab', 'close', extra, '--force']);
  await gone('開いているタブ（');
  cli(['config', 'reset', 'appearance.status_marks']);
  say(tab, 'idle');
});

/** ブラウザーの試験のサイトと、開いたタブ */
let site;
let web;
test('アプリの中のブラウザーで、ページを開き、進み、戻り、別のタブで開く', async () => {
  site = await serve({
    '/': '<title>はじめ</title><h1>最初のページ</h1><a href=/next>次へ進む</a> <a href=/aside target=_blank>別のタブで開く</a>',
    '/next': '<title>次</title><h1>2 つ目のページ</h1>',
    '/aside': '<title>脇</title><h1>脇のページ</h1>',
  });
  cli(['task', 'open', 1]);
  web = await openFrom(1, 'ブラウザー');
  act({ set_value: { role: 'textfield', name: 'アドレス', value: site.url('/') } });
  key('return');
  await sees('最初のページ');
  await sees('はじめ を閉じる');
  click('link', '次へ進む');
  await sees('2 つ目のページ');
  click('button', '戻る');
  await sees('最初のページ');
  shot('ブラウザー');
  click('link', '別のタブで開く');
  await sees('脇のページ');
  assert.notEqual(front(1), web);
  key('w', 'cmd');
  await gone('脇のページ');
  cli(['tab', 'focus', web]);
  // 動いていないサーバー。理由が出て、前のページに戻れる
  const dead = await serve({});
  await dead.close();
  cli(['browser', 'go', web, dead.url('/')]);
  await sees('サーバーに接続できません');
  click('button', '戻る');
  await sees('最初のページ');
  assert.throws(() => cli(['browser', 'go', web, 'file:///etc/hosts']), /この URL は開けません/);
});

test('後ろのブラウザーを CLI で操作し、見え方を変えて撮り、要素に付けたメモを、動いているエージェントに渡す', async () => {
  const go = `onclick="this.textContent = '送った: ' + document.querySelector('#name').value"`;
  const shop = await serve({ '/': `<title>注文</title><label>品名 <input id=name></label> <button id=go ${go}>送信</button> <a id=save href="data:text/plain,a" download="伝票.txt">伝票</a>` });
  cli(['plugin', 'enable', 'claude']);
  const agent = cli(['claude', 'start'], { from: 1 });
  const page = cli(['browser', 'open', shop.url('/'), '--task', 1]);
  const run = (act, ...words) => cli(['browser', act, page, ...words]);
  try {
    const [, button] = /"送信" \[(e\d+)\]/.exec(run('read'));
    run('type', '#name', 'りんご 2 個');
    run('click', button);
    run('wait', '--text', '送った: りんご 2 個', '--seconds', 5);
    run('size', '390x844', '--mobile');
    assert.match(run('eval', 'innerWidth'), /^390$/m);
    assert.equal(readFileSync(run('shot')).readUInt32BE(16) % 390, 0, '画像の幅');
    run('size', 'full');
    run('eval', "document.body.style.width = '3000px'");
    run('fit');
    assert.match(run('eval', 'document.scrollingElement.scrollWidth <= document.scrollingElement.clientWidth'), /^true$/m);
    run('zoom', 100);
    run('click', '#save');
    await until(() => assert.equal(readFileSync(join(home, 'Downloads/伝票.txt'), 'utf8'), 'a'));
    assert.equal(rows('browser', 'downloads')[0][3], 'done');
    cli(['config', 'set', 'browser.automation', 'false']);
    assert.throws(() => run('read'), /設定で、CLI からのページの操作がオフ/);
    cli(['config', 'reset', 'browser.automation']);

    run('note', '#go', '大きくする');
    cli(['tab', 'focus', page]);
    await sees('大きくする');
    await until(() => assert.equal(rows('tab', 'list').find(([tab]) => tab === agent)[2], 'claude'), 20000);
    say(agent, 'paste');
    click('popupbutton', 'エージェントに渡す');
    click('menuitem', 'Claude Code に送る');
    await reads(agent, '大きくする');
    assert.match(read(agent), /selector: #go/);
    await gone('大きくする');

    // ターミナルに出た URL も、設定すれば、アプリの中で開く
    cli(['config', 'set', 'browser.links', 'tab']);
    const shell = cli(['tab', 'open', '--task', 1]);
    cli(['tab', 'focus', shell]);
    cli(['tab', 'send', shell, '--enter', `clear; printf '${shop.url('/')}'; cat`]);
    await until(() => assert.equal(rows('tab', 'list').find(([tab]) => tab === shell)[2], 'cat'));
    await sees('cat を閉じる');
    await openLinkAtCursor(() => sees(`クリックで開く: ${shop.url('/')}`));
    await sees('注文 を閉じる');
    const opened = await nextFront(1, shell);
    assert.equal(rows('browser', 'list').find(([tab]) => tab === opened)[1], shop.url('/'));
    for (const tab of [opened, shell]) cli(['tab', 'close', tab, '--force']);
  } finally {
    cli(['config', 'reset', 'browser.links']);
    for (const tab of [agent, page]) cli(['tab', 'close', tab, '--force']);
    await shop.close();
  }
});

test('アプリを開き直しても、動いているものと並びが残る', async () => {
  const [, tab] = rows('tab', 'list', '--task', 2).map(([tab]) => tab);
  say(tab, 'working');
  await has(tab, 'working');
  cli(['tab', 'label', tab, 'mine']);
  const tabs = rows('tab', 'list').map(([name]) => name);
  const file = join(home, 'work/web-app/panel.txt');
  writeFileSync(file, '');
  cli(['panel', 'open', 'files']);
  restart();
  await sees('web-app');
  await sees('panel.txt');
  rmSync(file);
  cli(['panel', 'close']);
  await gone('サイドパネルを閉じる');
  await until(() => assert.deepEqual(rows('tab', 'list').map(([name]) => name), tabs));
  cli(['tab', 'focus', tab]);
  await has(tab, 'working');
  await badge(tab, 'mine');
  await sees('Claude Code mine"');
  cli(['tab', 'label', tab, '']);
  await badge(tab, null);
  await reads(tab, '引数:');
});

test('ブラウザーのタブは、開き直すと、見ていたページから始まる', async () => {
  // 開き直したときに前に出ていたので、まだ読み込んでいることがある
  await until(() => assert.deepEqual(rows('browser', 'list').filter(([tab]) => tab === web), [[web, site.url('/'), 'はじめ', 'false']]), 20000);
  cli(['tab', 'focus', web]);
  await sees('最初のページ');
  cli(['tab', 'close', web]);
  await gone('最初のページ');
  await site.close();
});

test('Codex も、設定した引数を付けて開き、会話を再開できる', async () => {
  cli(['plugin', 'enable', 'codex']);
  const choices = (key) => rows('plugin', 'choices', 'codex', key).map(([value]) => value);
  assert.deepEqual(choices('model'), ['', 'gpt-a', 'gpt-b']);
  assert.deepEqual(choices('effort'), ['', 'low', 'high']);
  cli(['config', 'set', 'plugins.codex.model', 'gpt-b']);
  assert.deepEqual(choices('effort'), ['', 'low']);
  cli(['config', 'set', 'plugins.codex.effort', 'low']);
  // 権限は、まとめて選ぶ。個別に変えるとカスタムになり、同じ組み合わせに戻すと名前に戻る
  await settings('プラグイン');
  click('button', 'Codex バージョン');
  await sees('各アカウントの設定 共通');
  click('popupbutton', '各アカウントの設定 共通');
  click('statictext', '個別');
  await until(() => assert.equal(new Map(rows('config', 'list')).get('plugins.codex.account_settings'), 'separate'));
  cli(['config', 'reset', 'plugins.codex.account_settings']);
  await sees('各アカウントの設定 共通');
  click('popupbutton', '権限 指定なし');
  click('statictext', '自動で承認');
  await until(() => {
    const list = new Map(rows('config', 'list'));
    const permissions = ['sandbox', 'approval', 'reviewer'].map((key) => list.get(`plugins.codex.${key}`));
    assert.deepEqual(permissions, ['workspace-write', 'on-request', 'auto_review']);
  });
  await sees('権限 自動で承認');
  shot('権限');
  cli(['config', 'set', 'plugins.codex.approval', 'never']);
  await sees('権限 カスタム');
  await sees('承認ポリシー never');
  shot('権限-カスタム');
  cli(['config', 'set', 'plugins.codex.approval', 'on-request']);
  await sees('権限 自動で承認');
  close();
  await gone('設定の分類');
  const options = '--no-daemon|-c|tui.status_line=["model-with-reasoning","thread-id"]|--model|gpt-b|--sandbox|workspace-write|--ask-for-approval|on-request|-c|approvals_reviewer=auto_review|-c|model_reasoning_effort=low';
  // サブコマンドと同じ名前の指示
  const started = cli(['codex', 'start', 'review'], { from: 1 });
  await reads(started, `引数: ${options}|--|review`);
  await until(() => assert.equal(rows('tab', 'list', '--task', 1).find(([tab]) => tab === started)[2], 'codex'));
  cli(['task', 'open', 1]);
  click('popupbutton', '種類を選んでタブを開く');
  click('menuitem', 'Codex のほかの項目');
  click('menuitem', '会話を再開');
  await until(() => assert.notEqual(front(1), started));
  await reads(front(1), `引数: ${options}|resume`);
  shot('Codex');
  // 分割した先で開く
  const left = front(1);
  click('popupbutton', 'タブを分割');
  click('menuitem', 'Codex');
  await until(() => assert.notEqual(front(1), left));
  await reads(front(1), `引数: ${options}`);
  await sees('このタブだけを広げる');
  shot('分割した先の Codex');
  cli(['tab', 'close', front(1), '--force']);
});

test('Codex の会話も、覚える設定にすると、元のアカウントで分岐できる', async () => {
  cli(['config', 'set', 'plugins.codex.accounts', '仕事=~/.codex-work']);
  cli(['task', 'open', 3]);
  const first = cli(['codex', 'start', '--account', '仕事'], { from: 3 });
  await accounts(first, '.codex-work');
  assert.ok(existsSync(join(home, '.codex-work')), '無いフォルダだと、本物は起動しない');
  assert.throws(() => cli(['codex', 'fork', first]), /このタブの会話が分かりません/);
  cli(['config', 'set', 'plugins.codex.remember', 'true']);
  const second = cli(['codex', 'start', '--account', '仕事'], { from: 3 });
  await accounts(second, '.codex-work');
  await badge(second, '仕事');
  cli(['tab', 'focus', second]);
  await sees('"Codex 2 仕事"');
  menu('AXRadioButton', 'Codex 2 仕事');
  click('menuitem', '会話を分岐');
  await until(() => assert.notEqual(front(3), second));
  const forked = front(3);
  await reads(forked, `|fork|${talk(second)}`);
  await accounts(forked, '.codex-work');
  // 中断した後に、自分で起動した codex（hook を持たない）を、前の会話と取り違えない
  cli(['tab', 'send', forked, '\x03']);
  await idle(forked);
  cli(['tab', 'send', forked, '--enter', '~/bin/codex']);
  await accounts(forked, '.codex-work', 'なし');
  assert.throws(() => cli(['codex', 'fork', forked]), /このタブの会話が分かりません/);
  for (const tab of [first, second, forked]) cli(['tab', 'close', tab, '--force']);
  for (const item of ['accounts', 'remember']) cli(['config', 'reset', `plugins.codex.${item}`]);
});

test('ターミナルに出たファイルを ⌘ を押しながらクリックすると、選んだエディターで、その行が開く', async () => {
  const folder = join(home, 'work/web-app/src');
  const file = join(folder, 'メモ a.md');
  mkdirSync(folder, { recursive: true });
  writeFileSync(file, 'x\n');
  await settings('エディター');
  click('popupbutton', 'ファイルを開くアプリ');
  await sees('Vim');
  shot('エディターの設定');
  click('statictext', 'Vim');
  await until(() => assert.match(config(), /editor = "vim"/));
  close();
  await gone('設定の分類');
  const shell = cli(['tab', 'open', '--task', 1]);
  cli(['tab', 'focus', shell]);
  // cd した先の相対パス。cat が動いている間、カーソルは、出したパスのすぐ右にある
  cli(['tab', 'send', shell, '--enter', "cd src; clear; printf 'error: メモ a.md:12:5'; cat"]);
  await until(() => assert.equal(rows('tab', 'list').find(([tab]) => tab === shell)[2], 'cat'));
  await sees('cat を閉じる');
  await openLinkAtCursor(async () => {
    await sees('⌘ を押しながらクリックで開く: メモ a.md:12:5');
    shot('リンク');
  });
  const opened = await nextFront(1, shell);
  await until(() => assert.equal(read(opened).normalize().split('\n').at(-1), `引数: +call cursor(12, 5)|${file}`.normalize()));
  // エディターを終えると、シェルも終わり、タブが閉じる。開いて 5 秒のうちなら、閉じずに知らせる。
  // 裏からマウスを使った直後は、キーが届かないことがあるので、CLI から打つ
  cli(['tab', 'send', opened, '\x04']);
  const left = () => rows('tab', 'list').some(([tab]) => tab === opened);
  await until(() => assert.ok(!left() || screen().includes('シェルが終了しました')));
  if (left()) cli(['tab', 'close', opened]);
  cli(['tab', 'close', shell, '--force']);
  assert.throws(() => cli(['config', 'set', 'general.editor', 'no-such']), /vim/);
  cli(['config', 'reset', 'general.editor']);
});

test('言語を変えると、開き直さずに、画面・メニュー・CLI・プラグインの文が替わる', async () => {
  const wrong = () => cli(['config', 'set', 'terminal.font_sise', 1]);
  cli(['task', 'open', 1]);
  try {
    await settings('一般');
    // 英語を出すのはリリースのときなので、画面では選べない
    cli(['config', 'set', 'general.language', 'en']);
    // 開いている設定の画面と、その後ろ
    await sees('Settings categories');
    await sees('Ask before closing a tab');
    shot('英語');
    click('button', 'Plugins');
    await sees('Opens Claude Code in a tab.');
    close();
    await gone('Settings categories');
    await sees('Search projects and tasks');
    await sees('Terminal input');
    const before = tabCount(1);
    choose('File', 'New Tab');
    await until(() => assert.equal(tabCount(1), before + 1));
    assert.throws(wrong, /Setting not found/);
    assert.match(cli(['help']), /^Usage: /);
    cli(['plugin', 'enable', 'claude']);
    assert.throws(() => cli(['claude', 'fork', front(1)], { from: 1 }), /Can't tell which conversation/);
    restart();
    await sees('Search projects and tasks');
    choose('File', 'Close Tab');
    await until(() => assert.equal(tabCount(1), before));
  } finally {
    cli(['config', 'set', 'general.language', 'ja']);
  }
  await sees('プロジェクト・タスクを検索');
  assert.throws(wrong, /設定の項目が見つかりません/);
});

test('プラグインのページは、ターミナルと並べて開け、開き直しても残り、無効にしても閉じられる', async () => {
  const folder = join(data(), 'plugins/memo');
  mkdirSync(join(folder, 'page'), { recursive: true });
  writeFileSync(join(folder, 'plugin.toml'), 'id = "memo"\n[[pages]]\nid = "main"\ntitle = "メモ帳"\nfile = "./page/メモ.html"\nmenu = "tab-new"\n[[commands]]\nid = "say"\ntitle = "say"\nrun = "say.sh"\n');
  writeFileSync(join(folder, 'say.sh'), '#!/bin/sh\necho "<$1> $TASK_ID"\n', { mode: 0o755 });
  writeFileSync(join(folder, 'page/メモ.html'), '<!doctype html><h1>まだ</h1><input aria-label="書く所"><button>頼む</button><p></p><p id="kept"></p><script type="module" src="main.js"></script>');
  writeFileSync(
    join(folder, 'page/main.js'),
    `const h1 = document.querySelector('h1');
h1.textContent = '動いた ' + location.origin;
const language = document.body.appendChild(document.createElement('div'));
const showLanguage = () => (language.textContent = '使用言語 ' + document.documentElement.lang);
new MutationObserver(showLanguage).observe(document.documentElement, { attributeFilter: ['lang'] });
showLanguage();
const input = document.querySelector('input');
input.oninput = () => (h1.textContent = '書いた ' + input.value);
// 使った後に離れると、1 度だけ、自分で戻ろうとする（返事を待って入力欄に戻る、チャットのようなページ）
addEventListener('blur', () => input.value && setTimeout(() => input.focus(), 300), { once: true });
addEventListener('keydown', ({ key }) => (document.querySelector('p').textContent = '押した ' + key));
const kept = document.querySelector('#kept');
document.querySelector('button').onclick = async () => {
  kept.textContent = '答え: ' + (await plugin.run('say', 'a b'));
  await plugin.save({ count: 1 });
  kept.textContent += ' 覚えた: ' + (await plugin.load()).count;
};
const before = await plugin.load();
if (before) kept.textContent = '前に覚えた: ' + before.count;
`,
  );
  cli(['plugin', 'enable', 'memo']);
  cli(['task', 'open', 1]);
  const tabs = () => JSON.parse(cli(['tab', 'list', '--task', 1, '--json']));
  const shell = cli(['tab', 'open', '--task', 1]);
  cli(['tab', 'focus', shell]);
  const before = tabs().length;
  act({ click: { role: 'popupbutton', name: '種類を選んでタブを開く' } }, { click: { role: 'menuitem', name: 'メモ帳' } });
  await sees('動いた plugin://memo');
  await sees('メモ帳 を閉じる');
  const page = tabs().find(({ front }) => front);
  assert.equal(page.kind, 'memo.main');
  assert.throws(() => cli(['tab', 'send', page.tab, 'x']), /ターミナルのタブではありません/);
  assert.throws(() => cli(['tab', 'open', '--task', 1, '--kind', 'memo.typo']), /この種類のタブは開けません: memo\.typo/);
  // ページの入力欄に打て、⌃Tab で隣のタブへ移れる
  act({ click: { role: 'textfield', name: '書く所' } }, { press_key: { key: 'a' } });
  await sees('書いた a');
  await sees('使用言語 ja');
  try {
    cli(['config', 'set', 'general.language', 'en']);
    await sees('使用言語 en');
    await sees('書いた a');
  } finally {
    cli(['config', 'set', 'general.language', 'ja']);
  }
  await sees('使用言語 ja');
  key('tab', 'ctrl', 'shift');
  await until(() => assert.equal(front(1), shell));
  // 隠れたページが自分で入力欄に戻ろうとしても、打っている続きは、見えているターミナルに入る
  await wait(500);
  key('c');
  await reads(shell, '% c');
  cli(['tab', 'focus', page.tab]);
  await sees('書いた a');
  // ほかのグループをまとめて閉じても、入力中のページは作り直さない
  const diff = cli(['tab', 'open', '--task', 1, '--kind', 'diff']);
  cli(['tab', 'split', diff, '--kind', 'diff']);
  await sees('コミットしていない変更 を閉じる');
  menu('AXRadioButton', 'コミットしていない変更');
  click('menuitem', 'タブグループを閉じる');
  await gone('コミットしていない変更 を閉じる');
  assert.equal(tabs().length, before + 1);
  await sees('書いた a');
  // ページを 2 つ並べても、中を押したほうが使っているほうになり、タブで移れば、移ったほうに打てる
  const other = cli(['tab', 'split', page.tab, '--kind', 'memo.main']);
  await sees('メモ帳 2 を閉じる');
  act({ click: { role: 'textfield', name: '書く所', nth: 1 } });
  await until(() => assert.equal(front(1), other));
  // 別のタスクに移っても、書きかけのものが残る。移った先にタブが無くても、隠れたページには打てない
  const empty = cli(['task', 'add', '空', '--project', 1]);
  for (const [tab] of rows('tab', 'list', '--task', empty)) cli(['tab', 'close', tab]);
  cli(['task', 'open', empty]);
  await sees('タブがありません');
  key('b');
  cli(['task', 'open', 1]);
  await sees('書いた a');
  assert.ok(!screen().includes('書いた b'), '隠れたページに打てた');
  cli(['task', 'remove', empty]);
  act({ click: { role: 'AXRadioButton', name: 'メモ帳' } }, { press_key: { key: 'q' } });
  await sees('押した q');
  assert.equal(front(1), page.tab);
  cli(['tab', 'close', other]);
  // コマンドを動かした結果と、タブに覚えたものを受け取る。色は、アプリと同じ
  click('button', '頼む');
  await sees('答え: <a b> 1 覚えた: 1');
  // 分けた隣は、ターミナル
  key('d', 'cmd');
  await until(() => assert.equal(tabs().length, before + 2));
  const beside = front(1);
  await reads(beside, '%');
  key('a');
  await reads(beside, '% a');
  shot('ページ');
  // 右のサイドパネルは、同じプラグインのタブとは別に覚える
  const manifest = join(folder, 'plugin.toml');
  writeFileSync(manifest, `${readFileSync(manifest, 'utf8')}[[pages]]\nid = "side"\ntitle = "横のメモ"\nfile = "./page/横.html"\nmenu = "panel"\n`);
  writeFileSync(join(folder, 'page/横.html'), '<!doctype html><h1></h1><button>横に保存</button><p></p><script type="module" src="side.js"></script>');
  writeFileSync(
    join(folder, 'page/side.js'),
    `document.querySelector('h1').textContent = '動いた ' + location.origin;
const kept = document.querySelector('p');
const count = async () => (await plugin.load())?.count ?? 0;
kept.textContent = '横の前の値 ' + await count();
document.querySelector('button').onclick = async () => {
  const next = (await count()) + 1;
  try {
    await plugin.save({ count: next });
    kept.textContent = '横に覚えた ' + await count();
  } catch {
    kept.textContent = '保存できず、横の値は ' + await count();
  }
};`,
  );
  cli(['panel', 'open', 'memo.side']);
  key('l', 'cmd');
  cli(['plugin', 'enable', 'memo']);
  cli(['panel', 'open', 'memo.side']);
  await sees('横のメモ');
  // 左のページは、打ったので「書いた …」に変わっている
  await sees('動いた plugin://memo');
  await sees('横の前の値 0');
  click('button', '横に保存');
  await sees('横に覚えた 1');
  // 試験用の DB でパネルへの書き込みだけを断る。失敗はページに届き、開閉や再起動で失敗した値が復活しない。
  {
    using db = new DatabaseSync(join(data(), 'state.db'), { timeout: 5000 });
    db.exec("CREATE TRIGGER reject_panel BEFORE INSERT ON screen WHEN NEW.part = 'panel' BEGIN SELECT RAISE(ABORT, 'full'); END");
    try {
      click('button', '横に保存');
      await sees('保存できず、横の値は 1');
    } finally {
      db.exec('DROP TRIGGER reject_panel');
    }
  }
  shot('サイドパネルのページ');
  cli(['panel', 'close']);
  restart();
  await sees('動いた plugin://memo');
  await sees('前に覚えた: 1');
  cli(['panel', 'open', 'memo.side']);
  await sees('横の前の値 1');
  cli(['panel', 'close']);
  cli(['plugin', 'disable', 'memo']);
  await sees('「memo.main」を表示できません');
  // キーボードを受け取らない中身に移ったら、前に使っていたターミナルにも入らない
  cli(['tab', 'focus', page.tab]);
  await wait(500);
  key('x');
  await wait(500);
  assert.doesNotMatch(read(beside), /x/);
  key('w', 'cmd');
  await until(() => assert.equal(tabs().length, before + 1));
  for (const tab of [beside, shell]) cli(['tab', 'close', tab]);
});

test('プラグインのページから、アプリの操作・本体の画面・ほかのプラグイン・利用者のファイル・外のサイトに届かない', async () => {
  // 外のサイトの代わり。届いた要求を残す
  const asked = [];
  const server = createServer(({ url }, response) => {
    asked.push(url);
    response.end();
  });
  // 途中で落ちても、試験が終われるように
  server.unref();
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  const outside = `http://127.0.0.1:${server.address().port}`;
  await fetch(`${outside}/check`);
  const folder = join(data(), 'plugins/attack');
  cpSync(join(root, 'scripts/e2e/attack'), folder, { recursive: true });
  writeFileSync(join(folder, 'outside.js'), `export const outside = '${outside}';\n`);
  symlinkSync(join(data(), 'config.toml'), join(folder, 'link'));
  for (const plugin of ['memo', 'attack']) cli(['plugin', 'enable', plugin]);
  const before = [config(), rows('task', 'list')];
  const tabs = ['main', 'leave'].map((page) => cli(['tab', 'open', '--task', 1, '--kind', `attack.${page}`]));
  for (const tab of tabs) cli(['tab', 'focus', tab]);
  await wait(1000);
  cli(['tab', 'focus', tabs[0]]);
  await sees('全部試した 25');
  shot('届かない');
  // 自分のファイルは読める（試し方が壊れていて、全部が止まったように見えているのではない）
  const seen = screen();
  assert.deepEqual([...new Set([...seen.matchAll(/届いた: ([^\n"]+)/g)].map(([, name]) => name))], ['自分のファイル']);
  assert.ok(!seen.includes('broadcasthost'), '/etc/hosts の中身が見えた');
  assert.deepEqual(asked, ['/check']);
  assert.deepEqual([config(), rows('task', 'list')], before);
  for (const tab of tabs) cli(['tab', 'close', tab]);
  for (const plugin of ['memo', 'attack']) cli(['plugin', 'disable', plugin]);
});

test('GitHub の PR と CI をサイドパネルで見て、PR を作ると、押した 1 回だけ書き込まれる', async () => {
  // 偽の gh と、送り先が隣のフォルダのリポジトリ。外には何も届かない
  const gh = join(home, 'gh');
  cli(['config', 'set', 'plugins.github.command', prepareGh(gh)]);
  const app = repository(join(home, 'work/github'));
  const added = cli(['project', 'add', app.folder]);
  const task = cli(['task', 'add', 'login', '--project', added]);
  // タスクの中のターミナルから呼んだときと同じ
  const inside = { cwd: app.folder, from: task };
  try {
    cli(['plugin', 'enable', 'github']);
    cli(['task', 'open', task]);
    cli(['panel', 'open', 'github.side']);
    await sees('ログインの後に、開いていたページへ戻す');
    await sees('変更を依頼されています');
    click('button', '失敗 CI / test (ubuntu) 2 分 10 秒');
    await sees('Process completed with exit code 1.');
    try {
      cli(['config', 'set', 'general.language', 'en']);
      await sees('Changes were requested');
      await sees('Process completed with exit code 1.');
    } finally {
      cli(['config', 'set', 'general.language', 'ja']);
    }
    await sees('変更を依頼されています');
    shot('GitHub のサイドパネル');
    // 本文に細工があっても、動かず、画面にも重ならない
    const tab = cli(['github', 'open', 12], inside);
    cli(['tab', 'focus', tab]);
    await sees('安全な文');
    await sees('#12 ログインの後に、開いていたページへ戻す');
    assert.ok(!screen().includes('右から左\u202e'), '並びを逆にする文字');
    shot('GitHub の PR');
    // コードとは別のリポジトリから Issue を取り込む。PR とほかのプロジェクトの設定は変わらない
    await projectSettings('github');
    click('button', 'プラグイン');
    await sees('Issue の検索先（任意）');
    fill('Issue の検索先（任意）', 'example/issues');
    const repo = (id) => new Map(rows('config', 'list', '--project', id)).get('plugins.github.issue_repo') ?? '';
    await until(() => assert.equal(repo(added), 'example/issues'));
    assert.equal(repo(1), '');
    close();
    await gone('設定の分類');
    const source = gitHub(gh);
    for (const issue of source.issues) {
      issue.repository.nameWithOwner = 'example/issues';
      issue.url = `https://github.com/example/issues/issues/${issue.number}`;
    }
    setGitHub(gh, source);
    click('button', '新しいタスク');
    await sees('GitHub の Issue から取り込む');
    click('button', 'GitHub の Issue から取り込む');
    await sees('ログインすると、いつもトップページに戻る');
    assert.ok(askedOf(gh).some(({ variables }) => variables?.words?.startsWith('repo:example/issues is:issue ')));
    shot('Issue の取り込み');
    key('return');
    await sees('紐付け: example/issues#7 ログインすると、いつもトップページに戻る');
    click('radiobutton', '作成しない');
    act({ click: { role: 'button', name: '作成' } });
    const taken = await until(() => rows('task', 'list').find(([, , title]) => title === 'ログインすると、いつもトップページに戻る')?.[0] ?? assert.fail('まだ無い'));
    await sees('紐付けた Issue');
    shot('紐付けた Issue');
    cli(['task', 'open', task]);
    await gone('紐付けた Issue');
    cli(['task', 'remove', taken, '--force']);
    // PR が無くなると、作る画面になる。エージェントは下書きを渡せるが、作ることはできない
    const state = gitHub(gh);
    setGitHub(gh, { ...state, pulls: state.pulls.filter(({ number }) => number !== 12) });
    assert.throws(() => cli(['github', 'write', '{"act":"create"}'], inside), /プラグインの画面で操作したときだけ実行できます/);
    act({ click: { role: 'button', name: '更新', nth: 1 } });
    await sees('プッシュしていないコミット 2 件');
    // 変更は、GitHub に聞き直さなくても出る
    writeFileSync(join(app.folder, 'b.txt'), '追加');
    await sees('変更 1 件・プッシュしていないコミット 2 件');
    for (const [name, value] of [['user.name', 't'], ['user.email', 't@example.com'], ['commit.gpgsign', 'false']]) app.git('config', name, value);
    click('button', 'コミット');
    await sees('変更した 1 件をすべてコミットします。');
    type('extra');
    shot('GitHub のコミット');
    click('button', 'コミット', { nth: 1 });
    await sees('プッシュしていないコミット 3 件');
    assert.equal(app.git('log', '-1', '--format=%s'), 'extra');
    const sent = () => app.git('ls-remote', app.bare, 'refs/heads/fix/login').split('\t')[0];
    click('button', 'プッシュ');
    await sees('コミット 3 件を origin');
    assert.equal(sent(), '', '確かめるまでは、送らない');
    click('button', 'プッシュ', { nth: 1 });
    await gone('プッシュしていないコミット');
    assert.equal(sent(), app.git('rev-parse', 'HEAD'));
    // エージェントの下書きは、欄を開いて見せる
    cli(['github', 'draft', '戻り先を覚える', '外のサイトには戻さない', '--draft'], inside);
    await sees('外のサイトには戻さない');
    await sees('下書きの PR を作成します。');
    click('button', 'PR');
    await gone('下書きの PR を作成します。');
    shot('GitHub の PR を作る');
    assert.deepEqual(writtenTo(gh), []);
    click('button', 'PR を作成');
    await sees('#12・たった今');
    assert.deepEqual(writtenTo(gh).map(([name, { title, body, headRefName, baseRefName, draft }]) => [name, title, body, headRefName, baseRefName, draft]), [['createPullRequest', '戻り先を覚える', '外のサイトには戻さない', 'fix/login', 'main', false]]);
    // アカウントのページは、Claude Code と同じ形
    await settings('プラグイン');
    click('button', 'GitHub バージョン');
    click('button', 'アカウント');
    await sees('"example-aoi"');
    await sees('ログイン中のアカウント');
    shot('GitHub のアカウント');
    close();
  } finally {
    cli(['panel', 'close']);
    cli(['project', 'remove', added, '--force']);
    cli(['plugin', 'disable', 'github']);
    cli(['config', 'reset', 'plugins.github.command']);
    for (const folder of [app.folder, app.bare, gh]) rmSync(folder, { recursive: true, force: true });
  }
});

test('設定ファイルを直に書き換えても、CLI からも画面からも読める', async () => {
  cli(['config', 'set', 'terminal.font_size', 16]);
  const saved = config();
  assert.match(saved, /^font_size = 16$/m);
  writeFileSync(join(data(), 'config.toml'), saved.replace(/^font_size = 16$/m, 'font_size = 15'));
  assert.equal(rows('config', 'list').find(([name]) => name === 'terminal.font_size')[1], '15');
  await settings('ターミナル');
  await sees('"フォントサイズ" = "15"');
  close();
  cli(['config', 'reset', 'terminal.font_size']);
});

test('新しい版は、押したときだけ入れ替わり、動いているものは続く。書き換えられたものは断る', async () => {
  const tab = cli(['tab', 'open', '--task', 1]);
  cli(['tab', 'send', tab, '--enter', 'echo before; sleep 3000']);
  const shop = await distribute('9.9.9');
  try {
    const list = () => rows('tab', 'list').map(([name, , command]) => (name === tab ? command : name));
    const [tabs, rights] = [list(), signed()];
    assert.ok(tabs.includes('sleep') && rights.includes('apple-events'));
    await settings('一般');
    click('button', '確認');
    await sees('バージョン 9.9.9 が利用可能です。');
    shot('更新の設定');
    click('button', 'アップデート…');
    // 聞くときに確かめ直し、済むまでは押せない
    const start = () => until(() => click('button', 'アップデート'));
    shop.fault = 'altered';
    await start();
    await sees('配布元のものか確認できない');
    shop.fault = 'stuck';
    await start();
    await sees('ダウンロード中…');
    shot('更新の途中');
    click('button', 'キャンセル');
    await gone('アップデートしますか？');
    assert.equal(installed(), '0.0.0');
    shop.fault = null;
    click('button', 'アップデート…');
    await reopened(start);
    assert.equal(installed(), '9.9.9');
    assert.equal(signed(), rights);
    // 中身は同じ版なので、開いたときの確認で、また見つかる
    await sees('バージョン 9.9.9 が利用可能です。');
    shot('更新の知らせ');
    // 開いた直後は、まだ端末ホストにつながっていなくて、コマンドの名前が空のことがある
    await until(() => assert.deepEqual(list(), tabs));
    await reads(tab, '\nbefore');
    cli(['tab', 'close', tab, '--force']);
  } finally {
    shop.close();
  }
});

test('ソース管理で、変更をステージしてコミットし、差分を見て、プッシュし、破棄したものを元に戻す', async () => {
  const folder = join(home, 'work/リポジトリ');
  const git = (...words) => execFileSync('git', ['-C', folder, ...words], { encoding: 'utf8', stdio: 'pipe' }).trim();
  const write = (name, text) => writeFileSync(join(folder, name), text);
  mkdirSync(folder);
  git('init', '-q', '-b', 'main');
  for (const [name, value] of [['user.name', 't'], ['user.email', 't@example.com'], ['commit.gpgsign', 'false']]) git('config', name, value);
  write('a.txt', 'one\ntwo\nthree\n');
  git('add', '.');
  git('commit', '-qm', 'first');
  git('init', '-q', '--bare', join(home, 'remote.git'));
  git('remote', 'add', 'origin', join(home, 'remote.git'));
  git('push', '-q', '-u', 'origin', 'main');
  const task = cli(['task', 'add', 'review', '--project', cli(['project', 'add', folder])]);
  cli(['task', 'open', task]);
  try {
    cli(['panel', 'open', 'changes']);
    await sees('変更はありません');

    // 手元とリモートで短い名前が重なっても、どちらも選べる
    git('branch', 'origin/fix');
    git('update-ref', 'refs/remotes/origin/fix', 'HEAD');
    click('button', 'ブランチ: main');
    await sees('refs/heads/origin/fix');
    await sees('refs/remotes/origin/fix');
    click('button', 'キャンセル');
    await gone('ブランチを切り替え');

    // 外で変わると、すぐに出る
    write('a.txt', 'one\nTWO\nthree\n');
    write('新しい.txt', 'new\n');
    await sees('新しい.txt をステージ');
    click('button', 'a.txt をステージ');
    await until(() => assert.equal(git('diff', '--cached', '--name-only'), 'a.txt'));
    await sees('a.txt のステージングを解除');
    // 更新後に日本語入力になっていても、⌘Enter が変換の確定にならないよう、確定した文を入れる。
    click('textarea', 'コミットメッセージ');
    act({ set_value: { role: 'textarea', name: 'コミットメッセージ', value: 'second' } });
    key('return', 'cmd');
    await until(() => assert.equal(git('log', '-1', '--format=%s'), 'second'));
    assert.equal(git('status', '--porcelain', '-uall').includes('??'), true, 'ステージしていないものは、コミットされない');

    // 差分は、タブで開く
    click('row', '新しい.txt 追跡対象外');
    await sees('コミットしていない変更');
    await until(() => assert.equal(JSON.parse(cli(['tab', 'list', '--task', task, '--json'])).at(-1).data.path, '新しい.txt'));

    // 破棄しても、元に戻せる
    click('button', '新しい.txt の変更を破棄…');
    await sees('の変更を破棄しますか？');
    act({ click: { role: 'button', name: '破棄' } });
    await until(() => assert.ok(!existsSync(join(folder, '新しい.txt'))));
    await sees('1 件の変更を破棄しました');
    click('button', '元に戻す');
    await until(() => assert.equal(readFileSync(join(folder, '新しい.txt'), 'utf8'), 'new\n'));
    rmSync(join(folder, '新しい.txt'));
    await sees('プッシュ（1 件）');
    click('button', 'プッシュ（1 件）');
    await until(() => assert.equal(git('rev-parse', 'origin/main'), git('rev-parse', 'HEAD')));

    // 取り込む先と送る先が別。確認中に、自分が前に持っていた別の先端に進んでも、確認対象をすり替えない。
    git('init', '-q', '--bare', join(home, 'fork.git'));
    git('remote', 'add', 'fork', join(home, 'fork.git'));
    git('push', '-q', 'fork', 'main');
    git('config', 'branch.main.pushRemote', 'fork');
    git('commit', '-q', '--allow-empty', '-m', 'held-before');
    const held = git('rev-parse', 'HEAD');
    git('reset', '-q', '--soft', 'HEAD^');
    git('commit', '-q', '--amend', '-m', 'edited');
    await sees('fork/main は、書き換える前のコミットのままです');
    click('button', '強制プッシュ…');
    await sees('fork/main に強制プッシュしますか？');
    await sees('second');
    git('push', '-q', 'fork', `${held}:refs/heads/main`);
    await sees('表示していた内容から変わっています');
    assert.ok(!screen().includes('held-before'));
    close();
  } finally {
    cli(['panel', 'close']);
  }
});

test('差分の行にメモを付け、動いているエージェントにまとめて送り、確認済みの印を付ける', async () => {
  const folder = join(home, 'work/リポジトリ');
  const [from, project] = rows('task', 'list').find(([, , title]) => title === 'review');
  const at = { from, cwd: folder };
  cli(['plugin', 'enable', 'claude']);
  const agent = cli(['claude', 'start'], at);
  try {
    await until(() => assert.equal(rows('tab', 'list', '--task', from).find(([tab]) => tab === agent)[2], 'claude'), 20000);
    // 端末を読まないもの（-p など）に送ると、終わった後に、シェルがコマンドとして読む
    assert.throws(() => cli(['tab', 'prompt', agent, 'x']), /指示を受け取れる/);
    say(agent, 'paste');
    writeFileSync(join(folder, 'a.txt'), 'one\n2\nthree\n');
    cli(['tab', 'focus', cli(['diff', 'open', '--path', 'a.txt'], at)]);
    await sees('a.txt を折りたたむ');
    // 変更箇所へ移って、メモを書く
    key('f7');
    key('return');
    await sees('行目のメモ');
    act({ set_value: { role: 'textarea', name: 'メモ', value: 'naosu' } });
    key('return', 'cmd');
    await until(() => assert.deepEqual(rows('note', 'list', '--task', from).map(([, ...note]) => note), [['a.txt', '2', 'false', 'naosu']]));
    // 外から付けたものも、すぐに出る。上に行が増えても、付いていく
    cli(['note', 'add', 'a.txt', '3', '残す'], at);
    writeFileSync(join(folder, 'a.txt'), 'zero\none\n2\nthree\n');
    await sees('4 行目のメモ');
    click('popupbutton', '送信していないメモ 2 件');
    click('menuitem', 'Claude Code に送る');
    await reads(agent, '残す');
    assert.ok(read(agent).includes('naosu'));
    await until(() => assert.ok(rows('note', 'list', '--task', from).every(([, , , sent]) => sent === 'true')));
    assert.throws(() => cli(['note', 'send', '--tab', agent], at), /送るメモがありません/);
    // 確認待ちの間と、エージェントでないタブには、送らない
    say(agent, 'blocked');
    await has(agent, 'blocked');
    assert.throws(() => cli(['tab', 'prompt', agent, 'x']), /確認待ち/);
    assert.throws(() => cli(['tab', 'prompt', front(from), 'x']), /ターミナルのタブではありません/);
    click('checkbox', '確認済みにする');
    await sees('a.txt を展開');
  } finally {
    cli(['project', 'remove', project, '--force']);
  }
});
