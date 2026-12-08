const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const { mkdtemp, readFile, rm, writeFile } = require('node:fs/promises');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

async function until(check, description) {
  const deadline = Date.now() + 12000;
  do {
    const result = await check();
    if (result) return result;
    await delay(50);
  } while (Date.now() < deadline);
  assert.fail(description);
}

async function stop(child) {
  if (!child.pid || child.exitCode !== null || child.signalCode !== null) return;
  await new Promise(released => {
    child.once('exit', released);
    child.kill();
  });
}

async function browserSession(browser, profile) {
  const file = join(profile, 'DevToolsActivePort');
  const info = await until(() => readFile(file, 'utf8').catch(() => null),
    'Chrome did not start');
  const [port] = info.trim().split('\n');
  const tabs = await fetch(`http://127.0.0.1:${port}/json/list`).then(response => response.json());
  const tab = tabs.find(target => target.type === 'page');
  const socket = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise((connected, failed) => {
    socket.addEventListener('open', connected, { once: true });
    socket.addEventListener('error', failed, { once: true });
  });
  const pending = new Map();
  const handlers = new Map();
  let nextId = 0;
  socket.addEventListener('message', ({ data }) => {
    const message = JSON.parse(data);
    if (message.id) {
      const { done, fail } = pending.get(message.id);
      pending.delete(message.id);
      if (message.error) fail(new Error(message.error.message));
      else done(message.result);
    } else handlers.get(message.method)?.(message.params, message.sessionId);
  });
  browser.once('exit', () => socket.close());
  return {
    close: () => socket.close(),
    on: (method, handler) => handlers.set(method, handler),
    send(method, params = {}, sessionId) {
      return new Promise((done, fail) => {
        const id = ++nextId;
        pending.set(id, { done, fail });
        socket.send(JSON.stringify({ id, method, params, sessionId }));
      });
    },
    async evaluate(expression) {
      const result = await this.send('Runtime.evaluate', {
        expression, returnByValue: true, awaitPromise: true, userGesture: true,
      });
      assert.equal(result.exceptionDetails, undefined, result.result.description);
      return result.result.value;
    },
  };
}

const fixture = [
  '# Mermaid browser fixture',
  '',
  '```text',
  'Copy while rendering',
  '```',
  '',
  '```mermaid',
  'flowchart LR',
  '  First --> Second',
  '```',
  '',
  '```mermaid',
  'flowchart LR',
  '  Broken -->',
  '```',
  '',
  '```mermaid',
  '%%{init: {"theme":"dark","securityLevel":"loose","htmlLabels":true}}%%',
  '---',
  'title: Plain title',
  'config:',
  '  theme: dark',
  '  securityLevel: loose',
  '  htmlLabels: true',
  '---',
  'flowchart LR',
  '  A["<b>Label</b>"] --> B',
  '  click A "https://example.invalid/link"',
  '  click B callback',
  '```',
  ...['https://example.invalid/icon.png', 'file:///local-icon.png', '/_markview/diagram-icon.png'].flatMap(url => [
    '', '```mermaid', 'flowchart LR', `  Icon@{ img: "${url}", label: "Icon" }`, '```',
  ]),
].join('\n');

async function main() {
  const cli = resolve(process.argv[2] || 'target/debug/markview');
  const chrome = process.env.MARKVIEW_BROWSER || (process.platform === 'darwin'
    ? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome' : 'chromium');
  const work = await mkdtemp(join(tmpdir(), 'markview-mermaid-browser-'));
  const profile = join(work, 'profile');
  const file = join(work, 'mermaid.md');
  await writeFile(file, fixture);
  const server = spawn(cli, ['--serve', '--port', '0', file], { cwd: work });
  const browser = spawn(chrome, [
    '--headless=new', '--no-first-run', '--no-default-browser-check', '--disable-gpu',
    '--disable-background-networking', '--remote-debugging-port=0',
    `--user-data-dir=${profile}`, '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost',
    ...(process.env.CI ? ['--no-sandbox'] : []), 'about:blank',
  ]);
  let session;
  let output = '';
  server.stdout.on('data', data => { output += data; });
  server.stderr.on('data', data => { output += data; });
  let launchError;
  for (const process of [server, browser]) {
    process.on('error', error => { launchError = error; });
    process.stderr.resume();
  }
  try {
    const origin = await until(() => {
      if (launchError) throw launchError;
      return output.match(/http:\/\/(?:127\.0\.0\.1|localhost):\d+/)?.[0];
    }, `Markview did not publish its URL`);
    session = await browserSession(browser, profile);
    const requests = [];
    const securityMessages = [];
    const held = [];
    async function watch(sessionId) {
      await session.send('Network.enable', {}, sessionId);
      await session.send('Log.enable', {}, sessionId);
      await session.send('Fetch.enable', { patterns: [{ urlPattern: '*' }] }, sessionId);
    }
    session.on('Network.requestWillBeSent', ({ request }) => requests.push(request.url));
    session.on('Log.entryAdded', ({ entry }) => {
      if (entry.source === 'security') securityMessages.push(entry.text);
    });
    session.on('Fetch.requestPaused', ({ requestId, request }, sessionId) => {
      const url = new URL(request.url);
      if (['http:', 'https:', 'file:'].includes(url.protocol) && url.origin !== origin) {
        void session.send('Fetch.failRequest', { requestId, errorReason: 'BlockedByClient' }, sessionId);
      } else if (url.pathname.endsWith('/mermaid-page.js')) held.push({ requestId, sessionId });
      else void session.send('Fetch.continueRequest', { requestId }, sessionId);
    });
    session.on('Target.attachedToTarget', async ({ sessionId }) => {
      await watch(sessionId);
      await session.send('Runtime.runIfWaitingForDebugger', {}, sessionId);
    });
    await watch();
    await session.send('Target.setAutoAttach', {
      autoAttach: true, waitForDebuggerOnStart: true, flatten: true,
    });
    await session.send('Browser.grantPermissions', { origin, permissions: ['clipboardReadWrite', 'clipboardSanitizedWrite'] });
    await session.send('Page.bringToFront');
    await session.send('Page.navigate', { url: origin });
    await until(() => session.evaluate("document.body?.innerText.includes('First --> Second')"),
      'Original Mermaid source was unavailable while rendering was pending');
    await until(() => session.evaluate("!!document.querySelector('main .markview-copy-code')"),
      'Code copy setup did not run');
    await session.evaluate("document.querySelector('main .markview-copy-code').click()");
    await until(() => session.evaluate("document.querySelector('main .markview-copy-code').textContent === 'Copied'"),
      'Code copy was unavailable while rendering was pending');
    await until(() => held.length, 'The browser did not request the local diagram loader');
    for (const { requestId, sessionId } of held) {
      await session.send('Fetch.continueRequest', { requestId }, sessionId);
    }
    await until(() => session.evaluate("Array.from(document.images).filter(img => img.src.startsWith('data:image/svg+xml') && img.complete && img.naturalWidth).length === 2"),
      'The valid fences did not become readable static diagrams');
    const page = await session.evaluate(`({
      text: document.querySelector('main').innerText,
      diagrams: [...document.querySelectorAll('main img')].map(img => decodeURIComponent(img.src)),
    })`);
    assert.match(page.text, /Broken -->/);
    assert.match(page.text, /Mermaid error on line 2:/);
    assert.equal(page.text.match(/External resources are disabled/g)?.length, 3);
    await session.evaluate("document.querySelector('main img').click()");
    assert.equal(await session.evaluate('location.origin'), origin);
    assert.ok(page.diagrams.some(svg => svg.includes('Plain title')));
    assert.ok(page.diagrams.some(svg => /First.*Second/s.test(svg)));
    assert.ok(await session.evaluate("[...document.querySelectorAll('main img')].every(img => img.naturalWidth > 45)"));
    assert.ok(page.diagrams.every(svg => !svg.includes('foreignObject')));
    assert.ok(page.diagrams.every(svg => !svg.includes('example.invalid')));
    assert.deepEqual(requests.filter(url => /^(?:https?|file):/.test(url) && !url.startsWith(origin + '/')), []);
    assert.ok(!requests.some(url => url.includes('/_markview/diagram-icon.png')));
    assert.deepEqual(securityMessages, []);
    console.log('PASS Mermaid serve browser acceptance');
  } finally {
    session?.close();
    await Promise.all([stop(browser), stop(server)]);
    await rm(work, { recursive: true, force: true });
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
