(() => {
  // about:srcdoc inherits the page policy, including its script nonce. An
  // opaque origin and a stricter policy in the renderer keep it apart from
  // the page, with no access to its DOM, storage, or review credentials.
  const script = document.currentScript;
  const nonce = script.nonce || crypto.randomUUID();
  const assets = new URL('./', script.src);
  const version = new URL(script.src).search;
  let renderer;
  let nextId = 0;
  function openRenderer() {
    const channel = new MessageChannel();
    const frame = document.createElement('iframe');
    frame.sandbox = 'allow-scripts';
    // An off-screen browsing context still provides SVG layout metrics.
    frame.style.cssText = 'position:fixed;top:0;left:-4096px;width:1024px;height:768px;visibility:hidden;pointer-events:none';
    frame.setAttribute('aria-hidden', 'true');
    frame.tabIndex = -1;
    frame.srcdoc = `<!doctype html><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'nonce-${nonce}'; style-src 'unsafe-inline'; form-action 'none'; base-uri 'none'">
<script nonce="${nonce}" src="${assets}mermaid.js${version}"></script>
<script nonce="${nonce}" src="${assets}mermaid-frame.js${version}"></script>
<body>
<script nonce="${nonce}">
if (!globalThis.markviewMermaidReady) {
  addEventListener('message', event => {
    if (event.source === parent && event.data === 'markview-mermaid' && event.ports.length === 1) {
      event.ports[0].postMessage({ unavailable: true });
    }
  });
}
</script>
</body>`;
    frame.addEventListener('load', () => {
      frame.contentWindow.postMessage('markview-mermaid', '*', [channel.port2]);
    }, { once: true });
    document.body.append(frame);
    const port = channel.port1;
    const current = { pending: new Map() };
    // Resolve every render still waiting on this renderer and drop it, so
    // a hung or missing renderer never leaves later fences behind it.
    current.discard = error => {
      clearTimeout(loadTimer);
      if (renderer === current) renderer = null;
      frame.remove();
      port.close();
      for (const finish of [...current.pending.values()]) finish({ error });
    };
    current.ready = new Promise(resolve => { current.markReady = resolve; });
    const loadTimer = setTimeout(() => current.discard(unavailable), 15000);
    port.addEventListener('message', ({ data }) => {
      if (data?.ready) {
        clearTimeout(loadTimer);
        current.markReady();
      } else if (data?.unavailable) {
        current.discard(unavailable);
      } else {
        current.pending.get(data?.id)?.(data);
      }
    });
    port.start();
    current.port = port;
    return current;
  }

  const unavailable = 'Mermaid renderer unavailable.';

  function renderSource(source) {
    const current = renderer ||= openRenderer();
    const id = ++nextId;
    return new Promise(resolve => {
      let timeout;
      function finish(result) {
        clearTimeout(timeout);
        current.pending.delete(id);
        resolve(result);
      }
      current.pending.set(id, finish);
      // The time limit covers rendering, not loading the bundle.
      void current.ready.then(() => {
        if (!current.pending.has(id)) return;
        current.port.postMessage({ id, source });
        timeout = setTimeout(() => {
          finish({ error: 'Mermaid renderer timed out.' });
          current.discard(unavailable);
        }, 15000);
      });
    });
  }

  async function renderFence(main, { code, source, group, fail }) {
    // A body replacement removes its groups even when the source revision repeats.
    const isCurrent = () => main.isConnected && main.contains(group) && group.contains(code);
    const result = await renderSource(code.textContent);
    if (!isCurrent()) return;
    if (typeof result.svg === 'string') {
      // An SVG loaded as an image cannot execute code, follow links, or load
      // external subresources. Its contents never enter the review page DOM.
      const diagram = document.createElement('img');
      diagram.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(result.svg);
      diagram.alt = result.title || 'Mermaid diagram';
      diagram.style.maxWidth = '100%';
      // Mermaid draws dark strokes on a transparent canvas, unreadable on a dark page.
      Object.assign(diagram.style, {
        background: '#fff', borderRadius: '8px', boxSizing: 'border-box', padding: '12px',
      });
      diagram.setAttribute('data-markview-review-exclude', '');
      try {
        await diagram.decode();
        if (!isCurrent()) return;
        group.prepend(diagram);
        source.hidden = true;
        const toggle = group.querySelector('[data-markview-mermaid-toggle]');
        if (toggle) {
          toggle.hidden = false;
          const visibilityChanged = () =>
            main.dispatchEvent(new CustomEvent('markview-mermaid-visibility', { detail: group }));
          toggle.addEventListener('click', () => {
            source.hidden = !source.hidden;
            toggle.textContent = source.hidden ? 'Show source' : 'Hide source';
            toggle.setAttribute('aria-expanded', String(!source.hidden));
            visibilityChanged();
          });
          visibilityChanged();
        }
        return;
      } catch {
        if (!isCurrent()) return;
        result.error = 'Mermaid diagram output could not be displayed.';
      }
    }
    fail(typeof result.error === 'string' ? result.error : 'Mermaid rendering failed.');
  }

  window.markviewRenderMermaid = (main, fences) => {
    for (const fence of fences) void renderFence(main, fence);
  };
})();
