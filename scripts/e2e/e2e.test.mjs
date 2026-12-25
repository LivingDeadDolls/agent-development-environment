// アプリの各機能を、利用者と同じ操作で一通り確かめる。使い方は mise run e2e。前の試験の続きから始まるので、順に動かす。
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { basename, dirname, join } from 'node:path';
import { after, before, test as run } from 'node:test';
import { act, addParrot, asked, choose, cli, cliLater, click, colorOf, coveredBy, data, gone, home, key, mainColor, menu, prepare, reopened, restart, rows, say, screen, sees, setVersion, shot, statusOf, type, until, wait, root, openLinkAtCursor, commandClick } from './app.mjs';
import { serve } from './site.mjs';
import { distribute, installed, signed } from './update.mjs';
import { gitHub, prepareGh, setGitHub, writtenTo } from '../plugins/github/gh.mjs';
import { REPO } from '../plugins/github/github.mjs';
import { repository } from '../plugins/github/world.mjs';

/** 落ちたら、そのときの画面を残す。 */
const test = (name, body) =>
  run(name, async () => {
    try {
      await body();
    } catch (e) {
      // 名前に / があると、ファイルにできない
      shot(`落ちた-${name.slice(0, 20).replaceAll('/', '／')}`);
      const by = coveredBy();
      if (by) e.message = `試験用の窓が ${by} の窓に隠れていて、画面が止まっている。少しでも見えるようにするか、E2E_AT=<x>,<y> で空いている所に置く\n${e.message}`;
      throw e;
    }
  });
const config = () => readFileSync(join(data(), 'config.toml'), 'utf8');
const read = (tab) => cli(['tab', 'read', tab]);
const reads = (tab, text) => until(() => assert.ok(read(tab).includes(text), `「${text}」が無い:\n${read(tab)}`));
const front = (task) => rows('tab', 'list', '--task', task).find(([, is]) => is === 'true')?.[0];
/** そのタスクを、ターミナルのタブを前にして開く。前の試験が、会話などを前に出したまま終わっていれば、新しいタブを足す。 */
const terminal = (task) => {
  const { kind } = JSON.parse(cli(['tab', 'list', '--task', task, '--json'])).find(({ front }) => front) ?? {};
  const tab = kind === 'terminal' ? front(task) : cli(['tab', 'open', '--task', task]);
  cli(['tab', 'focus', tab]);
  return tab;
};
const has = (tab, status) => until(() => assert.equal(statusOf(tab) ?? '', status));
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
  await sees(`「${label}」だけに使う設定です`);
};
const close = () => key('escape');
/** 画面の欄に、1 回で文字を入れる。打つと、1 文字に 1 秒ほどかかることがある */
const put = (role, name, value) => act({ set_value: { role, name, value } });
/** コマンドパレットを開き、text があれば入れる */
const palette = async (text) => {
  key('k', 'cmd');
  await sees('移動先・操作を検索');
  if (text) put('combobox', '移動先・操作を検索', text);
};
/** 入力欄を、打った文字に置き換える。空なら、消すだけ */
const fill = (name, text) => {
  click('textfield', name);
  key('a', 'cmd');
  if (text) type(text);
  else key('delete');
  key('return');
};
/** 撮った画像の色は、モニターの設定で少しずれる */
const similar = (color, expected) => assert.ok(color.every((value, i) => Math.abs(value - expected[i]) < 12), `${color} が ${expected} でない`);
/** 窓で一番広い色（ターミナルの背景）。設定を開いていると、背景が暗くなっていて測れない */
const near = (expected) => until(() => similar(mainColor(), expected));
/** 1 画素の GIF。color は 16 進の 6 桁 */
const dot = (color) => Buffer.from(`47494638396101000100800000${color}0000002c00000000010001000002024401003b`, 'hex');

before(async () => {
  prepare();
  // 下の試験は、日本語の文で探す
  cli(['config', 'set', 'general.language', 'ja']);
  cli(['config', 'set', 'plugins.claude.command', '~/bin/claude']);
  cli(['config', 'set', 'plugins.codex.command', '~/bin/codex']);
  await sees('web-app');
});
after(() => shot('最後'));

test('ターミナルに打つと動き、名前が変わる', async () => {
  cli(['task', 'open', 1]);
  await sees('Terminal');
  await reads('1.1', '%');
  type('echo hi');
  // 自動で送る文は、打ちかけの続きに入れない。送った後なら、エージェントがいないという断りになる
  const prompt = () => cli(['tab', 'prompt', '--idle', '1.1', '--', '自動の文']);
  await until(() => assert.throws(prompt, /書きかけがあります/));
  key('return');
  await reads('1.1', '\nhi');
  assert.throws(prompt, /エージェントが動いていません/);
  cli(['tab', 'send', '1.1', '--enter', 'sleep 30']);
  await sees('sleep');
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
  assert.ok(!screen().includes('worktree を作る'), 'git で管理していないフォルダ');
  key('escape');
  git('init', '-q');
  git('commit', '-q', '--allow-empty', '-m', 'first');
  // git が無視しているもののうち、書いてあるものだけが写る
  for (const [name, text] of [['.git/info/exclude', '.*\n'], ['.worktreeinclude', '.env\n'], ['.env', 'A=1'], ['.other', '']]) writeFileSync(join(project, name), text);
  cli(['plugin', 'enable', 'claude']);
  cli(['task', 'open', 3]);
  click('button', '新しいタスク');
  await sees('worktree を作る');
  type('tree');
  key('return');
  await until(() => assert.equal(rows('task', 'list').length, 5));
  const [id, folder] = await made();
  assert.ok(folder.endsWith('日本語 フォルダ.worktrees/fix-named'), folder);
  assert.equal(readFileSync(join(folder, '.env'), 'utf8'), 'A=1');
  assert.ok(!existsSync(join(folder, '.other')));
  const tab = await until(() => front(id) ?? assert.fail('タブが無い'));
  cli(['tab', 'send', tab, '--enter', 'pwd; touch new']);
  await reads(tab, 'worktrees/fix-named');
  await until(() => assert.ok(existsSync(join(folder, 'new'))));
  const ask = async () => {
    menu('AXButton', 'tree');
    click('menuitem', '削除…');
    await sees('worktree も削除');
  };
  const remove = async () => {
    await ask();
    act({ click: { role: 'button', name: '削除' } });
  };
  // 誤って Enter を押しても、何も起きない
  await ask();
  key('return');
  await gone('worktree も削除');
  assert.equal(rows('task', 'list').length, 5);
  await remove();
  await sees('コミットしていない変更が残っています');
  click('button', 'キャンセル');
  rmSync(join(folder, 'new'));
  await remove();
  await until(() => assert.equal(rows('task', 'list').length, 4));
  assert.ok(!existsSync(folder));
  cli(['plugin', 'disable', 'claude']);
});

test('選んだブランチから、エージェントへの最初の指示を付けて作る。作る間もほかのタスクを使え、途中でやめられる', async () => {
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
    await sees('詳細');
  };
  try {
    await ask();
    click('popupbutton', 'エージェント');
    click('statictext', 'Claude Code');
    click('textarea', '最初の指示');
    type('fix it');
    click('button', '詳細');
    click('combobox', 'ベースブランチ');
    type('dev');
    shot('新しいタスク');
    key('return');
    await sees('Claude Code を起動');
    await sees('worktree を作成');
    shot('準備中');
    // その間に、別のタスクを使う
    cli(['task', 'open', 1]);
    await gone('worktree を作成');
    writeFileSync(go, '');
    const [id, folder] = await made();
    const tab = await until(() => rows('tab', 'list', '--task', id).find(([, , command]) => command === 'claude')?.[0] ?? assert.fail('claude が無い'), 15000);
    await reads(tab, '引数: --|fix it');
    assert.equal(rows('tab', 'list', '--task', id).length, 1, '1 つ目のタブで始まる');
    assert.equal(execFileSync('git', ['-C', folder, 'log', '-1', '--format=%s'], { encoding: 'utf8' }).trim(), 'from dev');
    // 画面が切り替わるなら、すぐに切り替わる
    await wait(1500);
    assert.ok(!screen().includes('claude を閉じる'), '見ている所が変わった');
    cli(['task', 'remove', id, '--force']);
    rmSync(go);
    await ask();
    type('slow');
    key('return');
    await sees('worktree を作成');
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

test('タスクをピン留めし、並べ替え、片付け、元に戻す。サイドバーを隠す', async () => {
  const [a, b] = ['alpha', 'beta'].map((title) => cli(['task', 'add', title, '--project', 1]));
  const listed = () => rows('task', 'list').filter(([, project]) => project === '1').map(([id, , , , place]) => (place === 'listed' ? id : `${id} ${place}`));
  const shows = (...expected) => until(() => assert.deepEqual(listed(), expected));
  await shows('1', '2', a, b);
  menu('AXButton', 'beta');
  click('menuitem', 'ピン留め');
  await shows('1', '2', a, `${b} pinned`);
  cli(['task', 'open', a]);
  await until(() => assert.ok(front(a)));
  choose('タスク', '上へ移動');
  await shows('1', a, '2', `${b} pinned`);
  // 片付けても、中のものは動いたまま。開いていたら、次のタスクを開く
  cli(['tab', 'send', front(a), '--enter', 'sleep 300']);
  await until(() => assert.equal(rows('tab', 'list', '--task', a)[0][2], 'sleep'));
  await wait(1500);
  choose('タスク', '片付ける・戻す');
  await sees('sleep は動いたままです');
  await shows('1', `${a} archived`, '2', `${b} pinned`);
  assert.equal(rows('tab', 'list', '--task', a)[0][2], 'sleep');
  shot('片付けたすぐ後');
  key('z', 'cmd');
  await shows('1', a, '2', `${b} pinned`);
  // 片付けたものも開け、続きを頼むと、一覧に戻る
  cli(['task', 'archive', a]);
  click('button', '片付け済み');
  await sees('実行中: sleep');
  click('button', 'alpha');
  await sees('sleep を閉じる');
  await wait(1500);
  await shows('1', `${a} archived`, '2', `${b} pinned`);
  shot('片付け済み');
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

test('タスクに状態とメモを付け、スヌーズし、まとめて片付け、中のターミナルだけを止める', async () => {
  const [a, b] = ['alpha', 'beta'].map((title) => cli(['task', 'add', title, '--project', 1]));
  const own = (task) => rows('task', 'list').find(([id]) => id === task);
  // エージェントは、中のターミナルから、番号を書かずに付けられる
  cli(['task', 'note', 'reproduced it'], { from: a });
  cli(['task', 'state', 'in-review'], { from: a });
  await sees('レビュー中');
  await sees('reproduced it');
  menu('AXButton', 'alpha');
  click('menuitem', 'メモ…');
  await sees('「alpha」のメモ');
  key('a', 'cmd');
  type('fixed');
  key('return', 'cmd');
  await until(() => assert.deepEqual(own(a).slice(4), ['listed', '', 'in-review', 'fixed']));
  menu('AXButton', 'beta');
  click('menuitem', 'スヌーズ');
  click('menuitem', '1 時間後');
  await until(() => assert.equal(own(b)[4], 'snoozed'));
  shot('スヌーズしたすぐ後');
  cli(['task', 'restore', b]);
  cli(['task', 'unread', b]);
  await sees('未読beta');
  cli(['task', 'open', b]);
  await gone('未読beta');
  // 中のものだけを止める。タブは残り、開くと新しいシェルで始まる
  cli(['tab', 'send', front(b), '--enter', 'sleep 300']);
  await sees('sleep を閉じる');
  assert.throws(() => cli(['task', 'stop', b]), /コマンドが動いています/);
  choose('タスク', 'ターミナルを終了…');
  await sees('実行中: sleep');
  act({ click: { role: 'button', name: '終了' } });
  await gone('sleep を閉じる');
  assert.equal(rows('tab', 'list', '--task', b).length, 1);
  cli(['task', 'open', b]);
  await reads(front(b), '%');
  // 2 つを選んで、まとめて片付ける
  commandClick('AXButton', 'alpha');
  commandClick('AXButton', 'beta');
  menu('AXButton', 'beta');
  shot('まとめて選ぶ');
  click('menuitem', '片付ける');
  await sees('2 件を片付けました');
  await until(() => assert.deepEqual([own(a)[4], own(b)[4]], ['archived', 'archived']));
  for (const task of [a, b]) cli(['task', 'remove', task]);
});

test('中から分けたタスクは下に入り、カードの行から中のタブへ移り、開いたポートを止められる', async () => {
  const parent = cli(['task', 'add', 'parent', '--project', 1]);
  const child = cli(['task', 'add', 'child', '--project', 1], { from: parent });
  await sees('子のタスク 1');
  click('button', '子のタスク 1');
  await gone('「child」を片付ける');
  click('button', '子のタスク 1');
  await sees('「child」を片付ける');
  // 状態を知らせるものが、カードに 1 行出る。押すと、そのタブが出る
  const tab = cli(['tab', 'open', '--task', child]);
  cli(['task', 'open', 1]);
  const serve = `require('http').createServer().listen(0)`;
  // 撮る画像に、この Mac の利用者の名前（node のある所）を写さない
  if (!existsSync(join(home, 'bin/node'))) symlinkSync(process.execPath, join(home, 'bin/node'));
  cli(['tab', 'send', tab, '--enter', `printf '\\e]7501;state=working\\a\\e]0;serving\\a'; ~/bin/node -e "${serve}"`]);
  await until(() => assert.equal(statusOf(tab), 'working'));
  const port = await until(() => rows('port', 'list').find(([, at]) => at === tab)[0]);
  // 後ろに、始まってからの時間が付く。乗せて出る詳細にも、同じ行がある
  const row = await until(() => screen('serving').match(/"(作業中 serving[^"]*)"/)[1]);
  click('button', row, { nth: 0 });
  await until(() => assert.equal(front(child), tab));
  shot('中のエージェントの行');
  menu('AXButton', '作業中child');
  click('menuitem', '詳細を表示');
  await sees(`${port} を開く`);
  shot('カードの詳細');
  click('button', 'node を終了…');
  await sees(`ポート ${port}`);
  act({ click: { role: 'button', name: '終了' } });
  await until(() => assert.deepEqual(rows('port', 'list'), []));
  key('escape');
  // 前に開いていたタスクへ戻り、続けて打てる
  key('[', 'cmd', 'option');
  type('abc');
  await reads(front(1), 'abc');
  key('u', 'ctrl');
  for (const task of [child, parent]) cli(['task', 'remove', task, '--force']);
});

test('worktree を作ったときと消す前に、決めたコマンドが動く', async () => {
  const removed = join(`${project}.worktrees`, 'removed');
  const add = (...words) => cli(['task', 'add', 'deps', '--project', 2, '--worktree', ...words]);
  const tab = (task) => rows('tab', 'list', '--task', task)[1]?.[0];
  const made = (task) => join(rows('task', 'list').find(([id]) => id === task)[3], 'made');
  cli(['plugin', 'enable', 'setup']);
  cli(['config', 'set', 'notifications.done', 'false']);
  cli(['config', 'set', 'plugins.setup.command', 'touch made', '--project', 2]);
  const own = add('--wait');
  assert.ok(existsSync(made(own)), '終わるまで待つ');
  // リポジトリのファイルは、中身を見て許可するまで動かない
  cli(['config', 'reset', 'plugins.setup.command', '--project', 2]);
  writeFileSync(join(project, '.worktreesetup'), 'touch made\n');
  writeFileSync(join(project, '.worktreecleanup'), 'basename "$PWD" >> ../removed\n');
  git('add', '-f', '.worktreesetup', '.worktreecleanup');
  git('commit', '-q', '-m', 'setup');
  const asked = add();
  await until(() => assert.equal(statusOf(tab(asked)), 'blocked'));
  assert.notEqual(front(asked), tab(asked), '利用者が使うタブは、前に出たまま');
  cli(['tab', 'focus', tab(asked)]);
  await sees('確認待ち sh');
  await reads(tab(asked), '1 touch made');
  assert.ok(!existsSync(made(asked)));
  shot('セットアップの許可');
  // 前の試験が検索欄を使ったままだと、キーはターミナルに届かない（CLI で前に出しても、入力中の欄から奪わない）
  cli(['tab', 'send', tab(asked), '--enter', '']);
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
  cli(['config', 'reset', 'notifications.done']);
  cli(['plugin', 'disable', 'setup']);
});

test('プロジェクトを新しく作り、クローンし、設定した決まりで worktree を作り、いらないものを選んで消す', async () => {
  const before = rows('project', 'list').map(([id]) => id);
  const added = (name) => rows('project', 'list').find(([id, named]) => !before.includes(id) && named === name)?.[0] ?? assert.fail(`${name} が無い`);
  const add = (item) => {
    click('popupbutton', 'プロジェクトを追加');
    click('menuitem', item);
  };
  cli(['task', 'open', 1]);
  try {
    add('新しいプロジェクト…');
    await sees('Git リポジトリにする');
    type('made');
    shot('新しいプロジェクト');
    key('return');
    // 続けて、その中のタスクを作れる
    await gone('Git リポジトリにする');
    await sees('キャンセル');
    key('escape');
    assert.ok(added('made') && existsSync(join(home, 'work/made/.git')));
    // もう 1 つの方法。画面は、すぐに閉じる
    add('リポジトリをクローン…');
    await sees('リポジトリの URL');
    // 置く場所から見たパスでもよい
    symlinkSync(project, join(home, 'work/src'));
    type('./src');
    shot('クローン');
    click('textfield', 'フォルダの名前');
    type('copy');
    key('return');
    const copy = await until(() => added('copy'), 20000);
    cli(['config', 'set', 'worktree.place', '.trees', '--project', copy]);
    cli(['config', 'set', 'worktree.prefix', 'x/', '--project', copy]);
    const task = cli(['task', 'add', 'old one', '--project', copy, '--worktree']);
    const folder = join(home, 'work/copy/.trees/x-old-one');
    assert.ok(existsSync(folder));
    choose('ウインドウ', 'worktree を整理…');
    await sees('old one');
    await sees('取り込み済み');
    click('checkbox', 'old one');
    shot('worktree を整理');
    click('button', '選択したものを削除');
    await until(() => assert.ok(!rows('task', 'list').some(([id]) => id === task)));
    assert.ok(!existsSync(folder));
  } finally {
    for (const [id] of rows('project', 'list')) if (!before.includes(id)) cli(['project', 'remove', id, '--force']);
    for (const name of ['made', 'copy', 'src']) rmSync(join(home, 'work', name), { recursive: true, force: true });
  }
});

test('プロジェクトを折りたたみ、広げる', async () => {
  click('button', 'web-app のタスク一覧を折りたたむ');
  await sees('web-app のタスク一覧を展開');
  click('button', 'web-app のタスク一覧を展開');
  await sees('web-app のタスク一覧を折りたたむ');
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
  await sees('a9.txt');
  assert.ok(screen().indexOf('a9.txt') < screen().indexOf('a10.txt'), '数字は、大きさの順');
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
  await sees('2 行 1 列');
  key('w', 'cmd');
  key('p', 'cmd');
  await sees('名前でファイルを開く');
  // # は、⇧ と一緒に打つキー
  key('3', 'shift');
  type('showv');
  await sees('showView');
  key('return');
  await sees('2 行 17 列');
  key('w', 'cmd');
  key('f', 'cmd', 'shift');
  await sees('すべてのファイルから検索');
  type('showview');
  await sees('2 件（2 ファイル）');
  shot('中身の検索');
  click('row', 'export function showView() {}');
  await sees('2 行 17 列');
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
  await sees('2 行 1 列');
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
  await sees('ほかで書き換えられました');
  shot('ファイルを直す');
  key('s', 'cmd');
  await wait(500);
  assert.equal(text(), 'agent 2\r\nabtwo\r\n', '決めるまで、上書きしない');
  key('w', 'cmd');
  await sees('「note.txt」の変更を保存しますか？');
  assert.throws(() => cli(['tab', 'close', tab]), /保存していない変更があります/);
  click('button', 'キャンセル');
  await gone('変更を保存しますか？');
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

/** 1 つ目のタスクのタブ */
const tabsNow = () => rows('tab', 'list', '--task', 1).map(([tab]) => tab);
/** before（前の tabsNow）の後に開いたタブを、全部閉じる */
const closeNew = (before) => tabsNow().filter((tab) => !before.includes(tab)).forEach((tab) => cli(['tab', 'close', tab]));

test('いろいろな種類のファイルを中で見られ、表は見たまま直せる', async () => {
  const web = join(home, 'work/web-app');
  const names = { 'page.html': '<!doctype html><h1>本物のページ</h1><p id="a">止まったまま</p><script src="page.js"></script>', 'page.js': "document.getElementById('a').textContent = `動いた ${typeof window.__TAURI_INTERNALS__}`;", 'list.csv': '名前,数\nりんご,3\nみかん,5\n', 'guide.md': '# 初めの見出し\n\n本文\n\n## 次の見出し\n' };
  const words = 'BT /F1 24 Tf 40 700 Td (needle) Tj 0 -40 Td (needle) Tj ET';
  names['two.pdf'] = `%PDF-1.4
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Count 2 /Kids [3 0 R 5 0 R] /MediaBox [0 0 595 842] /Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /Contents 4 0 R >> endobj
5 0 obj << /Type /Page /Parent 2 0 R /Contents 4 0 R >> endobj
4 0 obj << /Length ${words.length} >> stream
${words}
endstream endobj
trailer << /Root 1 0 R >>`;
  for (const [name, content] of Object.entries(names)) writeFileSync(join(web, name), content);
  execFileSync('zip', ['-q', 'pack.zip', 'guide.md'], { cwd: web });
  cli(['task', 'open', 1]);
  const before = tabsNow();
  const open = (name) => cli(['tab', 'focus', cli(['file', 'open', `work/web-app/${name}`, '--task', 1])]);
  try {
    // HTML のスクリプトは、見た目を選んでから動き、本体の口には届かない
    open('page.html');
    click('radiobutton', 'プレビュー');
    await sees('動いた undefined');
    open('list.csv');
    await sees('みかん');
    type('ab');
    key('return');
    key('s', 'cmd');
    await until(() => assert.equal(readFileSync(join(web, 'list.csv'), 'utf8'), '名前,数\nab,3\nみかん,5\n'));
    shot('表を直す');
    open('guide.md');
    cli(['panel', 'open', 'outline']);
    await until(() => click('button', '次の見出し'));
    await sees('5 行 1 列');
    open('two.pdf');
    await sees('1 / 2 ページ');
    key('f', 'cmd');
    type('needle');
    await sees('1 / 4');
    shot('PDF の中を探す');
    // ZIP の中は、取り出さずに、別のタブで見る
    open('pack.zip');
    await sees('1 件');
    key('return');
    await sees('閲覧のみ（圧縮ファイルの中）');
  } finally {
    cli(['panel', 'close']);
    closeNew(before);
    for (const name of [...Object.keys(names), 'pack.zip']) rmSync(join(web, name), { force: true });
  }
});

test('エディターで定義へ移って戻れ、保存すると整い、行に付けたメモが残る', async () => {
  const web = join(home, 'work/web-app');
  writeFileSync(join(web, 'one.ts'), 'export function showOne() {}\n');
  writeFileSync(join(web, 'two.ts'), "import './one.ts';\nshowOne();\n");
  cli(['config', 'set', 'editor.format', "*.ts: sed -i '' 's/  */ /g'", '--project', 1]);
  cli(['task', 'open', 1]);
  const before = tabsNow();
  cli(['tab', 'focus', cli(['file', 'open', 'work/web-app/two.ts:2:3', '--task', 1])]);
  try {
    await sees('2 行 3 列');
    key('f12');
    await sees('1 行 17 列');
    // ⌃- で、移る前の所へ
    key('-', 'ctrl');
    await sees('2 行 1 列');
    type('x');
    key('space');
    key('space');
    key('s', 'cmd');
    await until(() => assert.equal(readFileSync(join(web, 'two.ts'), 'utf8'), "import './one.ts';\nx showOne();\n"));
    key('a', 'cmd', 'shift');
    await sees('2 行目のメモ');
    type('naose');
    key('return', 'cmd');
    await gone('エージェントに伝えること');
    await sees('naose');
    assert.match(cli(['note', 'list', '--task', 1]), /two\.ts\t2\t.*naose/s);
    shot('ファイルのメモ');
  } finally {
    cli(['config', 'reset', 'editor.format', '--project', 1]);
    for (const [note] of rows('note', 'list', '--task', 1)) cli(['note', 'remove', note, '--task', 1]);
    closeNew(before);
    for (const name of ['one.ts', 'two.ts']) rmSync(join(web, name), { force: true });
  }
});

test('タブを足し、分割し、そろえ、広げ、外し、閉じる', async () => {
  cli(['task', 'open', 1]);
  await sees('Terminal');
  key('t', 'cmd');
  await until(() => assert.equal(rows('tab', 'list', '--task', 1).length, 2));
  menu('AXRadioButton', 'Terminal 2');
  await sees('タブを分割');
  click('menuitem', 'タブを分割');
  click('menuitem', '右');
  await until(() => assert.equal(rows('tab', 'list', '--task', 1).length, 3));
  await sees('このタブだけを広げる');
  act({ click: { role: 'button', name: 'このタブだけを広げる', nth: 0 } });
  await sees('元の大きさに戻す');
  act({ click: { role: 'button', name: '元の大きさに戻す', nth: 0 } });
  menu('AXRadioButton', 'Terminal 3');
  click('menuitem', 'グループから外す');
  await gone('このタブだけを広げる');
  menu('AXRadioButton', 'Terminal 3');
  click('menuitem', 'その他を閉じる');
  await until(() => assert.equal(rows('tab', 'list', '--task', 1).length, 1));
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
  const count = () => rows('tab', 'list', '--task', 1).length;
  const before = count();
  key('d', 'cmd');
  await until(() => assert.equal(count(), before + 1));
  key('w', 'cmd');
  await until(() => assert.equal(count(), before));
});

test('タブを、番号のキーで選ぶ', async () => {
  cli(['task', 'open', 1]);
  const tabs = rows('tab', 'list', '--task', 1).map(([tab]) => tab);
  for (const [number, tab] of [['9', tabs.at(-1)], ['1', tabs[0]]]) {
    key(number, 'cmd');
    await until(() => assert.equal(front(1), tab));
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
  // 打った文字が届くターミナルで、どのタスクが前に出ているかが分かる
  const typed = async (task, letter) => {
    await gone('移動先・操作を検索');
    type(letter);
    await reads(front(task), `% ${letter}`);
    key('u', 'ctrl');
  };
  cli(['task', 'open', 1]);
  cli(['task', 'open', 3]);
  // 画面が 3 に替わる前に開くと、「前のタスク」が 3 になる
  await wait(800);
  await palette();
  key('return');
  await typed(1, 'x');
  const count = () => rows('tab', 'list', '--task', 1).length;
  const before = count();
  await palette('migi');
  await sees('右に分割');
  key('return');
  await until(() => assert.equal(count(), before + 1));
  key('w', 'cmd');
  // どれとも違う名前なら、一番下に、作る行が出る
  await palette('xyz');
  key('return');
  await sees('キャンセル');
  key('return');
  await until(() => assert.equal(rows('task', 'list').at(-1)[2], 'xyz'));
  assert.equal(count(), before);
  cli(['task', 'remove', rows('task', 'list').at(-1)[0], '--force']);
  cli(['task', 'open', 1]);
});

test('初めての案内は、後からも開け、エージェントを選んで、タスクを作る画面へ進める', async () => {
  const on = () => rows('plugin', 'list').find(([id]) => id === 'codex')[1];
  assert.equal(on(), 'false');
  await palette('hajimeni');
  await sees('はじめに…');
  key('return');
  await sees('使うものをオンにしてください');
  click('checkbox', 'Codex');
  await until(() => assert.equal(on(), 'true'));
  click('button', 'タスクを作成…');
  await sees('キャンセル');
  close();
  await gone('キャンセル');
  cli(['plugin', 'disable', 'codex']);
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
  click('checkbox', '正規表現を使う');
  await sees('/ 2');
  click('checkbox', '大文字と小文字を区別');
  await sees('/ 1');
  shot('検索');
  act({ click: { role: 'checkbox', name: '大文字と小文字を区別' } }, { click: { role: 'checkbox', name: '正規表現を使う' } }, { press_key: { key: 'escape' } });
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
  for (const [page, item] of [['一般', 'コマンドで操作'], ['表示', '画面の拡大率'], ['ターミナル', 'さかのぼれる行数'], ['通知', 'ほかのアプリを使っているとき'], ['ショートカット', '新しいタブ'], ['プラグイン', 'プラグインを追加']]) {
    await settings(page);
    await sees(item);
    close();
    await gone('設定の分類');
  }
  await settings('表示');
  click('checkbox', 'タブに名前を表示');
  await until(() => assert.match(config(), /tab_names = false/));
  // 上の操作で、ここまで送られている。隠れている欄を押すと、送る動きで、開いた一覧が閉じる
  click('popupbutton', '作業の印');
  click('statictext', '記号');
  await until(() => assert.match(config(), /status_marks = "symbol"/));
  shot('設定');
  cli(['config', 'reset', 'appearance.tab_names']);
  cli(['config', 'reset', 'appearance.status_marks']);
  close();
  await gone('設定の分類');
});

test('コマンドパレットから設定の項目へ飛び、設定の中でも探し、テーマはその場で変える', async () => {
  await palette('gyou');
  await sees('行の高さ');
  key('return');
  await sees('文字と表示');
  // もう変えてある項目には、戻すボタンも付いている。移るのは、欄のほう
  cli(['config', 'set', 'terminal.padding', 6]);
  key('f', 'cmd');
  put('textfield', '設定を検索', 'yohaku');
  await sees('余白 ターミナル');
  key('return');
  // 見つけた項目の欄に移るので、そのまま打てる
  await wait(500);
  key('a', 'cmd');
  type('4');
  key('return');
  await until(() => assert.match(config(), /padding = 4/));
  click('button', '「余白」を標準に戻す');
  await until(() => assert.doesNotMatch(config(), /padding/));
  // 検索欄の Esc は、打ってあるものを消し、空なら閉じる
  key('f', 'cmd');
  close();
  close();
  await gone('設定の分類');
  await palette('theme');
  key('return');
  type('da');
  await gone('システムに合わせる');
  key('return');
  await until(() => assert.match(config(), /^theme = "dark"/m));
  cli(['config', 'reset', 'appearance.theme']);
});

test('よく使うコマンドを登録して動かし、リポジトリのものは、中身を見て許すまで動かさない', async () => {
  const file = join(home, 'work/web-app/.commands.toml');
  const quick = (name) => cli(['quick', 'run', name, '--task', 1]);
  cli(['task', 'open', 1]);
  const first = front(1);
  await settings('よく使うコマンド');
  click('button', '追加…');
  await sees('よく使うコマンドを追加');
  // 名前 → 動かし方（初めのまま、新しいタブ） → コマンド。put は、何行でも書ける欄には使えない（前の欄にも入る）
  put('textfield', '名前', 'where');
  key('tab');
  key('tab');
  type('pwd');
  key('return');
  await until(() => assert.deepEqual(rows('quick', 'list'), [['where', 'everywhere', 'pwd']]));
  close();
  await gone('設定の分類');
  click('popupbutton', 'よく使うコマンド');
  click('menuitem', 'where');
  await until(() => assert.notEqual(front(1), first));
  await reads(front(1), '/work/web-app');
  cli(['tab', 'close', front(1)]);

  // 対話の zsh に打つと、# の後ろも動いてしまう。見せたとおり、注釈にする
  writeFileSync(file, `[kyouyuu]\nrun = '''\n# note; echo wrong $((40+2))\necho shared $((40+2)) # wrong'''\n`);
  assert.throws(() => quick('kyouyuu'), /まだ許可していません/);
  await palette('kyou');
  await sees('kyouyuu');
  key('return');
  await sees('echo shared $((40+2))');
  shot('リポジトリのコマンドの許可');
  const before = front(1);
  click('button', '許可して実行');
  await until(() => assert.notEqual(front(1), before));
  const tab = front(1);
  await reads(tab, '\nshared 42\n');
  assert.ok(!read(tab).includes('wrong 42'));
  // 許したものは、CLI からも動く。使っているタブは、前に出たまま
  await reads(quick('kyouyuu'), 'shared 42');
  assert.equal(front(1), tab);
  writeFileSync(file, '[kyouyuu]\nrun = "echo changed"\n');
  assert.throws(() => quick('kyouyuu'), /まだ許可していません/);

  // 使っているタブに入力するだけのもの。許可の画面を閉じた後、キーボードは開いたタブにある
  cli(['quick', 'set', 'part', 'echo part', '--to', 'insert']);
  cli(['config', 'set', 'shortcuts.quick.part', 'cmd+j']);
  key('j', 'cmd');
  await reads(tab, '% echo part');
  type('s');
  await reads(tab, '% echo parts');
  assert.ok(!read(tab).includes('\npart'), '実行はしない');
  cli(['config', 'reset', 'shortcuts.quick.part']);
  for (const name of ['where', 'part']) cli(['quick', 'remove', name]);
  rmSync(file);
  for (const [other] of rows('tab', 'list', '--task', 1).filter(([name]) => name !== first)) cli(['tab', 'close', other, '--force']);
});

test('ショートカットは、設定でキーを打つと変わり、ほかの操作のキーは奪わず、標準に戻せる', async () => {
  const count = () => rows('tab', 'list', '--task', 1).length;
  const before = count();
  // 直に書いた、読めないもの。ほかは使える
  writeFileSync(join(data(), 'config.toml'), `${config().replace('[shortcuts]\n', '')}\n[shortcuts]\nfind = "cmd-k"\n`);
  await settings('ショートカット');
  await sees('書き方が違います: cmd-k');
  click('button', '新しいタブ ⌘T');
  // 待っている間に打ったキーは、その操作をしない
  key('w', 'cmd');
  await sees('⌘W は「タブを閉じる」で使っています');
  shot('ショートカット');
  key('n', 'ctrl', 'shift');
  await sees('新しいタブ ⌃⇧N');
  assert.match(config(), /\[shortcuts\]\nfind = "cmd-k"\ntab-new = "ctrl\+shift\+n"/);
  close();
  await gone('設定の分類');
  // 前のキーと、⇧ を足した別のキーは、何もしない
  key('t', 'cmd');
  key('w', 'cmd', 'shift');
  key('n', 'ctrl', 'shift');
  await until(() => assert.equal(count(), before + 1));
  await wait(500);
  assert.equal(count(), before + 1);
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
    click('popupbutton', 'テーマ: ');
    // 打った名前で絞り込まれてから、選ぶ
    put('combobox', 'テーマ', name);
    await gone('クリーム');
    key('return');
    await until(() => assert.match(config(), theme));
    await until(() => chosen(config()));
    // 明るいときと暗いときで分けて選ぶのは、システムに合わせるときだけ
    await gone('ダークのとき');
    close();
    await gone('設定の分類');
  };
  await settings('表示');
  await sees('ダークのとき');
  close();
  await gone('設定の分類');
  await choose('dracu', /^theme = "dark"/m, (text) => assert.match(text, /dark_theme = "colors.dracula"/));
  await near([0x28, 0x2a, 0x36]);
  shot('テーマ');
  assert.throws(() => cli(['config', 'set', 'appearance.dark_theme', 'colors.cream']), /cream/);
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
  click('button', '表示の設定に戻る');
  await sees('テーマ: night');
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
  assert.throws(() => cli(['config', 'set', 'appearance.background_image', join(home, '.zshrc')]), /zshrc/);
  await settings('表示');
  await sees('背景.gif');
  click('textfield', 'ウィンドウの透過');
  key('a', 'cmd');
  type('20');
  key('return');
  await until(() => assert.match(config(), /transparency = 20/));
  shot('背景の設定');
  cli(['config', 'reset', 'appearance.transparency']);
  click('button', '外す');
  await gone('画像の濃さ');
  assert.doesNotMatch(config(), /background_image/);
  close();
  await gone('設定の分類');
  await near([0x15, 0x1a, 0x20]);
  cli(['config', 'reset', 'appearance.background_strength']);
  cli(['config', 'reset', 'appearance.theme']);
});

test('プラグインを有効にし、メニューから開くと、設定した引数が付く', async () => {
  await settings('プラグイン');
  click('checkbox', 'Claude Code');
  await until(() => assert.match(config(), /enabled = \["claude"\]/));
  click('button', 'Claude Code バージョン');
  click('popupbutton', 'モデル');
  await sees('Opus 9.1');
  click('statictext', 'Haiku 9');
  await until(() => assert.match(config(), /model = "haiku"/));
  // effort は、選んだモデルで使えるものだけ
  await until(() => assert.deepEqual(rows('plugin', 'choices', 'claude', 'effort').map(([value]) => value), ['', 'low']));
  close();
  await gone('設定の分類');
  cli(['task', 'open', 2]);
  click('popupbutton', 'プラグインで開く');
  click('menuitem', 'Claude Code');
  await until(() => assert.equal(rows('tab', 'list', '--task', 2).length, 2));
  await reads(front(2), '引数: --model|haiku');
  click('popupbutton', 'プラグインで開く');
  await sees('Claude Code（会話を再開）');
  await gone('Claude Code（アカウントを選ぶ）'); // 登録していなければ、並べない
  click('menuitem', 'Claude Code（会話を再開）');
  await until(() => assert.equal(rows('tab', 'list', '--task', 2).length, 3));
  await reads(front(2), '引数: --model|haiku|--resume');
});

test('入っているエージェントを見つけて、メニューと新しいタスクに出し、最初の指示を付けて始める', async () => {
  const known = () => rows('plugin', 'list').map(([id]) => id);
  assert.ok(known().includes('agents') && !known().includes('gemini'));
  const fakes = ['gemini', 'kimi'].map((name) => [join(home, 'bin', name), join(home, 'bin/fake', name)]);
  const clear = () => fakes.flat().forEach((file) => rmSync(file, { force: true }));
  clear();
  // どちらも、引数を出すだけの偽物。kimi は、指示を引数で渡せない。/bin/sh で動かすと、macOS が環境変数を隠し、タブの名前が sh になる
  for (const [program, shell] of fakes) {
    symlinkSync('/bin/zsh', shell);
    writeFileSync(program, `#!${shell}\nIFS='|'; echo "引数: $*"\ncat\n`, { mode: 0o755 });
  }
  const tabs = (task) => rows('tab', 'list', '--task', task);
  let made;
  try {
    await settings('プラグイン');
    click('button', 'そのほかのエージェント バージョン');
    click('button', '探し直す');
    await sees('Kimi Code');
    assert.ok(known().includes('gemini') && known().includes('kimi'));
    shot('エージェントの設定');
    click('checkbox', 'Kimi Code');
    await until(() => assert.match(config(), /disabled = \["kimi"\]/));
    cli(['plugin', 'enable', 'kimi']);
    assert.doesNotMatch(config(), /disabled/);
    close();
    await gone('設定の分類');
    cli(['config', 'set', 'plugins.gemini.args', '--', '--debug']);
    cli(['task', 'open', 2]);
    const before = tabs(2).length;
    click('popupbutton', 'プラグインで開く');
    await sees('Kimi Code');
    shot('エージェントのメニュー');
    click('menuitem', 'Gemini CLI');
    await until(() => assert.equal(tabs(2).length, before + 1));
    await reads(front(2), '引数: --debug');
    await until(() => assert.equal(tabs(2).find(([tab]) => tab === front(2))[2], 'gemini'));
    await palette('gemini');
    await sees('Gemini CLI');
    close();
    await gone('移動先・操作を検索');
    cli(['tab', 'close', front(2), '--force']);

    // 新しいタスク。指示を渡せないものを選ぶと、指示の欄は出ない
    click('button', '新しいタスク');
    await sees('作成');
    click('popupbutton', 'エージェント');
    click('statictext', 'Kimi Code');
    await gone('最初の指示');
    click('popupbutton', 'エージェント');
    click('statictext', 'Gemini CLI');
    await sees('最初の指示');
    put('textarea', '最初の指示', "it's 直して");
    click('button', '作成');
    made = await until(() => rows('task', 'list').find(([, , title]) => title === "it's 直して")?.[0] ?? assert.fail('タスクが無い'));
    const tab = await until(() => tabs(made).find(([, , command]) => command === 'gemini')?.[0] ?? assert.fail('gemini が動いていない'), 15000);
    await reads(tab, "引数: --debug|--prompt-interactive|it's 直して");
    assert.throws(() => cli(['task', 'add', 'x', '--project', 'web-app', '--agent', 'kimi', '--prompt', 'a b']), /Kimi Code/);
    shot('エージェント');
  } finally {
    if (made) cli(['task', 'remove', made, '--force']);
    cli(['config', 'reset', 'plugins.gemini.args']);
    clear();
  }
});

test('CLI で、コマンドの終わりと、エージェントの手が空くのを待ち、その間の出力だけを読む', async () => {
  const task = cli(['task', 'add', 'wait here', '--project', 'web-app']);
  const tab = cli(['tab', 'open', '--task', 'wait here']);
  assert.ok(tab.startsWith(`${task}.`));
  const place = cli(['tab', 'mark', tab]);
  // 打ち込んだ文字の中の「ready」には当たらない
  cli(['tab', 'send', tab, '--enter', 'sleep 1; echo ready; sleep 60']);
  assert.equal(cli(['tab', 'wait', tab, '--text', 'ready']), 'text');
  assert.match(cli(['tab', 'read', tab, '--since', place]), /\nready$/);
  cli(['tab', 'send', tab, '\x03']);
  // シェルの中だけで待つものも、終わるまで待つ
  cli(['tab', 'send', tab, '--enter', 'sleep 3 & wait; echo end']);
  assert.equal(cli(['tab', 'wait', tab]), 'idle');
  assert.match(cli(['tab', 'read', tab, '--since', place]), /\nend\n/);
  const { next } = JSON.parse(cli(['tab', 'read', tab, '--since', place, '--json']));
  cli(['tab', 'send', tab, '--enter', '~/bin/claude']);
  await reads(tab, '引数:');
  say(tab, 'working');
  assert.equal(cli(['tab', 'wait', tab, '--seconds', 1]), 'working');
  say(tab, 'blocked');
  assert.equal(cli(['tab', 'wait', tab]), 'blocked');
  assert.doesNotMatch(cli(['tab', 'read', tab, '--since', next]), /ready/);
  cli(['task', 'remove', task, '--force']);
});

test('プラグインのコマンドにも、ショートカットを付けられる', async () => {
  for (const [id, keys] of [['start', 'ctrl+alt+c'], ['fork', 'ctrl+alt+f']]) cli(['config', 'set', `shortcuts.claude.${id}`, keys]);
  cli(['task', 'open', 1]);
  const before = rows('tab', 'list', '--task', 1).map(([tab]) => tab);
  const opened = (text) => until(() => assert.ok(!before.includes(front(1)) && read(front(1)).includes(text), read(front(1))));
  await wait(500);
  key('c', 'ctrl', 'option');
  await opened('引数: --model|haiku');
  // 右クリックのメニューのものは、使っているタブで動かす
  await sees('claude を閉じる');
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
  click('popupbutton', 'プラグインで開く');
  for (const item of items) click('menuitem', item);
  return until(() => (front(task) === before ? assert.fail('タブが開かない') : front(task)));
}

test('会話を分岐し、別のタスクの worktree で任せ、中断した会話だけを元のタブで再開する', async () => {
  cli(['task', 'open', 1]);
  const first = cli(['tab', 'open', '--task', 1]);
  cli(['tab', 'send', first, '--enter', 'mkdir -p sub && cd sub && ~/bin/claude']);
  await reads(first, '場所: sub');
  cli(['tab', 'focus', first]);
  await sees('claude を閉じる');
  menu('AXRadioButton', 'claude');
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
  // 自分で終えた会話と、動いているものは、開き直さない
  say(third, 'quit');
  await idle(third);
  assert.throws(() => cli(['claude', 'reopen']), /中断した会話はありません/);
  const stopped = talk(second);
  cli(['tab', 'send', second, '\x03']);
  await idle(second);
  click('popupbutton', 'プラグインで開く');
  click('menuitem', 'Claude Code（中断した会話をすべて再開）');
  await reads(second, `引数: --model|haiku|--resume|${stopped}`);
  assert.equal(talk(second), stopped);
  await idle(third);
  for (const tab of [first, second, shell]) cli(['tab', 'close', tab, '--force']);
  cli(['task', 'remove', other]);
  assert.ok(!existsSync(folder));
});

test('アカウントを名前で選んで起動し、分岐と再開も、元のアカウントで開く', async () => {
  cli(['config', 'set', 'plugins.claude.accounts', '仕事=~/.claude-work, 個人=~/.claude-home']);
  await settings('プラグイン');
  click('button', 'Claude Code バージョン');
  await sees('アカウントの登録');
  click('popupbutton', 'アカウント');
  click('statictext', '仕事');
  await until(() => assert.match(config(), /config_dir = "~\/\.claude-work"/));
  shot('アカウントの設定');
  close();
  await gone('設定の分類');
  cli(['task', 'open', 3]);
  const work = await openFrom(3, 'Claude Code');
  await accounts(work, '.claude-work');
  await badge(work, '仕事');
  await sees('"claude 仕事"');
  shot('タブのアカウント');
  // このプロジェクトのものと違うアカウントを、メニューで選ぶ
  const usual = await openFrom(3, 'Claude Code（アカウントを選ぶ）', '指定なし');
  await accounts(usual, 'なし');
  await badge(usual, null);
  await sees('claude 2 を閉じる');
  menu('AXRadioButton', 'claude 2');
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
  for (const tab of [work, forked]) cli(['tab', 'send', tab, '\x03']);
  await idle(work);
  await idle(forked);
  await badge(work, null);
  click('popupbutton', 'プラグインで開く');
  click('menuitem', 'Claude Code（中断した会話をすべて再開）');
  await accounts(work, '.claude-work', '.claude-work');
  await badge(work, '仕事');
  await accounts(forked, 'なし', 'なし');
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
  await sees('作業中 claude');
  say(first, 'blocked', 'ok?');
  await sees('確認待ち claude');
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
  cli(['tab', 'send', first, '--enter', '~/bin/claude']);
  await reads(first, '引数:');
});

test('プログラムが付けた題が、タブの名前になる', async () => {
  const [, first, second] = rows('tab', 'list', '--task', 2).map(([tab]) => tab);
  say(first, 'title', '⠙ fix login');
  await sees('fix login を閉じる');
  assert.ok(!screen().includes('⠙ fix login を閉じる'), '回る印が残った');
  say(second, 'title', 'fix login');
  await sees('fix login 2 を閉じる');
  shot('題');
  say(first, 'title', 'renamed');
  await sees('renamed を閉じる');
  await gone('fix login 2 を閉じる');
  // 題を消さずに終わったものの名前は残らない
  cli(['tab', 'focus', first]);
  key('c', 'ctrl');
  await gone('renamed を閉じる');
  cli(['tab', 'send', first, '--enter', '~/bin/claude']);
  await sees('claude を閉じる');
  say(second, 'title');
  await sees('claude 2 を閉じる');
});

test('別のタスクの確認待ちは、アプリの中で知らせ、押すとそこへ移る', async () => {
  const [, tab] = rows('tab', 'list', '--task', 2).map(([tab]) => tab);
  cli(['task', 'open', 1]);
  key('shift');
  await wait(1500);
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
  await icon('site', [0x90, 0x60, 0x70]);
  assert.throws(() => similar(colorOf('AXButton', 'site', 3), [0x90, 0x60, 0x70]), '縦長の画像が、枠からはみ出している');
  shot('プロジェクトの表示名とアイコン');
  await projectSettings('site');
  await sees('tall.png');
  shot('プロジェクトの設定');
  fill('表示名', 'page');
  await until(() => assert.equal(first()[1], 'page'));
  fill('表示名', '');
  await until(() => assert.equal(first()[1], 'web-app'));
  click('button', '外す');
  await gone('tall.png');
  assert.equal(first()[3], '');
  close();
  await icon('web-app', [0x60, 0x70, 0x90]);
  for (const name of ['tall', 'favicon']) for (const type of ['gif', 'png']) rmSync(join(folder, `${name}.${type}`));
});

/** 後ろに開いた、エージェントのふりをするもののタブ。題で、ほかの試験が残したタブと見分ける */
async function agentIn(task, title) {
  const tab = cli(['tab', 'open', '--task', task]);
  cli(['tab', 'send', tab, '--enter', '~/bin/claude']);
  await reads(tab, '引数:');
  say(tab, 'title', title);
  return tab;
}

test('通知の種類と内容は、設定で変わる', async () => {
  const tab = await agentIn(2, 'fix login');
  const notice = async (state, message) => {
    say(tab, 'idle');
    cli(['task', 'open', 1]);
    key('shift');
    await wait(1500);
    say(tab, state, message);
    await wait(3500);
    // 題は、サイドバーのタスクの下の行（ボタン）にも出る。通知の文は、押せない文字だけ
    return screen().split('\n').filter((line) => line.includes('AXStaticText')).join('\n');
  };
  try {
    // 説明が無ければ、タブの名前と同じ題を出す
    assert.match(await notice('blocked'), /fix login/);
    click('button', '閉じる');
    cli(['config', 'set', 'notifications.content', 'false']);
    const hidden = await notice('blocked', 'secret');
    assert.ok(hidden.includes('web-app ・ second') && !/secret|fix login/.test(hidden), hidden);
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
  } finally {
    // 残すと、後の試験の通知に、題と本文が出ない
    for (const item of ['content', 'blocked', 'active']) cli(['config', 'reset', `notifications.${item}`]);
    cli(['tab', 'close', tab, '--force']);
  }
});

test('スクリプトから出した通知は、押すと、そのタブかタスクに移る', async () => {
  const [[other]] = rows('tab', 'list', '--task', 2);
  const tab = await agentIn(2, 'build bot');
  try {
    cli(['tab', 'focus', other]);
    cli(['task', 'open', 1]);
    await gone('build bot を閉じる');
    cli(['notice', 'show', 'ビルドが終わりました', '--detail', '警告が 3 件あります', '--tab', tab]);
    // 通知は 8 秒で消える。混んでいても、その前に押せるように、1 回で読む。前の試験の通知が残っていても、新しいものがいちばん上
    await until(() => {
      const now = screen();
      for (const text of ['ビルドが終わりました', '警告が 3 件あります', 'web-app ・ second']) assert.ok(now.includes(text), `画面に「${text}」が無い\n${now}`);
    });
    click('button', '開く', { nth: 0 });
    await sees('build bot を閉じる');
    await until(() => assert.equal(front(2), tab));
    await gone('ビルドが終わりました');
    cli(['task', 'open', 1]);
    await gone('build bot を閉じる');
    // 中のターミナルからは、書かなければ、そのタブのもの。タスクの出来事のスクリプトからは、そのタスクのもの
    cli(['notice', 'show', 'タスクの通知'], { from: 2 });
    await sees('タスクの通知');
    click('button', '開く', { nth: 0 });
    await sees('build bot を閉じる');
    cli(['config', 'set', 'notifications.content', 'false']);
    cli(['notice', 'show', 'タイトル', '--detail', '本文', '--task', 1]);
    await sees('タイトル');
    assert.ok(!screen().includes('本文'));
    click('button', '閉じる', { nth: 0 });
  } finally {
    cli(['config', 'reset', 'notifications.content']);
    cli(['tab', 'close', tab, '--force']);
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
  await sees('確認待ち claude');
  key('escape');
  for (const [extra] of rows('tab', 'list', '--task', 2).slice(3)) cli(['tab', 'close', extra, '--force']);
  await gone('開いているタブ（');
  cli(['config', 'reset', 'appearance.status_marks']);
  say(tab, 'idle');
});

test('⌘Q を 2 回押す設定にすると、1 回目では終わらない', async () => {
  cli(['config', 'set', 'general.quit_twice', 'true']);
  await wait(500);
  key('q', 'cmd');
  await sees('もう一度 ⌘Q を押すと終了します');
  await gone('もう一度 ⌘Q を押すと終了します');
  cli(['config', 'reset', 'general.quit_twice']);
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
  const before = front(1);
  click('popupbutton', 'プラグインで開く');
  click('menuitem', 'ブラウザー');
  web = await until(() => (front(1) === before ? assert.fail('タブが開かない') : front(1)));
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
    click('menuitem', 'claude に送る');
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
    const opened = await until(() => (front(1) === shell ? assert.fail('開かない') : front(1)));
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
  cli(['panel', 'open', 'files']);
  restart();
  await sees('web-app');
  await sees('ファイルの一覧');
  cli(['panel', 'close']);
  await gone('ファイルの一覧');
  await until(() => assert.deepEqual(rows('tab', 'list').map(([name]) => name), tabs));
  cli(['tab', 'focus', tab]);
  await has(tab, 'working');
  await badge(tab, 'mine');
  await sees('claude mine"');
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
  cli(['config', 'set', 'plugins.codex.approval', 'never']);
  const options = '--no-daemon|--model|gpt-b|--ask-for-approval|never|-c|model_reasoning_effort=low';
  // サブコマンドと同じ名前の指示
  const started = cli(['codex', 'start', 'review'], { from: 1 });
  await reads(started, `引数: ${options}|--|review`);
  await until(() => assert.equal(rows('tab', 'list', '--task', 1).find(([tab]) => tab === started)[2], 'codex'));
  cli(['task', 'open', 1]);
  click('popupbutton', 'プラグインで開く');
  click('menuitem', 'Codex（会話を再開）');
  await until(() => assert.notEqual(front(1), started));
  await reads(front(1), `引数: ${options}|resume`);
  shot('Codex');
});

test('Codex の会話も、覚える設定にすると、分岐と、中断した会話の再開が、元のアカウントでできる', async () => {
  cli(['config', 'set', 'plugins.codex.accounts', '仕事=~/.codex-work']);
  cli(['task', 'open', 3]);
  const first = cli(['codex', 'start', '--account', '仕事'], { from: 3 });
  await accounts(first, '.codex-work');
  assert.ok(existsSync(join(home, '.codex-work')), '無いフォルダだと、本物は起動しない');
  assert.throws(() => cli(['codex', 'fork', first]), /このタブの会話が分かりません/);
  assert.throws(() => cli(['codex', 'reopen']), /中断した会話はありません/);
  cli(['config', 'set', 'plugins.codex.remember', 'true']);
  const second = cli(['codex', 'start', '--account', '仕事'], { from: 3 });
  await accounts(second, '.codex-work');
  await badge(second, '仕事');
  cli(['tab', 'focus', second]);
  await sees('"codex 2 仕事"');
  menu('AXRadioButton', 'codex 2 仕事');
  click('menuitem', '会話を分岐');
  await until(() => assert.notEqual(front(3), second));
  const forked = front(3);
  await reads(forked, `|fork|${talk(second)}`);
  await accounts(forked, '.codex-work');
  // 自分で終えたものは、開き直さない
  cli(['tab', 'send', second, '--enter', 'quit']);
  await idle(second);
  const stopped = talk(forked);
  cli(['tab', 'send', forked, '\x03']);
  await idle(forked);
  click('popupbutton', 'プラグインで開く');
  click('menuitem', 'Codex（中断した会話をすべて再開）');
  await accounts(forked, '.codex-work', '.codex-work');
  await reads(forked, `|resume|${stopped}`);
  await idle(second);
  // 中断した後に、自分で起動した codex（hook を持たない）を、前の会話と取り違えない
  cli(['tab', 'send', forked, '\x03']);
  await idle(forked);
  cli(['tab', 'send', forked, '--enter', '~/bin/codex']);
  await accounts(forked, '.codex-work', '.codex-work', 'なし');
  assert.throws(() => cli(['codex', 'fork', forked]), /このタブの会話が分かりません/);
  for (const tab of [first, second, forked]) cli(['tab', 'close', tab, '--force']);
  for (const item of ['accounts', 'remember']) cli(['config', 'reset', `plugins.codex.${item}`]);
});

test('ターミナルに出たファイルを ⌘ を押しながらクリックすると、選んだエディターで、その行が開く', async () => {
  const folder = join(home, 'work/web-app/src');
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, 'メモ a.md'), 'x\n');
  cli(['plugin', 'enable', 'editor']);
  assert.ok(rows('plugin', 'choices', 'editor', 'app').some(([value, title]) => value === 'vim' && title === 'Vim'));
  cli(['config', 'set', 'plugins.editor.app', 'vim']);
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
  const opened = await until(() => (front(1) === shell ? assert.fail('開かない') : front(1)));
  await reads(opened, '引数: +call cursor(12, 5)|');
  // エディターを終えると、シェルも終わり、タブが閉じる。開いて 5 秒のうちなら、閉じずに知らせる。
  // 裏からマウスを使った直後は、キーが届かないことがあるので、CLI から打つ
  cli(['tab', 'send', opened, '\x04']);
  const left = () => rows('tab', 'list').some(([tab]) => tab === opened);
  await until(() => assert.ok(!left() || screen().includes('シェルが終了しました')));
  if (left()) cli(['tab', 'close', opened]);
  cli(['tab', 'close', shell, '--force']);
  // タスクのフォルダは、開いていないタスクでも、右クリックのメニューから開ける
  const place = join(home, 'work/日本語 フォルダ');
  const task = cli(['task', 'add', 'open me', '--project', `path:${place}`]);
  const before = front(task);
  await sees('open me');
  menu('AXButton', 'open me');
  await sees('ほかのエディターで開く');
  shot('タスクのメニュー');
  click('menuitem', 'エディターで開く');
  await reads(await until(() => (front(task) === before ? assert.fail('開かない') : front(task))), `引数: ${place}`);
  cli(['task', 'remove', task, '--force']);
  cli(['plugin', 'disable', 'editor']);
});

test('言語を選ぶと、開き直さずに、画面・メニュー・CLI・プラグインの文が替わる', async () => {
  const wrong = () => cli(['config', 'set', 'terminal.font_sise', 1]);
  const tabs = () => rows('tab', 'list', '--task', 1).length;
  cli(['task', 'open', 1]);
  try {
    await settings('一般');
    click('popupbutton', '表示する言語');
    click('statictext', 'English');
    // 開いている設定の画面と、その後ろ
    await sees('Settings categories');
    await sees('Display language');
    shot('英語');
    click('button', 'Plugins');
    await sees('Opens Claude Code in a tab.');
    close();
    await gone('Settings categories');
    await sees('Search projects and tasks');
    await sees('Terminal input');
    const before = tabs();
    choose('File', 'New Tab');
    await until(() => assert.equal(tabs(), before + 1));
    assert.throws(wrong, /Setting not found/);
    assert.match(cli(['help']), /^Usage: /);
    cli(['plugin', 'enable', 'claude']);
    assert.throws(() => cli(['claude', 'fork', front(1)], { from: 1 }), /Can't tell which conversation/);
    restart();
    await sees('Search projects and tasks');
    choose('File', 'Close Tab');
    await until(() => assert.equal(tabs(), before));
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
  act({ click: { role: 'popupbutton', name: 'プラグインで開く' } }, { click: { role: 'menuitem', name: 'メモ帳' } });
  await sees('動いた plugin://memo');
  await sees('メモ帳 を閉じる');
  const page = tabs().find(({ front }) => front);
  assert.equal(page.kind, 'memo.main');
  assert.throws(() => cli(['tab', 'send', page.tab, 'x']), /ターミナルのタブではありません/);
  assert.throws(() => cli(['tab', 'open', '--task', 1, '--kind', 'memo.typo']), /memo\.typo/);
  // ページの入力欄に打て、⌃Tab で隣のタブへ移れる
  act({ click: { role: 'textfield', name: '書く所' } }, { press_key: { key: 'a' } });
  await sees('書いた a');
  key('tab', 'ctrl', 'shift');
  await until(() => assert.equal(front(1), shell));
  // 隠れたページが自分で入力欄に戻ろうとしても、打っている続きは、見えているターミナルに入る
  await wait(500);
  key('c');
  await reads(shell, '% c');
  cli(['tab', 'focus', page.tab]);
  await sees('書いた a');
  // ページを 2 つ並べても、中を押したほうが使っているほうになり、タブで移れば、移ったほうに打てる
  const other = cli(['tab', 'split', page.tab, '--kind', 'memo.main']);
  await sees('メモ帳 2 を閉じる');
  act({ click: { role: 'textfield', name: '書く所', nth: 1 } });
  await until(() => assert.equal(front(1), other));
  // 別のタスクに移っても、書きかけのものが残る。移った先にタブが無くても、隠れたページには打てない
  const [empty] = cli(['task', 'add', '空', '--project', 1]).split('\t');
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
  // 右のサイドパネルにも出せて、覚えたものは、タブと同じに、開き直しても残る
  const manifest = join(folder, 'plugin.toml');
  writeFileSync(manifest, `${readFileSync(manifest, 'utf8')}[[pages]]\nid = "side"\ntitle = "横のメモ"\nfile = "./page/メモ.html"\nmenu = "panel"\n`);
  cli(['panel', 'open', 'memo.side']);
  key('l', 'cmd');
  cli(['plugin', 'enable', 'memo']);
  cli(['panel', 'open', 'memo.side']);
  await sees('横のメモ');
  // 左のページは、打ったので「書いた …」に変わっている
  await sees('動いた plugin://memo');
  click('button', '頼む', { nth: 1 });
  const both = (text) => until(() => assert.equal(screen().split('\n').filter((line) => line.includes('AXStaticText') && line.includes(text)).length, 2, `「${text}」が、2 つのページに出ていない`));
  await both('覚えた: 1');
  shot('サイドパネルのページ');
  restart();
  await both('前に覚えた: 1');
  cli(['panel', 'close']);
  cli(['plugin', 'disable', 'memo']);
  await sees('「memo.main」を表示できません');
  // キーボードを受け取らない中身に移ったら、前に使っていたターミナルにも入らない
  cli(['tab', 'focus', page.tab]);
  await wait(500);
  key('x');
  await wait(500);
  assert.ok(!read(beside).includes('x'), read(beside));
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

/** GitHub のプラグインを、偽の gh と、送り先が隣のフォルダのリポジトリで動かす。外には何も届かない */
async function withGitHub(use) {
  const gh = join(home, 'gh');
  cli(['config', 'set', 'plugins.github.command', prepareGh(gh)]);
  const app = repository(join(home, 'work/github'));
  const [added] = cli(['project', 'add', app.folder]).split('\t');
  const [task] = cli(['task', 'add', 'login', '--project', added]).split('\t');
  // タスクの中のターミナルから呼んだときと同じ
  const inside = { cwd: app.folder, from: task };
  try {
    cli(['plugin', 'enable', 'github']);
    cli(['task', 'open', task]);
    await use({ gh, app, inside });
  } finally {
    cli(['panel', 'close']);
    cli(['project', 'remove', added, '--force']);
    cli(['plugin', 'disable', 'github']);
    cli(['config', 'reset', 'plugins.github.command']);
    for (const folder of [app.folder, app.bare, gh]) rmSync(folder, { recursive: true, force: true });
  }
}

test('GitHub の PR と CI をサイドパネルで見て、落ちたチェックをエージェントに送り、PR を作ると、押した 1 回だけ書き込まれる', () =>
  withGitHub(async ({ gh, app, inside }) => {
    cli(['panel', 'open', 'github.side']);
    await sees('ログインの後に、開いていたページへ戻す');
    await sees('変更を依頼されています');
    // タスクのカードの札。画面には 1 分ごとに出るので、ここでは中身だけ
    cli(['github', 'link', 12], inside);
    assert.deepEqual(rows('plugin', 'cards', 'github').map(([task, text]) => [task, text]), [[inside.from, '#12 ✕']]);
    click('button', '失敗 CI / test (ubuntu) 2 分 10 秒');
    await sees('Process completed with exit code 1.');
    shot('GitHub のサイドパネル');
    cli(['plugin', 'enable', 'claude']);
    const agent = cli(['claude', 'start'], inside);
    await until(() => assert.equal(rows('tab', 'list', '--task', inside.from).find(([tab]) => tab === agent)[2], 'claude'), 20000);
    say(agent, 'paste');
    click('button', 'エージェントに直してもらう…');
    await sees('一緒に送るもの');
    await sees('送り先');
    shot('GitHub からエージェントに送る');
    click('button', '送る');
    await reads(agent, '> 失敗したステップ: npm test');
    // 本文に細工があっても、動かず、画面にも重ならない
    const tab = cli(['github', 'open', 12], inside);
    cli(['tab', 'focus', tab]);
    await sees('安全な文');
    await sees('#12 ログインの後に、開いていたページへ戻す');
    assert.ok(!screen().includes('右から左\u202e'), '並びを逆にする文字');
    shot('GitHub の PR');
    // PR が無くなると、作る画面になる。エージェントは下書きを渡せるが、作ることはできない
    const state = gitHub(gh);
    setGitHub(gh, { ...state, pulls: state.pulls.filter(({ number }) => number !== 12) });
    assert.throws(() => cli(['github', 'write', '{"act":"create"}'], inside), /プラグインの画面で操作したときだけ実行できます/);
    act({ click: { role: 'button', name: '更新', nth: 1 } });
    await sees('プッシュして PR を作成');
    cli(['github', 'draft', '戻り先を覚える', '外のサイトには戻さない'], inside);
    await sees('外のサイトには戻さない');
    shot('GitHub の PR を作る');
    assert.deepEqual(writtenTo(gh), []);
    // 下書きを読み直す間は、押せない
    await until(() => click('button', 'プッシュして PR を作成'));
    await sees('#12・たった今');
    assert.deepEqual(writtenTo(gh).map(([name, { title, body, headRefName, baseRefName }]) => [name, title, body, headRefName, baseRefName]), [['createPullRequest', '戻り先を覚える', '外のサイトには戻さない', 'fix/login', 'main']]);
    assert.equal(app.git('ls-remote', app.bare, 'refs/heads/fix/login').split('\t')[0], app.git('rev-parse', 'HEAD'));
  }));

test('GitHub の PR を探して開き、行に提案を書いてレビューを送り、マージし、PR と Issue からタスクを始めると、押したものだけが書き込まれる', () =>
  withGitHub(async ({ gh, app, inside }) => {
    // コマンドパレットに番号を打つと、プラグインが探す。上の 2 つは、その名前のタスクを作る行と、ブラウザーで開く行
    await palette('#12');
    await sees('#12 ログインの後に、開いていたページへ戻す');
    shot('GitHub をコマンドパレットで探す');
    key('down');
    key('down');
    key('return');
    await sees('安全な文');
    click('radiobutton', 'コード 4');
    await sees('確認済み 0 / 4');
    click('button', '11 行目にコメント');
    click('button', '変更を提案');
    click('button', 'レビューに追加');
    await sees('未送信');
    shot('GitHub のコード');
    click('button', 'レビューを送信…（1）');
    await sees('行へのコメント 1 件も送信します。');
    assert.deepEqual(writtenTo(gh), [], 'ためただけでは、送らない');
    click('button', 'コメント');
    await until(() => assert.equal(writtenTo(gh).length, 1));
    const [[name, { event, threads }]] = writtenTo(gh);
    assert.deepEqual([name, event, threads], ['addPullRequestReview', 'COMMENT', [{ path: 'src/login.ts', line: 11, side: 'RIGHT', body: '```suggestion\n  const next = query.next;\n```\n' }]]);
    const state = gitHub(gh);
    Object.assign(state.pulls[0], { mergeStateStatus: 'CLEAN', reviewDecision: 'APPROVED' });
    setGitHub(gh, state);
    click('button', '更新');
    await sees('マージできます');
    click('button', 'マージ…');
    await sees('コミットのタイトル');
    shot('GitHub のマージ');
    click('button', 'マージ');
    await sees('マージ済み');
    /** 始める画面を開いた後に、専用の worktree のタスクを始める。GitHub には何も書かない。返すのは、使っているブランチと、その送り先 */
    const start = async (number, words, title) => {
      await sees(words);
      shot('GitHub からタスクを始める');
      click('button', '始める');
      const [task, , , folder] = await until(() => {
        const found = rows('task', 'list').find(([, , name]) => name === `#${number} ${title}`);
        assert.ok(found?.[3]);
        return found;
      }, 20000);
      const branch = app.git('-C', folder, 'symbolic-ref', '--short', 'HEAD');
      const upstream = app.git('for-each-ref', '--format=%(upstream:short)', `refs/heads/${branch}`);
      cli(['task', 'open', inside.from]);
      cli(['task', 'remove', task, '--force']);
      return [branch, upstream];
    };
    // まだ手元に無いブランチの PR
    app.git('push', '-q', app.bare, 'main:refs/heads/fix/11');
    cli(['tab', 'focus', cli(['github', 'open', 11], inside)]);
    await sees('一覧の読み込みを速くする');
    click('button', 'タスクを始める…');
    assert.deepEqual(await start(11, 'に、ブランチ fix/11 の worktree で作業するタスクを作成します。', '一覧の読み込みを速くする'), ['fix/11', 'origin/fix/11']);
    // 新しいタスクの画面で番号を打つと、Issue が見つかり、選ぶと、始める画面になる。ほかのプロジェクトにいても、選んだプロジェクトのタスクに出る
    cli(['task', 'open', 1]);
    const tabs = rows('tab', 'list', '--task', 1).length;
    click('button', '新しいタスク');
    await sees('作成');
    click('popupbutton', 'プロジェクト');
    click('statictext', 'github');
    await sees('詳細');
    put('textfield', 'タスク', '#7');
    await sees('#7 ログインすると、いつもトップページに戻る');
    shot('新しいタスクの画面で Issue を探す');
    click('button', `#7 ログインすると、いつもトップページに戻る ${REPO}・Issue・オープン`);
    assert.deepEqual(await start(7, 'に、新しいブランチ issue-7 の worktree で作業するタスクを作成します。', 'ログインすると、いつもトップページに戻る'), ['issue-7', '']);
    assert.equal(rows('tab', 'list', '--task', 1).length, tabs);
    assert.deepEqual(writtenTo(gh).slice(1).map(([name, { mergeMethod, expectedHeadOid }]) => [name, mergeMethod, expectedHeadOid]), [['mergePullRequest', 'SQUASH', state.pulls[0].headRefOid]]);
  }));

/** 会話の番号と、出ているタブ */
const chats = () => rows('chat', 'list').map(([chat, , tab]) => ({ chat, tab }));

test('会話を開いて相手を選び、足りない部品を入れて話すと、返事と作業が出る', async () => {
  addParrot();
  // 相手を選ぶ欄は、2 つ以上あるときだけ出る
  cli(['plugin', 'enable', 'claude']);
  cli(['task', 'open', 1]);
  const press = (role, name) => ({ click: { role, name } });
  act(
    press('popupbutton', 'プラグインで開く'),
    press('menuitem', '新しい会話'),
    press('popupbutton', 'エージェント'),
    press('menuitem', 'オウム'),
    press('button', 'インストール'),
    // 始めるときの値は、プラグインが決める
    press('popupbutton', 'モデル モデル B'),
    press('menuitem', 'モデル A'),
    press('textfield', 'メッセージ'),
    ...[...'hi', 'return'].map((key) => ({ press_key: { key } })),
  );
  await sees('hi を a が受け取りました');
  // 作業はまとまって出て、開くと中身が見える
  const { chat } = chats().at(-1);
  cli(['chat', 'send', chat, 'plan']);
  await sees('戻り先を直す を閉じる');
  cli(['chat', 'wait', chat]);
  click('button', '作業 1 件');
  click('button', 'src/login.ts');
  await sees('redirect("/");');
  shot('会話');
});

test('会話の許可と質問に答えると続き、止めると、待たせた指示が入力欄に戻る', async () => {
  const { chat } = chats().at(-1);
  const send = (text) => cli(['chat', 'send', chat, text]);
  send('permit');
  await sees('この操作を許可しますか？');
  await sees('確認待ち 戻り先を直す');
  shot('許可');
  click('button', '許可 Yes');
  await sees('答え: yes');
  send('question');
  await sees('どちらにしますか？');
  click('radiobutton', '右');
  click('button', '回答');
  await sees('答え: accept {"which":"right"}');
  send('wait');
  await sees('sleep 1000');
  send('next');
  await sees('送信待ち');
  click('button', '停止');
  await sees('AXTextArea "メッセージ" = "next"');
  assert.equal(cli(['chat', 'wait', chat]), '');
});

test('会話に画像とファイルを付け、/ の候補から選んで送れる。書きかけは開き直しても残り、前の指示も呼び出せる', async () => {
  const { chat, tab } = chats().at(-1);
  const input = (text) => sees(`AXTextArea "メッセージ" = "${text}"`);
  const file = join(home, 'work/日本語 フォルダ/資料 1.txt');
  writeFileSync(file, 'x');
  // 前の試験の「next」が、入力欄に残っている
  click('button', '送信');
  await sees('next を a が受け取りました');
  cli(['chat', 'draft', chat, 'look', '--file', join(root, 'apps/desktop/icons/icon.png'), '--file', file]);
  await sees('icon.png を外す');
  await input('look');
  // 打つのが止まってから、書き留める
  await wait(700);
  restart();
  cli(['tab', 'focus', tab]);
  await sees('資料 1.txt を外す');
  await input('look');
  shot('会話の添付');
  click('button', '送信');
  await sees(`場所 file://${file}`);
  await sees('画像 image/png 中身あり');
  await gone('資料 1.txt を外す');
  cli(['chat', 'wait', chat]);

  // 抜き出した文は、使っている会話に付く。コメントを書いて送る
  assert.equal(cli(['chat', 'attach', 'npm ERR! code 1', '--task', 1, '--name', 'zsh', '--at', 'src/a.rs:3-4']), tab);
  click('button', 'zsh');
  await sees('AXStaticText = "npm ERR! code 1"');
  click('textfield', 'コメント');
  type('fix');
  click('button', '保存');
  await sees('zsh fix');
  click('button', '送信');
  await sees('src/a.rs#L3-4 npm ERR! code 1');
  await sees('zsh: fix');
  cli(['chat', 'wait', chat]);

  const press = (...keys) => act(...keys.map((key) => ({ press_key: { key } })));
  click('textfield', 'メッセージ');
  press('/', 'r');
  await sees('変更を見直す');
  shot('会話の候補');
  press('down', 'return');
  // 後ろの空白は、画面の読み取りでは落ちる
  await input('/release-notes');
  press('x', 'return');
  await sees('/release-notes x を');
  cli(['chat', 'wait', chat]);
  // 作業フォルダのファイルを、@ で指す
  writeFileSync(join(home, 'work/web-app/メモ 1.md'), '');
  press('@', '1');
  await sees('メモ 1.md');
  shot('会話のファイルの候補');
  press('return');
  await input('@"メモ 1.md"');
  press('return');
  await sees('@"メモ 1.md" を');
  cli(['chat', 'wait', chat]);
  press('up');
  await input('@"メモ 1.md"');
  press('up');
  await input('/release-notes x');
  press('down', 'down');
  // 空になると、例の文が出る
  await sees('AXTextArea "メッセージ" = "メッセージを入力');
});

test('会話は、別のタスクにいても進んで知らせ、CLI だけでも話せる', async () => {
  cli(['task', 'open', 2]);
  key('shift');
  const chat = cli(['chat', 'open', '--task', 1, '--agent', 'parrot', '--text', 'permit']);
  // 作業の途中で送ったものは、終わってから届く
  cli(['chat', 'send', chat, 'last']);
  assert.equal(cli(['chat', 'wait', chat]), 'blocked');
  assert.match(cli(['chat', 'read', chat]), /rm -rf dist[^]*- no: No/);
  await sees('AXStaticText = "rm -rf dist"');
  cli(['chat', 'answer', chat, 'No']);
  assert.equal(cli(['chat', 'wait', chat]), 'done');
  assert.match(cli(['chat', 'read', chat, '--turns', 2]), /> permit[^]*答え: no[^]*> last[^]*受け取りました/);
  assert.throws(() => cli(['chat', 'set', chat, 'model', 'c']), /a, b/);
  cli(['chat', 'send', chat, 'fail']);
  assert.equal(cli(['chat', 'wait', chat]), 'error');
  assert.match(cli(['chat', 'read', chat]), /使える回数の上限に達しました/);
});

test('待たせた指示を直して途中で渡し、止めた作業を続け、返事から分岐して、圧縮できる', async () => {
  const chat = cli(['chat', 'open', '--task', 1, '--agent', 'parrot', '--text', 'hi']);
  try {
    cli(['chat', 'wait', chat]);
    cli(['chat', 'show', chat]);
    await sees('hi を b が受け取りました');
    cli(['chat', 'send', chat, 'wait']);
    cli(['chat', 'send', chat, 'typo']);
    // 直している間に、元のものが送られない
    click('button', '編集');
    await sees('編集するメッセージ');
    act({ press_key: { key: 'a', modifiers: ['cmd'] } }, ...[...'fixed', 'return'].map((key) => ({ press_key: { key } })));
    await until(() => assert.match(cli(['chat', 'queue', chat]), /\tfixed$/));
    click('button', '今すぐ渡す');
    await sees('途中で受け取りました: fixed');
    assert.equal(cli(['chat', 'queue', chat]), '');
    click('button', '停止');
    await sees('停止しました');
    shot('止めた会話');
    click('button', '続ける');
    await sees('続けてください。 を b が受け取りました');
    cli(['chat', 'wait', chat]);
    // 1 つ目の返事から分岐すると、そこまでのやり取りを持つ、別のタブが前に出る
    const [[first]] = rows('chat', 'turns', chat);
    const forked = cli(['chat', 'fork', chat, '--at', first]);
    cli(['chat', 'show', forked]);
    await sees('分岐した会話');
    await gone('停止しました');
    cli(['chat', 'send', forked, 'again']);
    await sees('分岐（1 往復目の後）: again を b が受け取りました');
    act({ click: { role: 'popupbutton', name: 'その他の操作' } }, { click: { role: 'menuitem', name: '会話を圧縮' } });
    await sees('会話を圧縮しました（120K → 18K トークン）');
    shot('分岐した会話');
    act({ click: { role: 'popupbutton', name: 'その他の操作' } }, { click: { role: 'menuitem', name: '会話を削除…' } });
    await sees('「hi」を削除しますか？');
    click('button', '削除');
    await until(() => assert.ok(!chats().some((one) => one.chat === forked)));
  } finally {
    cli(['chat', 'remove', chat, '--force']);
  }
});

test('前の指示まで戻すと、エージェントだけが変えたファイルが戻り、元にも戻せる', async () => {
  const folder = join(home, 'work/やり直し');
  const read = (name) => (existsSync(join(folder, name)) ? readFileSync(join(folder, name), 'utf8') : null);
  const git = (...words) => execFileSync('git', ['-C', folder, ...words], { encoding: 'utf8', stdio: 'pipe' });
  mkdirSync(folder);
  git('init', '-q');
  writeFileSync(join(folder, 'a.txt'), '1\n');
  const project = cli(['project', 'add', folder]);
  const task = cli(['task', 'add', 'back', '--project', project]);
  try {
    cli(['task', 'open', task]);
    const chat = cli(['chat', 'open', '--task', task, '--agent', 'parrot', '--text', 'hi']);
    cli(['chat', 'wait', chat]);
    cli(['chat', 'show', chat]);
    const ask = (text) => {
      cli(['chat', 'send', chat, text]);
      cli(['chat', 'wait', chat]);
    };
    // 1 往復で変わったものは、差分で見られる
    ask('edit a.txt');
    click('button', '1 個のファイルを変更（+1 −0）');
    await sees('会話での変更');
    await sees('オウムが足した行（2 往復目）');
    cli(['chat', 'show', chat]);
    ask('edit b.txt');
    writeFileSync(join(folder, 'b.txt'), '自分で直した\n');
    writeFileSync(join(folder, 'own.txt'), '自分のもの\n');
    // 2 つ目の指示の前まで戻す。自分で触ったものは、選ばなければ残る
    click('button', 'ここからやり直す', { nth: 1 });
    await sees('この指示の前まで戻しますか？');
    await sees('会話の外でも変わったファイル');
    shot('戻す前の確認');
    click('button', '戻す');
    await until(() => assert.equal(read('a.txt'), '1\n'));
    await sees('AXTextArea "メッセージ" = "edit a.txt"');
    assert.deepEqual([read('b.txt'), read('own.txt')], ['自分で直した\n', '自分のもの\n']);
    ask('again');
    await sees('分岐（1 往復目の後）: again');
    shot('戻した会話');
    // 続きを話した後でも、戻す前に戻せる
    click('button', '元に戻す');
    // 変わるファイルを調べ終わるまで、押せない
    await sees('a.txt 変更前に戻す');
    click('button', '元に戻す');
    await until(() => assert.equal(read('a.txt'), '1\nオウムが足した行（2 往復目）\n'));
    await gone('again');
    assert.deepEqual(rows('chat', 'turns', chat).map((row) => row.at(-1)), ['hi', 'edit a.txt', 'edit b.txt']);
    // 利用者のブランチや履歴に、記録は出ない。会話を消すと、記録も消える
    const records = () => git('for-each-ref', '--format=%(refname)');
    assert.match(records(), /^refs\/chat-checkpoints\//);
    // 戻した後の様子を書き留め終わるまでは、作業中の扱いで消せない
    await until(() => cli(['chat', 'remove', chat]));
    await until(() => assert.equal(records(), ''));
  } finally {
    cli(['task', 'remove', task, '--force']);
    cli(['project', 'remove', project]);
    rmSync(folder, { recursive: true });
  }
});

test('サブエージェントの中を見て、親の会話で確認に答え、1 つだけ止める', async () => {
  const chat = cli(['chat', 'open', '--task', 1, '--agent', 'parrot', '--text', 'team']);
  try {
    cli(['chat', 'show', chat]);
    // 誰の確認かが、名前で分かる
    await sees('この操作を許可しますか？');
    assert.equal(cli(['chat', 'wait', chat]), 'blocked');
    shot('サブエージェント');
    click('button', '許可 Yes');
    await until(() => assert.deepEqual(rows('chat', 'subagents', chat).map(([, state, title]) => [state, title]), [['completed', '掃除'], ['in_progress', '見張り']]));
    click('button', '見張り 変わるのを待つ');
    await sees('見張りを始めます。');
    await sees('変わったら教えてください');
    shot('サブエージェントの中');
    click('button', '戻る');
    click('button', '「見張り」を停止');
    await sees('2 つとも終わりました。');
    const [[first]] = rows('chat', 'subagents', chat);
    assert.match(cli(['chat', 'read', chat, '--subagent', first]), /答え: yes$/);
  } finally {
    cli(['chat', 'remove', chat, '--force']);
  }
});

test('途中で別のエージェントに切り替えると、これまでの要点を渡して続き、切り替える前まで戻すと、元の相手に戻る', async () => {
  addParrot('finch', 'フィンチ');
  const chat = cli(['chat', 'open', '--task', 1, '--agent', 'parrot', '--text', 'hi']);
  const agent = () => rows('chat', 'list').find(([one]) => one === chat)[3];
  try {
    cli(['chat', 'wait', chat]);
    cli(['chat', 'show', chat]);
    act(...[['popupbutton', 'その他の操作'], ['menuitem', 'エージェントを切り替え'], ['menuitem', 'フィンチ']].map(([role, name]) => ({ click: { role, name } })));
    await sees('フィンチ に切り替えました');
    click('button', 'インストール');
    cli(['chat', 'send', chat, 'next']);
    cli(['chat', 'wait', chat]);
    // 前の相手と話したことが、指示の前に付いている
    assert.match(cli(['chat', 'read', chat]), /> hi\n[^]*next\*\* を b が受け取りました/);
    assert.equal(agent(), 'finch');
    shot('切り替えた会話');
    click('button', 'ここからやり直す', { nth: 0 });
    await sees('変わるファイルはありません');
    click('button', '戻す');
    await until(() => assert.equal(agent(), 'parrot'));
  } finally {
    cli(['chat', 'remove', chat, '--force']);
    cli(['plugin', 'disable', 'finch']);
  }
});

test('会話で、画像と会話の長さを見て、古いやり取りを探し、一番下へ戻れる', async () => {
  const chat = cli(['chat', 'open', '--task', 1, '--agent', 'parrot', '--text', 'rich']);
  try {
    cli(['chat', 'wait', chat]);
    cli(['chat', 'show', chat]);
    await sees('撮った画面です。');
    // 見た目と行き先が違うリンクは、本当の行き先が分かる。外の画像は、読みに行かずにリンクにする
    await sees('(example.org)');
    await sees('AXLink "外の画像"');
    shot('画像のある会話');
    click('button', '撮った画面');
    await sees('1 / 2');
    act({ press_key: { key: 'right' } });
    await sees('2 / 2');
    act({ press_key: { key: 'escape' } });
    await gone('2 / 2');
    click('popupbutton', 'コンテキスト 71%');
    await sees('142K / 200K トークン（71%）');
    await sees('費用の目安: $1.23');
    act({ press_key: { key: 'escape' } });
    // まだ読んでいない古いものも見つかる
    cli(['chat', 'send', chat, 'long 300']);
    cli(['chat', 'wait', chat]);
    await sees('299 番目。');
    key('f', 'cmd');
    await sees('会話を検索');
    type('100');
    await sees('1 / 1');
    await sees('100 番目。');
    shot('会話の中の検索');
    act({ press_key: { key: 'escape' } });
    await gone('会話を検索');
    click('button', '一番下へ');
    await gone('一番下へ');
  } finally {
    cli(['chat', 'remove', chat, '--force']);
  }
});

test('会話は、開き直しても読めて続きから話せ、閉じても開き直せる', async () => {
  const { chat, tab } = chats().at(-1);
  cli(['chat', 'send', chat, 'wait']);
  await has(tab, 'working');
  restart();
  cli(['tab', 'focus', tab]);
  await sees('途中で終わりました');
  cli(['chat', 'send', chat, 'back']);
  await sees('続き: ');
  // 返事は、作業の途中から見える。終わるまでは閉じられない
  cli(['chat', 'wait', chat]);
  cli(['tab', 'close', tab]);
  click('popupbutton', 'プラグインで開く');
  click('menuitem', '新しい会話');
  await sees('前の会話');
  click('button', 'permit');
  await sees('続き: ');
  cli(['chat', 'wait', chat]);
  // 話さなかった会話は残らない
  await until(() => assert.equal(chats().at(-1).chat, chat));
  cli(['tab', 'close', chats().at(-1).tab]);
});

test('エージェントが頼んだ鍵は、画面で入力すると、会話に残らずに渡る', async () => {
  const chat = cli(['chat', 'open', '--task', 1, '--agent', 'parrot']);
  try {
    cli(['chat', 'show', chat]);
    const refused = cliLater('chat', 'secret', 'NPM_TOKEN', '--to', chat).catch(({ stderr }) => stderr);
    await sees('エージェントが NPM_TOKEN を必要としています');
    click('button', '渡さない');
    assert.match(await refused, /渡しませんでした/);
    const given = cliLater('chat', 'secret', 'NPM_TOKEN', '--detail', 'publish', '--to', chat);
    await sees('publish');
    shot('秘密の値');
    // パスワードの欄は、値を直に入れても、打ったことにならない
    click('textfield', 'NPM_TOKEN');
    type('npm0123456789');
    click('button', '渡す');
    const path = await given;
    assert.equal(readFileSync(path, 'utf8'), 'npm0123456789');
    await gone('publish');
    // 渡した値を、エージェントが言っても、残らない
    cli(['chat', 'send', chat, 'npm0123456789']);
    cli(['chat', 'wait', chat]);
    assert.match(cli(['chat', 'read', chat]), /^\*\*••••••\*\* を b が受け取りました/);
    rmSync(path);
  } finally {
    cli(['chat', 'remove', chat, '--force']);
  }
});

test('次の指示の候補を Tab で入れ、書きかけを取っておき、送ると同時に同じ設定の会話へ移る。同じことを、複数のエージェントに頼める', async () => {
  const before = new Set(chats().map(({ chat }) => chat));
  const added = () => chats().filter(({ chat }) => !before.has(chat));
  const input = (text) => sees(`AXTextArea "メッセージ" = "${text}`);
  const tasks = () => rows('task', 'list').filter(([, , title]) => title.startsWith('both'));
  addParrot('finch', 'フィンチ');
  try {
    // 契約の枠を使うので、初めはオフ
    cli(['config', 'set', 'chat.suggest', 'true']);
    const chat = cli(['chat', 'open', '--task', 1, '--agent', 'parrot', '--text', 'suggest']);
    cli(['chat', 'show', chat]);
    await sees('Tab で入力');
    await input('続けて、試験も書いて');
    shot('次の指示の候補');
    click('textfield', 'メッセージ');
    key('tab');
    await gone('Tab で入力');
    // ⌘S で取っておくと、欄が空になり、まだ使っていない候補がまた出る。Escape で消える
    key('s', 'cmd');
    await sees('取っておいた書きかけ');
    await sees('Tab で入力');
    key('escape');
    await input('メッセージを入力');
    // もう一度押すと戻る
    key('s', 'cmd');
    await gone('取っておいた書きかけ');
    await input('続けて、試験も書いて');
    cli(['chat', 'set', chat, 'model', 'a']);
    act({ press_key: { key: 'return', modifiers: ['cmd', 'option'] } });
    await sees('オウム に何を頼みますか？');
    const [, again] = added();
    assert.match(cli(['chat', 'options', again.chat]), /^model\ta/);
    cli(['chat', 'wait', chat]);
    assert.match(cli(['chat', 'read', chat]), /続けて、試験も書いて/);

    // まだ話していない会話では、相手ごとの worktree で、同じことを頼める
    if (!existsSync(join(project, '.git'))) git('init', '-q');
    git('commit', '-q', '--allow-empty', '-m', 'both');
    const fresh = cli(['chat', 'open', '--task', 3, '--agent', 'parrot']);
    cli(['chat', 'attach', 'let a;', '--to', fresh, '--name', 'a.rs']);
    cli(['chat', 'draft', fresh, 'both']);
    cli(['chat', 'show', fresh]);
    await sees('a.rs');
    click('popupbutton', 'エージェント オウム');
    click('menuitem', '複数に送る…');
    await sees('複数のエージェントに送る');
    for (const name of ['Claude Code', 'Codex']) if (screen(name).includes(`AXCheckBox "${name}"`)) click('checkbox', name);
    shot('複数のエージェントに送る');
    click('button', '送信');
    await until(() => assert.deepEqual(tasks().map(([, , title]) => title).toSorted(), ['both（オウム）', 'both（フィンチ）']));
    for (const [task] of tasks()) {
      // worktree ができるまで待つ
      await until(() => assert.ok(!tasks().find(([id]) => id === task)[5]), 20000);
      const [[chat]] = rows('chat', 'list', '--task', task);
      // 初めて使う相手は、足りない部品を入れてから始まる
      cli(['chat', 'setup', chat]);
      cli(['chat', 'wait', chat]);
      assert.match(cli(['chat', 'read', chat]), /both\*\* を b が受け取りました[^]*引用 excerpt:a\.rs let a;/);
    }
    await sees('both（オウム）');
  } finally {
    for (const [task] of tasks()) cli(['task', 'remove', task, '--force']);
    for (const { chat } of added()) cli(['chat', 'remove', chat, '--force']);
    cli(['plugin', 'disable', 'finch']);
    cli(['config', 'set', 'chat.suggest', 'false']);
  }
});

test('新しいタスクを、ターミナルではなく、会話で始められる', async () => {
  const task = cli(['task', 'add', 'talk', '--project', 1, '--agent', 'chat.parrot', '--prompt', 'hi']);
  try {
    const [[chat]] = rows('chat', 'list', '--task', task);
    cli(['chat', 'wait', chat]);
    assert.match(cli(['chat', 'read', chat]), /hi\*\* を b が受け取りました/);
    assert.equal(rows('tab', 'list', '--task', task).length, 1);
  } finally {
    cli(['task', 'remove', task, '--force']);
  }
});

test('使用量が、サイドバーの行に出る。押すとアカウントを替えられ、詳しい一覧も開く。取れなければそう出る', async () => {
  cli(['plugin', 'enable', 'usage']);
  await sees('Codex 週');
  const seen = screen();
  for (const text of ['Claude 5 時間', '42% ・', 'Claude 週', '81% ・', 'Codex 5 時間', '100% ・', '7% ・']) assert.ok(seen.includes(text), `「${text}」が無い`);
  shot('使用量');
  assert.deepEqual(rows('plugin', 'rows', 'usage').map(([title, , ratio, , tone = '']) => [title, ratio, tone]), [['Claude 5 時間', '42', ''], ['Claude 週', '81', 'warning'], ['Codex 5 時間', '100', 'error'], ['Codex 週', '7', '']].map(([title, ratio, tone]) => [title, `${ratio}.0`, tone]));
  cli(['task', 'open', 3]);
  await sees('Claude 5 時間');
  assert.equal(asked('asked-usage'), 1, 'タスクを移っても、聞き直さない');
  // 登録すると、行を押して替えられる
  cli(['config', 'set', 'plugins.claude.accounts', '仕事=~/work-account']);
  await until(() => act({ click: { role: 'popupbutton', name: 'Claude 5 時間' } }, { click: { role: 'menuitem', name: '仕事' } }));
  await until(() => assert.match(cli(['config', 'list']), /^plugins\.claude\.config_dir\t~\/work-account$/m));
  // メニューの「詳しく見る」と同じもの
  cli(['usage', 'open'], { from: 3 });
  for (const text of ['プランの上限', '使用中']) await sees(text);
  // 会話の記録は、押すまで読まない。費用は 100 万トークン × $4
  mkdirSync(join(home, '.claude/projects/web'), { recursive: true });
  writeFileSync(join(home, '.claude/projects/web/a.jsonl'), `${JSON.stringify({ cwd: join(home, 'work/web-app'), message: { id: 'm1', role: 'assistant', model: 'claude-opus-5-6', usage: { input_tokens: 1e6 } }, timestamp: new Date().toISOString() })}\n`);
  click('button', '集計を始める');
  await sees('費用の目安');
  for (const text of ['$4.00', 'claude-opus-5-6']) assert.ok(screen().includes(text), `「${text}」が無い`);
  shot('使用量のページ');
  const page = front(3);
  cli(['usage', 'open'], { from: 3 });
  assert.equal(front(3), page, '開いてあれば、それを使う');
  cli(['tab', 'close', page]);
  await sees('今日の費用');
  cli(['config', 'reset', 'plugins.usage.tokens']);
  for (const name of ['accounts', 'config_dir']) cli(['config', 'reset', `plugins.claude.${name}`]);
  cli(['config', 'set', 'plugins.usage.codex', 'false']);
  await gone('Codex 5 時間');
  cli(['config', 'set', 'plugins.claude.command', '/no/such/claude']);
  cli(['config', 'reset', 'plugins.usage.codex']);
  await sees('見つかりません');
  await sees('Codex 5 時間');
  cli(['config', 'set', 'plugins.claude.command', '~/bin/claude']);
  cli(['plugin', 'disable', 'usage']);
  await gone('Codex 5 時間');
});

test('設定ファイルを直に書き換えても、CLI からも画面からも読める', async () => {
  cli(['config', 'set', 'terminal.font_size', 15]);
  assert.match(config(), /font_size = 15/);
  await settings('ターミナル');
  await sees('"文字の大きさ" = "15"');
  close();
  cli(['config', 'reset', 'terminal.font_size']);
  assert.throws(() => cli(['config', 'set', 'terminal.font_sise', 1]), /見つかりません/);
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
    await sees('バージョン 9.9.9 を使えます');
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
    await sees('バージョン 9.9.9 を使えます');
    shot('更新の知らせ');
    assert.deepEqual(list(), tabs);
    await reads(tab, '\nbefore');
    cli(['tab', 'close', tab, '--force']);
  } finally {
    shop.close();
  }
});

/** ソース管理は、git に聞くのにかかった時間の 10 倍を空けて読み直す。機械が混んでいると、外の変更が出るまで、数秒かかる */
const REREAD = 30000;

test('ソース管理で、変更をステージしてコミットし、差分を見て、破棄したものを元に戻す', async () => {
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

    // 外で変わると、すぐに出る
    write('a.txt', 'one\nTWO\nthree\n');
    write('新しい.txt', 'new\n');
    await sees('新しい.txt をステージ', REREAD);
    click('button', 'a.txt をステージ');
    await until(() => assert.equal(git('diff', '--cached', '--name-only'), 'a.txt'));
    await sees('a.txt のステージングを解除');
    act({ click: { role: 'textarea', name: 'コミットメッセージ' } }, { press_key: { key: '2' } }, { press_key: { key: 'return', modifiers: ['cmd'] } });
    await until(() => assert.equal(git('log', '-1', '--format=%s'), '2'));
    assert.equal(git('status', '--porcelain', '-uall').includes('??'), true, 'ステージしていないものは、コミットされない');
    // コミットした分も、一覧に出る（これが最後に出て、行が動く。その間のクリックは、断られる）
    await sees('コミット済み', REREAD);

    // 差分は、タブで開く
    click('row', '新しい.txt 追跡対象外');
    await sees('コミットしていない変更');
    await until(() => assert.equal(JSON.parse(cli(['tab', 'list', '--task', task, '--json'])).at(-1).data.path, '新しい.txt'));
    // 差分の中を探す。ファイルの一覧は、横に出せる
    cli(['config', 'set', 'changes.files', 'true']);
    choose('編集', '検索…');
    await sees('差分を検索');
    type('w');
    await sees('1 / 1');

    // 破棄しても、元に戻せる
    click('button', '新しい.txt の変更を破棄…');
    await sees('の変更を破棄しますか？');
    act({ click: { role: 'button', name: '破棄' } });
    await until(() => assert.ok(!existsSync(join(folder, '新しい.txt'))));
    await sees('1 件の変更を破棄しました');
    click('button', '元に戻す');
    await until(() => assert.equal(readFileSync(join(folder, '新しい.txt'), 'utf8'), 'new\n'));
  } finally {
    cli(['config', 'reset', 'changes.files']);
    cli(['panel', 'close']);
  }
});

test('コミットメッセージを書いてもらい、新しいブランチに移して、続けてプッシュする', async () => {
  const folder = join(home, 'work/リポジトリ');
  const git = (...words) => execFileSync('git', ['-C', folder, ...words], { encoding: 'utf8', stdio: 'pipe' }).trim();
  const [from] = rows('task', 'list').find(([, , title]) => title === 'review');
  // 文を書く API のふり
  const told = [];
  const server = createServer((request, response) => {
    let body = '';
    request.setEncoding('utf8').on('data', (part) => (body += part));
    request.on('end', () => {
      const [{ content: how }, { content: material }] = JSON.parse(body).messages;
      told.push({ key: request.headers.authorization, material });
      response.end(JSON.stringify({ choices: [{ message: { content: how.includes('git branch') ? 'fix/written' : 'kaita' } }] }));
    });
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  // 試験用のホームのキーチェーン。普段のものには触らない。鍵がかかると窓が出るので、かからないようにする
  for (const words of [['create-keychain', '-p', 'x', 'login.keychain-db'], ['default-keychain', '-s', 'login.keychain-db'], ['set-keychain-settings', 'login.keychain-db']]) execFileSync('security', words, { env: { ...process.env, HOME: home }, stdio: 'pipe' });
  const settings = { service: 'other', url: `http://127.0.0.1:${server.address().port}/v1`, model: 'm', api_key: 'sk-himitsu' };
  try {
    cli(['plugin', 'enable', 'text-api']);
    for (const [name, value] of Object.entries(settings)) cli(['config', 'set', `plugins.text-api.${name}`, value]);
    cli(['config', 'set', 'changes.writer', 'text-api']);
    assert.ok(!config().includes('himitsu'), '鍵は、設定ファイルには書かない');

    writeFileSync(join(folder, 'b.txt'), 'atarashii\n');
    cli(['panel', 'open', 'changes']);
    cli(['tab', 'focus', cli(['tab', 'open', '--task', from, '--kind', 'history'])]);
    await sees('b.txt をステージ', REREAD);
    click('button', '文を書く API にメッセージを書いてもらう');
    await sees('kaita');
    assert.deepEqual([told[0].key, told[0].material.includes('+atarashii')], ['Bearer sk-himitsu', true]);
    click('popupbutton', 'ほかのコミットの方法');
    click('menuitem', 'コミットしてプッシュ');
    await sees('main に直接プッシュしますか？');
    click('button', 'コミットしてプッシュ');
    await until(() => assert.equal(git('rev-parse', 'origin/fix/written'), git('rev-parse', 'HEAD')));
    assert.deepEqual([git('branch', '--show-current'), git('log', '-1', '--format=%s')], ['fix/written', 'kaita']);
    // 履歴にも、すぐに出る。選ぶと、中身が出る
    const time = new Intl.DateTimeFormat('ja', { dateStyle: 'short', timeStyle: 'short' }).format(git('log', '-1', '--format=%ct') * 1000);
    await sees(`kaita t ${time}`, REREAD);
    click('statictext', `kaita t ${time}`);
    await sees('コミットの詳細');
  } finally {
    server.close();
    // 鍵は、接続先ごとに置いてあるので、先に消す
    for (const name of Object.keys(settings).reverse()) cli(['config', 'reset', `plugins.text-api.${name}`]);
    cli(['config', 'reset', 'changes.writer']);
    cli(['plugin', 'disable', 'text-api']);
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
    act({ press_key: { key: 'f7' } }, { press_key: { key: 'return' } });
    await sees('行目のメモ');
    act({ press_key: { key: 'z' } }, { press_key: { key: 'q' } }, { press_key: { key: 'return', modifiers: ['cmd'] } });
    await until(() => assert.deepEqual(rows('note', 'list', '--task', from).map(([, ...note]) => note), [['a.txt', '2', 'false', 'zq']]));
    // 外から付けたものも、すぐに出る。上に行が増えても、付いていく
    cli(['note', 'add', 'a.txt', '3', '残す'], at);
    writeFileSync(join(folder, 'a.txt'), 'zero\none\n2\nthree\n');
    await sees('4 行目のメモ', REREAD);
    click('popupbutton', '送信していないメモ 2 件');
    click('menuitem', 'claude に送る');
    await reads(agent, '残す');
    assert.ok(read(agent).includes('zq'));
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

test('⌘+ と ⌘- と ⌘0 で、使っているターミナルだけの、文字の大きさを変えられる', async () => {
  const tab = terminal(1);
  // 桁は、等倍の画面では、1 つ変えても同じことがある
  const lines = (check) =>
    until(async () => {
      cli(['tab', 'send', tab, '--enter', 'clear; echo "[$LINES]"']);
      await wait(200);
      const count = Number(/\[(\d+)\]/.exec(read(tab))?.[1]);
      assert.ok(count && check(count), read(tab));
      return count;
    });
  const usual = await lines(() => true);
  click('textfield', 'ターミナルの入力');
  // 「+」のキーの場所は、キーボードの配列で違うので、メニューから
  choose('表示', '拡大');
  const fewer = await lines((count) => count < usual);
  // ほかのタスクへ移って戻っても、そのまま
  cli(['task', 'open', 2]);
  cli(['task', 'open', 1]);
  await lines((count) => count === fewer);
  click('textfield', 'ターミナルの入力');
  act(...Array(2).fill({ press_key: { key: '-', modifiers: ['cmd'] } }));
  await lines((count) => count > usual);
  key('0', 'cmd');
  await lines((count) => count === usual);
});

test('ターミナルの中に、画像を表示する', async () => {
  const tab = terminal(1);
  const program = join(home, 'image.sh');
  // 16 × 16 の四角（RGB のままのデータ）を、20 桁 10 行に広げる。カーソルは動かさない
  const data = Buffer.from('405060'.repeat(256), 'hex').toString('base64');
  writeFileSync(program, `clear; printf '\\033_Ga=T,f=24,s=16,v=16,c=20,r=10,C=1;${data}\\033\\\\'; read -r _; clear\n`);
  cli(['tab', 'send', tab, '--enter', `sh ${program}`]);
  await until(() => similar(colorOf('AXTextArea', 'ターミナルの入力', 60), [0x40, 0x50, 0x60]));
  shot('画像');
  cli(['tab', 'send', tab, '--enter', '']);
});

test('ポートの一覧に、タブで動かしたサーバーが出て、終了できる', async () => {
  const tab = terminal(1);
  cli(['tab', 'send', tab, '--enter', 'nc -lk 127.0.0.1 48123']);
  const listed = (port) => rows('port', 'list', '--all').find(([found]) => found === String(port));
  await until(() => assert.deepEqual(listed(48123), ['48123', tab, 'nc', 'http://localhost:48123']));
  // このアプリの外のもの（この試験）は、確かめずに終了させない
  const other = createServer();
  await new Promise((done) => other.listen(48124, '127.0.0.1', done));
  try {
    await until(() => assert.equal(listed(48124)?.[1], ''));
    assert.throws(() => cli(['port', 'stop', 48124]), /--force/);
    cli(['panel', 'open', 'ports']);
    await sees('48123');
    await sees('ほかのアプリ');
    shot('ポート');
    click('button', 'nc を終了');
    await until(() => assert.equal(listed(48123), undefined));
    await gone('48123');
    assert.throws(() => cli(['port', 'stop', 48123]), /ありません/);
  } finally {
    other.close();
    cli(['panel', 'close']);
  }
});

test('ほかのターミナルの設定を、確かめてから取り込む', async () => {
  const folder = join(home, '.config/ghostty');
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, 'config'), 'font-size = 15\npalette = 1=#aa0000\nbackground = #102030\nforeground = #f0f0f0\n');
  await settings('ターミナル');
  click('button', 'Ghostty');
  await sees('Ghostty の設定を取り込みますか？');
  await sees('文字の大きさ');
  shot('取り込み');
  click('button', '取り込む');
  await until(() => assert.match(config(), /font_size = 15/));
  assert.match(config(), /dark_theme = "ghostty-dark"/);
  close();
  assert.throws(() => cli(['config', 'import', 'kitty']), /見つかりません/);
  for (const key of ['terminal.font_size', 'appearance.dark_theme', 'appearance.theme']) cli(['config', 'reset', key]);
  cli(['config', 'set', 'themes.ghostty-dark', 'null']);
  rmSync(folder, { recursive: true });
});

test('端末ホストごと終わっても、前の画面が、新しいシェルの上に残る', async () => {
  const tab = terminal(1);
  cli(['tab', 'send', tab, '--enter', 'clear; echo remember-$((40+2))']);
  await reads(tab, 'remember-42');
  // ログアウトと再起動のときの合図
  execFileSync('pkill', ['-TERM', '-f', `^${data()}/terminals/terminal-host`]);
  await sees('開き直す');
  click('button', '開き直す');
  await reads(tab, 'ここまでは、前に開いていたときの画面です');
  assert.match(read(tab), /remember-42[^]*ここまでは[^]*%/);
  shot('前の画面');
  // 閉じたタブのものは残さない
  const kept = join(data(), 'terminals/screens', tab);
  await until(() => assert.ok(existsSync(kept)), 20000);
  const other = cli(['tab', 'open', '--task', 1]);
  cli(['tab', 'close', tab, '--force']);
  assert.ok(!existsSync(kept));
  cli(['tab', 'focus', other]);
});
