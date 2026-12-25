// 決まった返事をする、偽の ACP エージェント。会話を試すときに、本物の代わりに使う（本物は、利用者のアカウントで動いてしまう）。
// 指示に入っている言葉で、することが変わる: permit・question・plan・wait・fail・crash・long <数>・edit <ファイル>・team・rich・/compact。
// 指示に入っている言葉で、することが変わる: permit・question・plan・wait・fail・crash・long <数>・edit <ファイル>・team・/compact・
// suggest（次の指示の候補を出す）。
// ほかは、付けたものの形も含めて、そのまま言い返す。
import { appendFileSync, writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';

/** 1 画素の PNG */
const PIXEL = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M/wHwAEBgIApD5fRAAAAABJRU5ErkJggg==';

const send = (message) => process.stdout.write(`${JSON.stringify({ jsonrpc: '2.0', ...message })}\n`);
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** アプリに頼んで、返事を待つ。番号は、アプリの番号と重なってもよい。from は、サブエージェントの会話 */
const asked = new Map();
let last = 0;
const ask = (method, params, from = sessionId) =>
  new Promise((resolve) => {
    asked.set(++last, resolve);
    send({ id: last, method, params: { sessionId: from, ...params } });
  });

let sessionId = 's1';
/** 前の会話の続きなら、返事の前に付ける言葉 */
let before = '';
/** 話した往復の数 */
let turns = 0;
/** アプリが、次の指示の候補を受け取る */
let suggests = false;
/** 今の往復を止める口。往復の途中でなければ null */
let cancel = null;
/** サブエージェントを止める口 */
const children = new Map();
const values = { model: 'a', mode: 'ask', fast: false };
const select = (id, name, category, options) => ({ id, name, category, type: 'select', currentValue: values[id], options });
const options = () => [
  select('model', 'モデル', 'model', [
    { value: 'a', name: 'モデル A', description: '速い' },
    { value: 'b', name: 'モデル B', description: 'よく考える' },
  ]),
  select('mode', '権限モード', 'mode', [
    { value: 'ask', name: '毎回確認', description: '' },
    { value: 'edit', name: '編集を許可', description: '' },
  ]),
  { id: 'fast', name: '速く', type: 'boolean', currentValue: values.fast },
];

const update = (kind, more, from = sessionId) => send({ method: 'session/update', params: { sessionId: from, update: { sessionUpdate: kind, ...more } } });
const text = (text) => ({ type: 'text', text });
const say = (words) => update('agent_message_chunk', { content: text(words) });
const think = (words) => update('agent_thought_chunk', { content: text(words) });
/** 書かれるそばから届くように、少しずつ送る */
async function stream(words) {
  for (const part of words.match(/.{1,6}/gsu)) {
    say(part);
    await wait(15);
  }
}
/** 今の会話の終わり。ここまでを写して、分岐できる。番号は、起動し直しても重ならない */
const mark = (name) => update('cursor_update', { cursorId: `${name}:${turns}:${process.pid}`, anchor: { type: 'agent_message', messageId: 'm', position: 'after' }, capabilities: { fork: {} } });
let calls = 0;
const call = (title, kind, more) => {
  const toolCallId = `t${++calls}`;
  update('tool_call', { toolCallId, title, kind, status: 'pending', ...more });
  return (more) => update('tool_call_update', { toolCallId, ...more });
};

const acts = {
  async permit() {
    think('**消してよいか確かめる**\n\n作り直せるものだけを消す。');
    const tell = call('rm -rf dist', 'execute', { rawInput: { command: 'rm -rf dist' } });
    const { outcome } = await ask('session/request_permission', {
      toolCall: { toolCallId: `t${calls}` },
      options: [
        { optionId: 'yes', name: 'Yes', kind: 'allow_once' },
        { optionId: 'always', name: "Yes, and don't ask again for: rm -rf dist", kind: 'allow_always' },
        { optionId: 'no', name: 'No', kind: 'reject_once' },
      ],
    });
    if (outcome.outcome === 'cancelled') return;
    tell({ status: outcome.optionId === 'no' ? 'failed' : 'completed', content: [{ type: 'content', content: text('```\n消しました\n```') }] });
    await stream(`答え: ${outcome.optionId}`);
  },
  async question() {
    const pick = (value, title, description) => ({ const: value, title, description });
    const { action, content } = await ask('elicitation/create', {
      mode: 'form',
      message: 'どちらにしますか？',
      requestedSchema: {
        type: 'object',
        properties: {
          which: { type: 'string', oneOf: [pick('left', '左', '今と同じ'), pick('right', '右', '新しいほう')] },
          why: { type: 'string', title: '理由' },
        },
        required: ['which'],
      },
    });
    if (action !== 'cancel') await stream(`答え: ${action} ${JSON.stringify(content ?? null)}`);
  },
  async plan() {
    const entries = (...states) => update('plan', { entries: ['戻り先を覚える', '試験を足す'].map((content, i) => ({ content, priority: 'medium', status: states[i] })) });
    update('session_info_update', { title: '戻り先を直す' });
    entries('in_progress', 'pending');
    const tell = call('src/login.ts', 'edit', { locations: [{ path: `${process.cwd()}/src/login.ts`, line: 2 }] });
    await wait(300);
    tell({ status: 'completed', content: [{ type: 'diff', path: `${process.cwd()}/src/login.ts`, oldText: 'check();\nredirect("/");\n', newText: 'check();\nredirect(next ?? "/");\n' }] });
    entries('completed', 'in_progress');
    await wait(300);
    entries('completed', 'completed');
    await stream('直しました。\n\n- **戻り先**を覚えます\n- `next` が無ければ `/` に戻ります\n\n```ts\nredirect(next ?? "/");\n```\n');
  },
  async wait(stopped) {
    call('sleep 1000', 'execute', { status: 'in_progress' });
    await stopped;
  },
  async edit(_, name) {
    appendFileSync(name, `オウムが足した行（${turns} 往復目）\n`);
    call(name, 'edit', { status: 'completed', locations: [{ path: `${process.cwd()}/${name}` }] });
    await stream(`${name} に 1 行足しました。`);
  },
  /** 2 つに分けて頼む。片方は許可を求め、もう片方は、止めるまで続ける */
  async team(stopped) {
    const state = (child, state, more) => update('subagent_update', { sessionId: child, state, ...more });
    const start = (child, title, description, prompt) => {
      state(child, { state: 'running' }, { title, description, capabilities: { cancel: {} } });
      update('session_message', { messageId: child, senderSessionId: sessionId, recipientSessionId: child, content: [text(prompt)] }, child);
      update('agent_message_chunk', { content: text(`${title}を始めます。`) }, child);
    };
    const [first, second] = [`${process.pid}-1`, `${process.pid}-2`];
    start(first, '掃除', '要らないものを消す', 'dist を消してください');
    start(second, '見張り', '変わるのを待つ', '変わったら教えてください');
    const over = new Promise((resolve) => children.set(second, resolve));
    const toolCall = { toolCallId: 'clean', title: 'rm -rf dist', kind: 'execute', rawInput: { command: 'rm -rf dist' } };
    const { outcome } = await ask('session/request_permission', { toolCall, options: [{ optionId: 'yes', name: 'Yes', kind: 'allow_once' }, { optionId: 'no', name: 'No', kind: 'reject_once' }] }, first);
    update('agent_message_chunk', { content: text(`答え: ${outcome.optionId}`) }, first);
    state(first, { state: 'idle', stopReason: 'end_turn' });
    await Promise.race([over, stopped]);
    state(second, { state: 'idle', stopReason: 'cancelled' });
    await stream('2 つとも終わりました。');
  },
  async long(_, count) {
    for (let i = 1; i <= count; i++) {
      if (i % 3 === 0) call(`npm test -- ${i}`, 'execute', { status: 'completed', rawOutput: `ok ${i}` });
      else say(`${i} 番目。\`コード\` と **強調** の入った文です。\n\n`);
    }
  },
  /** 画像・色の付くコード・会話の長さ */
  async rich() {
    writeFileSync('shot.png', Buffer.from(PIXEL, 'base64'));
    const image = { type: 'image', mimeType: 'image/png', data: PIXEL };
    call('画面を撮る', 'other', { status: 'completed', content: [{ type: 'content', content: image }] });
    update('usage_update', { used: 142_000, size: 200_000, cost: { amount: 1.234, currency: 'USD' } });
    await stream(`撮った画面です。\n\n![撮った画面](${process.cwd()}/shot.png) ![外の画像](https://example.com/x.png)\n\n[https://example.com](https://example.org/)\n\n\`\`\`ts\nconst answer: number = 42;\n\`\`\`\n`);
    update('agent_message_chunk', { content: image });
  },
};

async function compact() {
  const step = (status, more) => update('compaction_update', { compactionId: `c${turns}`, status, ...more });
  update('usage_update', { used: 120_000, size: 200_000 });
  step('in_progress');
  await wait(300);
  step('completed', { summary: [text('オウムと話した内容の**要約**です。')] });
  update('usage_update', { used: 18_000, size: 200_000 });
}

/** 指示に付いてきたもの */
const given = ({ type, mimeType, data, uri, resource }) => ({ image: () => [`- 画像 ${mimeType} ${Buffer.from(data, 'base64').length > 0 ? '中身あり' : '空'}`], resource_link: () => [`- 場所 ${uri}`], resource: () => [`- 引用 ${resource.uri} ${resource.text}`] })[type]?.() ?? [];

async function prompt(id, params) {
  const words = params.prompt.flatMap(({ text }) => text ?? []).join('');
  const added = params.prompt.flatMap(given).join('\n');
  const [, act, more] = /\b(permit|question|plan|wait|fail|crash|long|edit|team|rich)\b ?(\S*)/.exec(words) ?? [];
  if (turns) mark('before');
  turns++;
  if (act === 'fail') return send({ id, error: { code: -32603, message: 'Internal error', data: { details: '使える回数の上限に達しました' } } });
  if (act === 'crash') {
    console.error('メモリが足りません');
    process.exit(1);
  }
  let isStopped = false;
  const stopped = new Promise((resolve) => (cancel = () => resolve((isStopped = true))));
  if (words === '/compact') await compact();
  else if (act) await acts[act](stopped, more);
  else await stream(`${before}**${words}** を ${values.model} が受け取りました。\n\n\`\`\`sh\necho ${words.split('\n')[0]}\n\`\`\`\n${added && `\n${added}\n`}`);
  cancel = null;
  mark('after');
  send({ id, result: { stopReason: isStopped ? 'cancelled' : 'end_turn' } });
  if (suggests && words.includes('suggest')) update('prompt_suggestions_update', { suggestions: [{ prompt: [text('続けて、試験も書いて')] }] });
}

/** `/` で呼べるもの。会話が始まった後に届く */
const commands = () =>
  setTimeout(() =>
    update('available_commands_update', {
      availableCommands: [
        { name: 'review', description: '変更を見直す', input: { hint: 'ブランチ' } },
        { name: 'compact', description: '会話を短くまとめる' },
        { name: 'release-notes', description: '変更点をまとめる' },
      ],
    }),
  );
/** 作業の途中で渡されたもの。作業していなければ、受け取らずに返す */
function steer(params) {
  if (!cancel) return { outcome: 'promptRequired', reason: 'noRunningTurn' };
  setTimeout(() => say(`途中で受け取りました: ${params.prompt.map(({ text }) => text).join('')}\n\n`));
  return { outcome: 'injected' };
}

const methods = {
  initialize: ({ clientCapabilities }) => (suggests = !!clientCapabilities?.session?.promptSuggestions, { protocolVersion: 1, agentInfo: { name: 'parrot', version: '1.0.0' }, agentCapabilities: { loadSession: false, promptCapabilities: { image: true, embeddedContext: true }, sessionCapabilities: { resume: {}, fork: {} } }, authMethods: [], _meta: { steering: { supported: true } } }),
  'session/new': () => {
    commands();
    return { sessionId, configOptions: options() };
  },
  'session/fork': ({ cursorId }) => {
    [sessionId, before] = [`s${process.pid}`, `分岐（${cursorId.split(':')[1]} 往復目の後）: `];
    commands();
    return { sessionId, configOptions: options() };
  },
  '_session/steering': steer,
  'session/resume': (params) => {
    [sessionId, before] = [params.sessionId, '続き: '];
    commands();
    return { configOptions: options() };
  },
  'session/set_config_option': ({ configId, value }) => {
    values[configId] = value;
    return { configOptions: options() };
  },
};

createInterface({ input: process.stdin }).on('line', (line) => {
  const { id, method, params, result } = JSON.parse(line);
  if (method === 'session/prompt') void prompt(id, params);
  else if (method === 'session/cancel') (children.get(params.sessionId) ?? cancel)?.();
  else if (method) send(methods[method] ? { id, result: methods[method](params) } : { id, error: { code: -32601, message: 'Method not found' } });
  else asked.get(id)?.(result);
});
