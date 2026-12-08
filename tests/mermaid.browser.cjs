const assert = require('node:assert/strict');
const { execFileSync, spawn } = require('node:child_process');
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
  'Before 🚀 naïve',
  '',
  '```mermaid',
  'flowchart LR',
  '  First --> Second',
  '```',
  '',
  'After 🐙 café',
  '',
  '```mermaid',
  'flowchart LR',
  '  %% ' + 'x'.repeat(1100),
  '  Broken -->',
  '```',
  '',
  '```mermaid',
  '%%{init: {"theme":"dark","securityLevel":"loose","htmlLabels":true}}%%',
  '---',
  'title: "Plain title with img: in text"',
  'config:',
  '  theme: dark',
  '  securityLevel: loose',
  '  htmlLabels: true',
  '---',
  'flowchart LR',
  '  A["<b>Label</b>"] --> B["Create image (preview)"]',
  '  click A "https://example.invalid/link"',
  '  click B callback',
  '```',
  ...['https://example.invalid/icon.png', 'file:///local-icon.png', '/_markview/diagram-icon.png'].flatMap(url => [
    '', '```mermaid', 'flowchart LR', `  Icon@{ img: "${url}", label: "Icon" }`, '```',
  ]),
].join('\n');

async function saveComment(session, body) {
  await session.evaluate(`(() => {
    const composer = document.querySelector('.markview-review-composer');
    const input = composer.querySelector('textarea');
    input.value = ${JSON.stringify(body)};
    input.dispatchEvent(new Event('input', { bubbles: true }));
    composer.requestSubmit();
  })()`);
  await until(() => session.evaluate(`document.querySelector('.markview-review-cards').textContent.includes(${JSON.stringify(body)})`),
    'The review comment was not saved');
}

async function loadReview(session) {
  return session.evaluate(`fetch('/_markview/annotations?doc=%2Fmermaid.md')
    .then(response => response.json())`);
}

async function selectText(session, first, last = first) {
  await session.evaluate(`(() => {
    const walker = document.createTreeWalker(document.querySelector('main'), NodeFilter.SHOW_TEXT);
    const nodes = [];
    while (walker.nextNode()) nodes.push(walker.currentNode);
    const start = nodes.find(node => node.data.includes(${JSON.stringify(first)}));
    const end = nodes.find(node => node.data.includes(${JSON.stringify(last)}));
    const range = document.createRange();
    range.setStart(start, start.data.indexOf(${JSON.stringify(first)}));
    range.setEnd(end, end.data.indexOf(${JSON.stringify(last)}) + ${last.length});
    const selection = window.getSelection();
    selection.removeAllRanges();
    selection.addRange(range);
    document.dispatchEvent(new Event('selectionchange'));
  })()`);
}

async function commentOnSelection(session, body) {
  await until(() => session.evaluate("!document.querySelector('.markview-review-selection').hidden"),
    'The review selection did not expose a Comment button');
  await session.evaluate("document.querySelector('.markview-review-selection').click()");
  await saveComment(session, body);
}

async function verifyReview(session) {
  const layout = `(() => {
    const source = [...document.querySelectorAll('main pre > code')].find(code =>
      code.textContent.includes('First --> Second')).closest('.markview-code-block');
    const buttons = source.closest('[data-markview-mermaid-fence]').querySelectorAll('button');
    return { source, buttons };
  })()`;
  async function clickNearFirstDiagram(label) {
    await session.evaluate(`[...${layout}.buttons].find(button => button.textContent === ${JSON.stringify(label)}).click()`);
  }
  assert.ok(await session.evaluate(`${layout}.source.hidden`));
  assert.ok(await session.evaluate(`[...${layout}.buttons].some(button => button.textContent === 'Comment a1')`));
  await clickNearFirstDiagram('Comment a1');
  assert.equal(await session.evaluate("document.activeElement.dataset.annotation"), 'a1');
  await clickNearFirstDiagram('Comment on diagram');
  await saveComment(session, 'Whole diagram comment');

  await selectText(session, 'Before 🚀 naïve');
  await commentOnSelection(session, 'Before comment');
  await selectText(session, 'After 🐙 café');
  await commentOnSelection(session, 'After comment');
  await selectText(session, 'Before 🚀 naïve', 'After 🐙 café');
  await until(() => session.evaluate(`(() => {
    const note = document.querySelector('.markview-review-selection-note');
    return !note.hidden && note.textContent.includes('Show source');
  })()`), 'A range crossing hidden source did not prompt the reviewer to show it');
  await session.evaluate(`document.dispatchEvent(new KeyboardEvent('keydown', {
    key: 'K', ctrlKey: true, shiftKey: true, bubbles: true
  }))`);
  assert.ok(await session.evaluate("document.querySelector('.markview-review-composer').hidden"));

  await clickNearFirstDiagram('Show source');
  assert.equal(await session.evaluate(`${layout}.source.hidden`), false);
  assert.ok(await session.evaluate(`[...CSS.highlights.get('markview-annotations')].some(range =>
    range.toString() === 'First --> Second' && range.getClientRects().length)`));
  await selectText(session, 'Before 🚀 naïve', 'After 🐙 café');
  await commentOnSelection(session, 'Across visible source');
  await clickNearFirstDiagram('Hide source');
  assert.ok(await session.evaluate(`${layout}.source.hidden`));

  await selectText(session, 'Broken -->');
  await commentOnSelection(session, 'Failed source selection');
  assert.ok(await session.evaluate(`[...CSS.highlights.get('markview-annotations')].some(range =>
    range.toString() === 'Broken -->' && range.getClientRects().length)`));
  await session.evaluate(`[...document.querySelectorAll('main button')].find(button =>
    button.textContent === 'Comment on diagram' &&
    button.closest('[data-markview-mermaid-fence]').innerText.includes('Broken -->')).click()`);
  await saveComment(session, 'Long diagram comment');

  const { annotations } = await loadReview(session);
  const get = body => annotations.find(entry => entry.body === body);
  assert.deepEqual(get('Existing source comment').range, [62, 76]);
  assert.deepEqual(get('Whole diagram comment').range, [51, 76]);
  assert.equal(get('Whole diagram comment').quote, 'flowchart LR First --> Second');
  assert.deepEqual(get('Before comment').range, [39, 51]);
  assert.deepEqual(get('After comment').range, [76, 86]);
  assert.equal(get('Before comment').quote, 'Before 🚀 naïve');
  assert.equal(get('After comment').quote, 'After 🐙 café');
  assert.deepEqual(get('Across visible source').range, [39, 86]);
  assert.equal(get('Failed source selection').quote, 'Broken -->');
  assert.equal(get('Long diagram comment').quote, 'flowchart LR %% ' + 'x'.repeat(1100) + ' Broken -->');
  assert.ok(annotations.every(entry => entry.attached));
}

const fence = source => ['```mermaid', source, '```'].join('\n');

// Defer selected requests at the browser transport. Released requests still
// use the real sandboxed renderer and its normal result delivery.
function installRenderGate() {
  const postMessage = MessagePort.prototype.postMessage;
  window.diagramGate = { hold: false, pending: [], delivered: [] };
  const gate = window.diagramGate;
  MessagePort.prototype.postMessage = function (message, ...args) {
    if (!gate.hold || typeof message?.source !== 'string' || !Number.isInteger(message.id)) {
      return postMessage.call(this, message, ...args);
    }
    gate.pending.push({
      source: message.source,
      release: () => {
        const receive = ({ data }) => {
          if (data?.id !== message.id) return;
          this.removeEventListener('message', receive);
          gate.delivered.push(typeof data.svg === 'string' ? 'diagram' : 'error');
        };
        this.addEventListener('message', receive);
        postMessage.call(this, message, ...args);
      },
    });
  };
}

async function verifyRefresh(session, file, reviewMode, network) {
  await session.evaluate(`(${installRenderGate})()`);
  const text = "document.querySelector('main').innerText";
  const images = "[...document.querySelectorAll('main img')].map(img => decodeURIComponent(img.src))";
  const revision = "document.querySelector('main').dataset.sourceRevision";
  const pending = () => session.evaluate('diagramGate.pending.map(job => job.source)');
  const delivered = () => session.evaluate('diagramGate.delivered');
  const lookup = async body => (await loadReview(session)).annotations.find(entry => entry.body === body);
  const anchorNames = ['Existing source comment', 'Before comment'];
  const originalProseLines = reviewMode ? (await lookup('Before comment')).lines : null;
  let lastKnownFenceLines;
  const originalRevision = await session.evaluate(revision);

  async function edit(heading, ...sections) {
    await writeFile(file, ['# ' + heading, ...sections].join('\n\n'));
    await until(() => session.evaluate(
      `document.querySelector('main h1')?.textContent === ${JSON.stringify(heading)}`),
      `The edited document did not refresh: ${heading}`);
  }

  async function waitForRequests(count) {
    await until(async () => (await pending()).length === count,
      `Expected ${count} pending diagram render requests`);
    return pending();
  }

  async function release(count) {
    const previous = (await delivered()).length;
    await session.evaluate(`diagramGate.pending.splice(0, ${count}).map(job => job.release())`);
    await until(async () => (await delivered()).length === previous + count,
      'Released render results were not delivered');
    return (await delivered()).slice(previous).sort();
  }

  await session.evaluate('diagramGate.hold = true');
  await edit('Edited malformed fence',
    'While refreshing prose',
    'After 🐙 café',
    fence('flowchart LR\n  First --> Second'),
    fence('flowchart LR\n  %% changed\n  %% extra line\n  ChangedBroken -->'),
    fence('flowchart LR\n  AddedNode --> Target'));
  const changed = await waitForRequests(3);
  assert.ok(changed.some(source => source.includes('First --> Second')));
  assert.ok(changed.some(source => source.includes('ChangedBroken -->')));
  assert.ok(changed.some(source => source.includes('AddedNode -->')));
  assert.match(await session.evaluate(text), /ChangedBroken -->/);
  assert.doesNotMatch(await session.evaluate(text), /Plain title|Mermaid error/);
  await session.evaluate("document.querySelector('main .markview-copy-code').click()");
  await until(() => session.evaluate("document.querySelector('main .markview-copy-code').textContent === 'Copied'"),
    'Code copy did not work after refresh while diagrams were pending');
  if (reviewMode) {
    const currentRevision = await session.evaluate(revision);
    assert.notEqual(currentRevision, originalRevision);
    assert.equal((await loadReview(session)).source_revision, currentRevision);
    await until(() => session.evaluate("document.querySelector('.markview-verdict button:enabled')?.textContent === 'Approve'"),
      'The verdict controls were unavailable after refresh while diagrams were pending');
    await selectText(session, 'While refreshing prose');
    await commentOnSelection(session, 'Comment while refreshed diagrams are pending');
    assert.equal((await lookup('Comment while refreshed diagrams are pending')).quote, 'While refreshing prose');
    const fenceComment = await lookup('Existing source comment');
    assert.ok(fenceComment.attached);
    lastKnownFenceLines = fenceComment.lines;
    const prose = await lookup('Before comment');
    assert.equal(prose.attached, false);
    assert.deepEqual(prose.lines, originalProseLines);
  }
  assert.deepEqual(await release(3), ['diagram', 'diagram', 'error']);
  await until(() => session.evaluate(`${images}.length === 2 && /Mermaid error on line 4:/.test(${text})`),
    'Changed source and diagnostic did not replace the old fallback');
  assert.doesNotMatch(await session.evaluate(text), /Mermaid error on line 3:/);

  await edit('Superseded body',
    fence('flowchart LR\n  ObsoleteSuccess --> Target'),
    fence('flowchart LR\n  ObsoleteFailure -->'));
  await waitForRequests(2);
  const repeatedRevision = await session.evaluate(revision);
  if (reviewMode) {
    const fenceComment = await lookup('Existing source comment');
    assert.equal(fenceComment.attached, false);
    assert.deepEqual(fenceComment.lines, lastKnownFenceLines);
  }
  // Request the same document again through the page's normal refresh path.
  await session.evaluate('window.markviewReloadDocument()');
  await waitForRequests(4);
  assert.equal(await session.evaluate(revision), repeatedRevision);
  assert.deepEqual(await release(2), ['diagram', 'error']);
  assert.deepEqual(await session.evaluate(images), []);
  assert.doesNotMatch(await session.evaluate(text), /Mermaid error/);

  await edit('Recovered body',
    'Before 🚀 naïve',
    fence('flowchart LR\n  First --> Second'),
    'After 🐙 café',
    fence('flowchart LR\n  ChangedBroken --> Repaired'));
  await waitForRequests(4);
  assert.deepEqual(await release(2), ['diagram', 'error']);
  assert.doesNotMatch(await session.evaluate(text), /Obsolete|Mermaid error/);
  assert.deepEqual(await session.evaluate(images), []);

  // Fail a later reload before it installs any body. This must not make
  // pending renders for the recovered body stale.
  network.failRefresh = true;
  await session.evaluate('window.markviewReloadDocument()');
  assert.equal(network.failRefresh, false);
  assert.deepEqual(await release(2), ['diagram', 'diagram']);
  await until(() => session.evaluate(`(() => {
    const diagrams = ${images};
    return diagrams.length === 2 && diagrams.some(svg => svg.includes('ChangedBroken') && svg.includes('Repaired'));
  })()`), 'The recovered diagrams could not render after a failed refresh');
  assert.doesNotMatch(await session.evaluate(text), /Mermaid error|Obsolete/);
  if (reviewMode) {
    for (const name of anchorNames) assert.ok((await lookup(name)).attached, name + ' did not reattach');
  }
}

async function verifyAmbiguousAnchor(session, file) {
  const quote = 'Choice --> Destination';
  const center = 30;
  function documentWithCandidates(title, ...targetLines) {
    const lines = ['# ' + title, ''];
    for (const targetLine of targetLines) {
      while (lines.length < targetLine - 5) lines.push('');
      lines.push('Z'.repeat(80), '', '```mermaid', 'flowchart LR', '  ' + quote, '```', '', 'Y'.repeat(80), '');
    }
    return lines.join('\n');
  }
  async function install(title, ...targetLines) {
    await writeFile(file, documentWithCandidates(title, ...targetLines));
    await until(() => session.evaluate(`document.querySelector('main h1')?.textContent === ${JSON.stringify(title)}`),
      'The ambiguity fixture did not refresh');
  }
  const toggle = "document.querySelector('[data-markview-mermaid-toggle]')";
  const lookup = async () => (await loadReview(session)).annotations.find(entry => entry.body === 'Ambiguous anchor comment');

  await session.evaluate('diagramGate.hold = false');
  await install('One diagram to comment on', center);
  await until(() => session.evaluate(`!${toggle}?.hidden && ${toggle}?.textContent === 'Show source'`),
    'The ambiguity fixture did not render the initial diagram');
  await session.evaluate(toggle + '.click()');
  await selectText(session, quote);
  await commentOnSelection(session, 'Ambiguous anchor comment');
  assert.deepEqual((await lookup()).lines, [center, center]);

  // Both copies have identical quote and context, and are the same distance
  // from the saved line. The server must avoid choosing one of them.
  await install('Two equally plausible diagrams', center - 10, center + 10);
  const detached = await lookup();
  assert.equal(detached.attached, false);
  assert.equal(detached.range, null);
  assert.deepEqual(detached.lines, [center, center]);

  await install('One remaining diagram', center + 10);
  const attached = await lookup();
  assert.equal(attached.attached, true);
  assert.deepEqual(attached.lines, [center + 10, center + 10]);
}

async function verifyLoaderFailure(session, file, origin, reviewMode) {
  const source = 'LoaderFailure --> Target';
  await session.send('Page.navigate', { url: 'about:blank' });
  await until(() => session.evaluate("location.href === 'about:blank'"), 'The previous renderer page did not unload');
  await writeFile(file, '# Failed renderer asset\n\n' + fence('flowchart LR\n  ' + source));
  await session.send('Network.setBlockedURLs', { urls: ['*/mermaid-page.js?*'] });
  await session.send('Page.navigate', { url: origin });
  const main = "document.querySelector('main')";
  await until(() => session.evaluate(`${main}?.innerText.includes('Mermaid renderer unavailable.')`),
    'A failed renderer asset did not show a per-fence diagnostic');
  await session.send('Network.setBlockedURLs', { urls: [] });
  assert.ok(await session.evaluate(`${main}.innerText.includes(${JSON.stringify(source)})`));
  assert.equal(await session.evaluate(`${main}.querySelector('img')`), null);
  if (reviewMode) {
    const action = "document.querySelector('[data-markview-mermaid-comment]')";
    await until(() => session.evaluate(`${action} && !${action}.disabled`),
      'A failed renderer asset did not expose the review action');
    await session.evaluate(action + '.click()');
    await saveComment(session, 'Fallback comment after renderer load failed');
  }

  const repaired = 'LoaderRecovered --> Target';
  await writeFile(file, '# Recovered renderer asset\n\n' + fence('flowchart LR\n  ' + repaired));
  await until(() => session.evaluate(`[...document.querySelectorAll('main img')].some(img =>
    decodeURIComponent(img.src).includes('LoaderRecovered') && img.complete && img.naturalWidth)`),
    'A successful refresh did not retry the failed renderer asset');
  assert.doesNotMatch(await session.evaluate(`${main}.innerText`), /Mermaid renderer unavailable/);
}

async function verifyFirstFenceAfterRefresh(session, file, origin) {
  const plain = '# Awaiting first fence';
  await writeFile(file, plain);
  await session.send('Page.navigate', { url: origin });
  await until(() => session.evaluate("document.querySelector('main h1')?.textContent === 'Awaiting first fence'"),
    'The page without fences did not load');
  assert.equal(await session.evaluate("document.querySelector('main img')"), null);
  await writeFile(file, plain + '\n\n' + fence('flowchart LR\n  NewlyAdded --> Target'));
  await until(() => session.evaluate(`[...document.querySelectorAll('main img')].some(img =>
    decodeURIComponent(img.src).includes('NewlyAdded') && img.complete && img.naturalWidth)`),
    'A fence added to a page that started without diagrams did not render');
}

async function main() {
  const reviewMode = process.argv.includes('--review');
  const mode = reviewMode ? '--review' : '--serve';
  const cli = resolve(process.argv[2] || 'target/debug/markview');
  const chrome = process.env.MARKVIEW_BROWSER || (process.platform === 'darwin'
    ? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome' : 'chromium');
  const work = await mkdtemp(join(tmpdir(), 'markview-mermaid-browser-'));
  const profile = join(work, 'profile');
  const file = join(work, 'mermaid.md');
  await writeFile(file, fixture);
  const notices = execFileSync(cli, ['--third-party-notices'], { cwd: work, encoding: 'utf8' });
  assert.match(notices, /Third-party notices for the Mermaid browser bundle/);
  const server = spawn(cli, [
    mode, ...(reviewMode ? ['--no-open'] : []), '--port', '0', file,
  ], { cwd: work });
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
    const responses = new Map();
    const securityMessages = [];
    const held = [];
    const network = { failRefresh: false };
    async function watch(sessionId) {
      await session.send('Network.enable', {}, sessionId);
      await session.send('Network.setCacheDisabled', { cacheDisabled: true }, sessionId);
      await session.send('Log.enable', {}, sessionId);
      await session.send('Fetch.enable', { patterns: [{ urlPattern: '*' }] }, sessionId);
    }
    session.on('Network.requestWillBeSent', ({ request }) => requests.push(request.url));
    session.on('Network.responseReceived', ({ response }) => responses.set(response.url, response));
    session.on('Log.entryAdded', ({ entry }) => {
      if (entry.source === 'security') securityMessages.push(entry.text);
    });
    session.on('Fetch.requestPaused', ({ requestId, request, resourceType }, sessionId) => {
      requests.push(request.url);
      const url = new URL(request.url);
      if (['http:', 'https:', 'file:'].includes(url.protocol) && url.origin !== origin) {
        void session.send('Fetch.failRequest', { requestId, errorReason: 'BlockedByClient' }, sessionId);
      } else if (network.failRefresh && url.pathname === '/' && ['Fetch', 'XHR'].includes(resourceType)) {
        network.failRefresh = false;
        void session.send('Fetch.failRequest', { requestId, errorReason: 'Failed' }, sessionId);
      } else if (url.pathname.endsWith('/mermaid-page.js') && !held.length) held.push({ requestId, sessionId });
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
    if (reviewMode) {
      await until(() => session.evaluate("document.querySelector('.markview-verdict button:enabled')?.textContent === 'Approve'"),
        'The verdict controls were unavailable while rendering was pending');
      assert.equal((await loadReview(session)).source_revision,
        await session.evaluate('document.querySelector("main").dataset.sourceRevision'));
      await selectText(session, 'First --> Second');
      await commentOnSelection(session, 'Existing source comment');
    }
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
    assert.match(page.text, /Mermaid error on line 3:/);
    assert.equal(page.text.match(/External resources are disabled/g)?.length, 3);
    await session.evaluate("document.querySelector('main img').click()");
    assert.equal(await session.evaluate('location.origin'), origin);
    assert.ok(page.diagrams.some(svg => svg.includes('Plain title with img: in text') && /\bCreate\s+image\s+\(preview\)/.test(svg.replace(/<[^>]*>/g, ' '))));
    assert.ok(page.diagrams.some(svg => /First.*Second/s.test(svg)));
    assert.ok(await session.evaluate("[...document.querySelectorAll('main img')].every(img => img.naturalWidth > 45)"));
    assert.ok(page.diagrams.every(svg => !svg.includes('foreignObject')));
    assert.ok(page.diagrams.every(svg => !svg.includes('example.invalid')));
    if (reviewMode) {
      // The isolated renderer has an opaque origin and cannot read the page token.
      assert.ok(await session.evaluate(`[...document.querySelectorAll('iframe')].some(frame =>
        frame.sandbox.contains('allow-scripts') && !frame.sandbox.contains('allow-same-origin') &&
        frame.contentDocument === null)`));
      await verifyReview(session);
    }
    await verifyRefresh(session, file, reviewMode, network);
    if (reviewMode) await verifyAmbiguousAnchor(session, file);
    await verifyFirstFenceAfterRefresh(session, file, origin);
    await verifyLoaderFailure(session, file, origin, reviewMode);
    const assetVersion = new URL([...responses.keys()].find(url =>
      new URL(url).pathname === '/_markview/mermaid/mermaid-page.js')).search;
    assert.match(assetVersion, /^\?v=[0-9a-f]{16}$/);
    for (const asset of ['mermaid-page.js', 'mermaid.js', 'mermaid-frame.js']) {
      const response = responses.get(origin + '/_markview/mermaid/' + asset + assetVersion);
      assert.equal(response?.status, 200, asset + ' did not load locally at the shared version');
      const headers = Object.fromEntries(Object.entries(response.headers).map(([key, value]) => [key.toLowerCase(), value]));
      assert.equal(headers['cache-control'], 'public, max-age=31536000, immutable');
    }
    assert.deepEqual(requests.filter(url => /^(?:https?|file):/.test(url) && !url.startsWith(origin + '/')), []);
    assert.ok(!requests.some(url => url.includes('/_markview/diagram-icon.png')));
    assert.deepEqual(securityMessages, []);
    console.log(`PASS Mermaid ${mode} browser acceptance`);
  } finally {
    session?.close();
    await Promise.all([stop(browser), stop(server)]);
    await rm(work, { recursive: true, force: true, maxRetries: 3 });
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
