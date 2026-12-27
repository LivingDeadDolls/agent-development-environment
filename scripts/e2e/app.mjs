// 通しのテストの道具。scripts/verify.sh で起動した試験用のアプリを、画面（cua-driver）と CLI の両方から操作する。
// 前に出さずに裏で操作するので、本物のマウスとキーボードは動かない。
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, globSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

export const root = join(import.meta.dirname, '../..');
export const work = join(root, 'target/verify');
export const home = join(work, 'home');
const output = join(work, 'e2e');
mkdirSync(output, { recursive: true });

export const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
/** 条件が成り立つまで待つ。成り立たなければ、最後の失敗で落とす。 */
export async function until(check, ms = 8000) {
  const end = Date.now() + ms;
  for (;;) {
    try {
      return await check();
    } catch (e) {
      if (Date.now() > end) throw e;
      await wait(250);
    }
  }
}

const pid = () => Number(readFileSync(join(work, 'pid'), 'utf8'));
// 作業場所の名前に [] や +() があっても、パターンに含めない
const first = (cwd, pattern) => join(cwd, globSync(pattern, { cwd })[0]);
export const data = () => dirname(first(home, 'Library/Application Support/*/state.db'));
export const bundle = () => first(work, 'build/release/bundle/macos/*.app');

// 今いるターミナルのアプリではなく、試験用のものに頼む
const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('TASK_')));
/** アプリの CLI。失敗したら、標準エラー出力の文で落ちる。from と tab は、呼んだ所にするタスクとタブ。 */
export function cli(words, { cwd = home, from, tab } = {}) {
  const program = first(data(), 'bin/*');
  try {
    return execFileSync(program, words.map(String), { cwd, env: { ...env, ...(from && { TASK_ID: String(from) }), ...(tab && { TASK_TAB: tab }) }, encoding: 'utf8', stdio: 'pipe' }).trimEnd();
  } catch (e) {
    throw new Error(`${words.join(' ')}: ${e.stderr}`, { cause: e });
  }
}
/** 一覧を、列の配列で。タスクの一覧では、画面に並ばない、プロジェクトの元のフォルダ（場所が home）を除く。 */
export const rows = (...words) => cli(words).split('\n').filter(Boolean).map((line) => line.split('\t')).filter((row) => words[0] !== 'task' || row[4] !== 'home');
/** タブの状態（working など。無ければ空）。 */
export function statusOf(tab) {
  const row = rows('tab', 'list').find(([name]) => name === tab);
  assert.ok(row, `タブ ${tab} が無い`);
  return row[3] ?? '';
}

function driver(tool, args) {
  // 操作に失敗すると、結果を出してから、終了コード 1 で終わる
  const { stdout, stderr } = spawnSync('cua-driver', ['call', tool, JSON.stringify({ session: 'e2e', ...args })], { encoding: 'utf8', maxBuffer: 1 << 26 });
  assert.ok(stdout.startsWith('{'), `cua-driver ${tool}: ${stderr || stdout}`);
  return JSON.parse(stdout);
}
let window;
const target = () => {
  if (window?.pid === pid()) return window;
  // 開いた直後は、題の無い隠れた窓や、メニューバーの分しか無い窓がある
  window = { pid: pid(), window_id: driver('list_windows', { pid: pid() }).windows.find(({ layer, title, bounds }) => layer === 0 && title && bounds.height > 100).window_id };
  // 空いている所に置く。前には出さない
  const [x, y] = (process.env.E2E_AT ?? '').split(',').map(Number);
  if (process.env.E2E_AT) driver('set_window_frame', { ...window, x, y, width: 1280, height: 820 });
  return window;
};
/** 試験用の窓を、すっぽり覆っている窓のアプリ。覆われると、macOS は画面を止める（名前や印が変わらず、描かれない）。 */
export function coveredBy() {
  const { windows } = driver('list_windows', { on_screen_only: true });
  const own = windows.find(({ window_id }) => window_id === target().window_id);
  if (!own) return '（見えている画面に無い）';
  const [a, z] = [own.bounds, own.z_index];
  const covers = ({ bounds: b, z_index, layer }) => layer === 0 && z_index > z && b.x <= a.x && b.y <= a.y && b.x + b.width >= a.x + a.width && b.y + b.height >= a.y + a.height;
  return windows.find(covers)?.app_name;
}

/** 画面にあるもの。1 行に 1 つで、「[番号] 種類 "名前"」。query を含む行と、その親だけにできる。 */
export function screen(query) {
  for (let i = 0; i < 5; i++) {
    const { tree_markdown, truncated } = driver('get_window_state', { ...target(), include_screenshot: false, max_elements: 2000, timeout_ms: 5000, ...(query && { query }) });
    // アプリの返事が遅いと、途中までが返る。そのまま使うと、出ているものを「無い」と判定してしまう
    if (!truncated) return tree_markdown;
  }
  throw new Error('画面を最後まで読めない');
}
export const sees = (text) =>
  until(() => {
    // 見つからなかったときだけ、全部を読む
    if (!screen(text).includes(text)) assert.fail(`画面に「${text}」が無い\n${screen()}`);
  });
export const gone = (text) => until(() => assert.ok(!screen(text).includes(text), `画面に「${text}」が残っている`));

/** 画面を順に操作する。{ click: { role, name } }・{ press_key: { key, modifiers } } など（cua-driver の run_steps）。 */
export function act(...steps) {
  const { steps: done, failed_step: failed } = driver('run_steps', { ...target(), delay_ms: 250, steps });
  if (failed !== null) assert.fail(`操作できない: ${JSON.stringify(steps[failed])}\n${done.at(-1).message}\n${screen()}`);
}
export const click = (role, name, more) => act({ click: { role, name, ...more } });
/** 画面を撮り、名前で指したものの、左端から left（無ければ真ん中）、高さの真ん中の点を返す。role は AXButton など。 */
function pointOf(role, name, left) {
  const file = join(output, '場所.png');
  const read = () => driver('get_window_state', { ...target(), tree_format: 'elements', query: name, max_elements: 2000, timeout_ms: 5000, screenshot_out_file: file });
  let state = read();
  // screen と同じく、途中までしか返らないことがある
  for (let i = 0; i < 4 && state.truncated; i++) state = read();
  const found = state.elements.find((one) => one.role === role && one.label === name);
  assert.ok(found, `「${name}」が無い\n${screen()}`);
  const [{ frame: window }, { frame }] = [state.elements[0], found];
  const [x, y] = [frame.x - window.x + (left ?? frame.w / 2), frame.y - window.y + frame.h / 2].map((at) => Math.round((at * state.screenshot_width) / window.w));
  return { file, x, y };
}
/**
 * マウスで右クリックし、メニューを開く。読み上げ用の操作（名前で頼む right_click）だと、開かないことがある。
 * 裏の窓に送る 1 回目のマウスの操作は、届かないことがあるので、開かなければ押し直す。
 */
export function menu(role, name) {
  for (let i = 0; i < 3; i++) {
    const { x, y } = pointOf(role, name);
    act({ right_click: { x, y } });
    Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 400);
    if (screen().includes('AXMenuItem "')) return;
  }
  assert.fail(`「${name}」のメニューが開かない\n${screen()}`);
}
/** メニューバーの項目を選ぶ。 */
export const choose = (...path) => driver('invoke_menu', { ...target(), path });
/**
 * ターミナルのカーソルのすぐ左にあるリンクを、⌘ を押しながらクリックする。裏では、乗せることも、⌘ を押したクリックも送れないが、
 * ドラッグなら届く: 中ボタンで運んで乗せ、⌘ を押した左ボタンで、ほとんど動かさずに押す。hovered は、乗せた後に呼ぶ。
 */
export async function openLinkAtCursor(hovered) {
  const state = driver('get_window_state', { ...target(), tree_format: 'elements', query: 'ターミナルの入力', max_elements: 2000, timeout_ms: 5000, screenshot_out_file: join(output, 'link.png') });
  const [{ frame: window }] = state.elements;
  const { frame } = state.elements.find((one) => one.label === 'ターミナルの入力');
  const [x, y, cell] = [frame.x - window.x - frame.w * 1.5, frame.y - window.y + frame.h / 2, frame.w].map((at) => (at * state.screenshot_width) / window.w);
  const drag = (from, more) => driver('drag', { ...target(), from_x: from, from_y: y, to_x: x, to_y: y, duration_ms: 200, steps: 5, ...more });
  drag(x - cell * 2, { button: 'middle' });
  await hovered();
  drag(x - 1, { modifier: ['cmd'] });
}
export const key = (key, ...modifiers) => act({ press_key: { key, modifiers } });
/** 使っている所に、1 文字ずつ打つ。 */
export const type = (text) => act(...[...text].map((letter) => ({ press_key: letter === ' ' ? { key: 'space' } : { key: letter } })));

/** アプリだけを終えて、開き直す。 */
export const restart = () => execFileSync('bash', [join(root, 'scripts/verify.sh'), 'restart'], { stdio: 'pipe' });
/** act の後に、アプリが自分で開き直すのを待ち、開いたほうを試験の相手にする。 */
export async function reopened(act) {
  const before = pid();
  await act();
  await until(() => {
    const now = Number(execFileSync('bash', [join(root, 'scripts/verify.sh'), 'launched'], { encoding: 'utf8' }));
    assert.notEqual(now, before);
    writeFileSync(join(work, 'pid'), `${now}\n`);
  }, 30000);
}

/** 画面の写しを残す。落ちたときに見る。 */
export function shot(name) {
  driver('get_window_state', { ...target(), include_accessibility_tree: false, screenshot_out_file: join(output, `${name}.png`) });
}

/** 画像の画素。 */
function pixels(png) {
  const bmp = `${png}.bmp`;
  execFileSync('sips', ['-s', 'format', 'bmp', png, '--out', bmp], { stdio: 'ignore' });
  const data = readFileSync(bmp);
  return { data, start: data.readUInt32LE(10), step: data.readUInt16LE(28) / 8, width: data.readInt32LE(18), height: data.readInt32LE(22) };
}
/** [赤, 緑, 青] */
const rgb = (color) => [color >> 16, (color >> 8) & 255, color & 255];

/** 画面で一番広い色。 */
export function mainColor() {
  shot('色');
  const { data, start, step } = pixels(join(output, '色.png'));
  const counts = new Map();
  for (let i = start; i + step <= data.length; i += step * 7) {
    const color = data.readUIntLE(i, 3);
    counts.set(color, (counts.get(color) ?? 0) + 1);
  }
  const [color] = [...counts].reduce((a, b) => (b[1] > a[1] ? b : a));
  return rgb(color);
}
/** 名前で指したものの、左端から left、高さの真ん中の色。 */
export function colorOf(role, name, left) {
  const { file, x, y } = pointOf(role, name, left);
  const { data, start, step, width, height } = pixels(file);
  // 高さが負なら、上の行から並んでいる。1 画素が 4 バイトなら、行の終わりに詰め物は入らない
  assert.ok(height < 0 && step === 4, `画素の並び方が違う: 高さ ${height}、1 画素 ${step} バイト`);
  return rgb(data.readUIntLE(start + (y * width + x) * step, 3));
}

/** 普段のシェルの設定の代わりと、偽の claude（状態を打ち込んで変えられる）・codex。どちらも、会話の番号・設定ディレクトリ・引数を出し、hook を本物のように呼ぶ。 */
export function prepare() {
  const bin = join(home, 'bin');
  mkdirSync(join(bin, 'fake'), { recursive: true });
  writeFileSync(join(home, '.zshrc'), `PS1='%1~ %# '\nPATH="$HOME/bin:$PATH"\n`);
  const models = ['default', 'opus', 'haiku'].map((value) => ({ value, resolvedModel: `claude-${value === 'haiku' ? 'haiku-9' : 'opus-9-1'}`, supportedEffortLevels: value === 'haiku' ? ['low'] : ['low', 'high'] }));
  const reply = (response) => JSON.stringify({ type: 'control_response', response: { subtype: 'success', response } });
  const limits = [['session', 42, 'normal'], ['weekly_all', 81, 'warning']].map(([kind, percent, severity]) => ({ kind, percent, severity, resets_at: '2031-01-03T00:05:00Z' })).concat({ kind: 'weekly_scoped', percent: 16, severity: 'normal', resets_at: '2031-01-03T00:05:00Z', scope: { model: { display_name: 'Fable' } } });
  // タブの名前は、動いている実行ファイルの名前になる
  for (const name of ['claude', 'codex']) {
    copyFileSync('/bin/zsh', join(bin, 'fake', name));
    // 写したものは、署名し直さないと macOS に止められる
    execFileSync('codesign', ['--force', '--sign', '-', join(bin, 'fake', name)], { stdio: 'pipe' });
    // #! の後ろのパスは空白で切れる。実行ファイルはシェルから引数とともに渡す
    writeFileSync(join(bin, name), `#!/bin/sh\nexec "$HOME/bin/fake/${name}" "$HOME/bin/fake/${name}.zsh" "$@"\n`, { mode: 0o755 });
  }
  writeFileSync(
    join(bin, 'fake/claude.zsh'),
    `case "$*" in
  --version) cat "$HOME/bin/version"; exit ;;
  "auth status"*)
    who=me@example.com
    [ -z "\${CLAUDE_CONFIG_DIR-}" ] || who=$(cat "$CLAUDE_CONFIG_DIR/who" 2> /dev/null)
    [ -n "$who" ] || { [ "$3" = --text ] || echo '{"loggedIn":false}'; exit 1; }
    [ "$3" != --text ] || { echo 'Login method: Claude Ultra account'; exit; }
    echo '{"loggedIn":true,"email":"'$who'","orgName":"見本の会社","subscriptionType":"team"}'
    exit ;;
  # ブラウザーでログインするふり。bin/hold がある間は、終わらない
  "auth login") while [ -e "$HOME/bin/hold" ]; do sleep 0.2; done; echo new@example.com > "$CLAUDE_CONFIG_DIR/who"; exit ;;
  # 名前の生成。bin/no-names がある間は、断る
  *--json-schema*) [ ! -e "$HOME/bin/no-names" ] || { echo '{"is_error":true,"result":"not today"}'; exit 1; }; echo '{"structured_output":{"worktree":"named-tree","branch":"fix/named"}}'; exit ;;
  *stream-json*)
    read -r request
    case $request in
      *get_usage*) echo asked >> "$HOME/bin/asked-usage"; echo '${reply({ rate_limits_available: true, rate_limits: { limits } })}' ;;
      *) echo asked >> "$HOME/bin/asked"; echo '${reply({ models })}' ;;
    esac
    exit ;;
esac
say() { printf '\\e]7501;state=%s:app=x%s\\e\\\\' "$1" "\${2:+:msg=$(printf %s "$2" | base64)}"; }
# 会話の番号。分岐しない再開なら、元のまま
id=s$$
case "$*" in *--fork-session*) ;; *"--resume s"*) id=\${\${(M)@:#s<->}[1]} ;; esac
# 本物は、プラグインの hooks.json に書いてあるものを呼ぶ
hook() { [ -z "\${CLAUDE_CODE_PLUGIN_DIRS-}" ] || printf '{"session_id":"%s","cwd":"%s"}' "$id" "$PWD" | CLAUDE_CODE_ENTRYPOINT=cli "$CLAUDE_CODE_PLUGIN_DIRS/remember.sh" "$@"; }
hook
echo "会話: $id、場所: \${PWD:t}"
echo "設定: \${CLAUDE_CONFIG_DIR:-なし}"
# 見出しの情報を受け取るための引数は、どの起動にも付くので、出さない
echo "引数: \${(j:|:)\${(@)@:#--settings=*}}"
while read -r state message; do
  # 本物は、渡された設定に書いてあるステータスラインを動かす
  [ "$state" = status ] && { printf %s "$message" | sh -c "$(plutil -extract statusLine.command raw -o - "\${\${(M)@:#--settings=*}#*=}")"; continue; }
  [ "$state" = quit ] && { hook end; exit; }
  [ "$state" = title ] && { printf '\\e]0;%s\\a' "$message"; continue; }
  [ "$state" = paste ] && { printf '\\e[?2004h'; continue; }
  say "$state" "$message"
done
`,
  );
  const model = (slug, priority, visibility, ...efforts) => ({ slug, display_name: slug.toUpperCase(), priority, visibility, supported_reasoning_levels: efforts.map((effort) => ({ effort })) });
  const catalog = JSON.stringify({ models: [model('gpt-b', 2, 'list', 'low'), model('gpt-x', 0, 'hide'), model('gpt-a', 1, 'list', 'low', 'high')] });
  const window = (usedPercent, windowDurationMins) => ({ usedPercent, windowDurationMins, resetsAt: 1925167500 });
  const usage = JSON.stringify({ id: 2, result: { rateLimits: { primary: window(100, 300), secondary: window(7, 10080) } } });
  writeFileSync(
    join(bin, 'fake/codex.zsh'),
    `# 「c」で始まる名前の zsh は、無い引数を読むと止まる（csh に合わせた動き）
[ "\${1-}" = debug ] && echo '${catalog}' && exit
if [ "\${1-}" = app-server ]; then
  while read -r line; do case $line in *rateLimits*) echo '${usage}'; exit ;; *'"id":2'*) echo '{"id":2,"result":{"account":{"type":"chatgpt","email":"me@example.com","planType":"plus","workspaceName":null}}}' ;; esac; done
  exit
fi
given=("$@")
# 会話の番号。再開なら、元のまま
id=c$$
case "$*" in *"resume c"*) id=\${\${(M)@:#c<->}[1]} ;; esac
# 本物は、引数で渡された hook を、sh で動かす
hook() {
  local found=\${(M)given:#hooks.$1=*}
  [ -z "$found" ] || printf '{"session_id":"%s","cwd":"%s","hook_event_name":"%s"}' "$id" "$PWD" "$1" | sh -c "\${\${found#*command=\\'}%%\\'*}"
}
hook SessionStart
echo "会話: $id、場所: \${PWD:t}"
echo "設定: \${CODEX_HOME:-なし}"
echo "引数: \${(j:|:)@}"
while read -r word; do
  [ "$word" = quit ] && { hook SessionEnd; exit; }
done
`,
  );
  // 引数を出すだけの、偽のエディター
  writeFileSync(join(bin, 'vim'), `#!/bin/sh\nIFS='|'; echo "引数: $*"\ncat\n`);
  chmodSync(join(bin, 'vim'), 0o755);
  setVersion('1');
}
export const setVersion = (version) => writeFileSync(join(home, 'bin/version'), `${version}\n`);
/** claude に、モデルの一覧（what なら使用量など）を聞いた回数。 */
export const asked = (what = 'asked') => (existsSync(join(home, 'bin', what)) ? readFileSync(join(home, 'bin', what), 'utf8').trim().split('\n').length : 0);
/** 偽の claude のタブに、状態を知らせさせる。title なら、題を付けさせる。 */
export const say = (tab, state, message = '') => cli(['tab', 'send', tab, '--enter', '--', `${state} ${message}`]);
