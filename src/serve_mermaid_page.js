(() => {
  // about:srcdoc inherits the page policy, including its script nonce. An
  // opaque origin and a stricter policy in the renderer keep it apart from
  // the page, with no access to its DOM, storage, or review credentials.
  const nonce = document.currentScript.nonce || crypto.randomUUID();
  let renderer;
  let nextId = 0;
  let installedGeneration;
  function openRenderer() {
    const channel = new MessageChannel();
    const frame = document.createElement('iframe');
    frame.sandbox = 'allow-scripts';
    // An off-screen browsing context still provides SVG layout metrics.
    frame.style.cssText = 'position:fixed;top:0;left:-4096px;width:1024px;height:768px;visibility:hidden;pointer-events:none';
    frame.setAttribute('aria-hidden', 'true');
    frame.tabIndex = -1;
    const assets = new URL('/_markview/mermaid/', location.href);
    frame.srcdoc = `<!doctype html><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'nonce-${nonce}'; style-src 'unsafe-inline'; form-action 'none'; base-uri 'none'">
<script nonce="${nonce}" src="${assets}mermaid.js"></script>
<script nonce="${nonce}" src="${assets}mermaid-frame.js"></script>
<body></body>`;
    frame.addEventListener('load', () => {
      frame.contentWindow.postMessage('markview-mermaid', '*', [channel.port2]);
    }, { once: true });
    document.body.append(frame);
    channel.port1.start();
    return channel.port1;
  }

  function renderSource(source) {
    renderer ||= openRenderer();
    const id = ++nextId;
    return new Promise(resolve => {
      function finish(result) {
        clearTimeout(timeout);
        renderer.removeEventListener('message', receive);
        resolve(result);
      }
      function receive({ data }) {
        if (data?.id === id) finish(data);
      }
      const timeout = setTimeout(() => finish({ error: 'Mermaid renderer unavailable.' }), 15000);
      renderer.addEventListener('message', receive);
      renderer.postMessage({ id, source });
    });
  }

  async function renderFence(main, code, generation) {
    const source = code.parentElement;
    const fence = source.closest('.markview-code-block') || source;
    const isCurrent = () => generation === installedGeneration && main.isConnected &&
      main.contains(fence) && fence.contains(code);
    const review = main.matches('main[data-source-revision]') ? main : null;
    let controls;
    let toggle;
    if (review) {
      fence.setAttribute('data-markview-mermaid-source', '');
      controls = document.createElement('div');
      controls.className = 'markview-mermaid-controls';
      controls.setAttribute('data-markview-review-exclude', '');
      toggle = document.createElement('button');
      toggle.type = 'button';
      toggle.hidden = true;
      toggle.textContent = 'Show source';
      toggle.setAttribute('aria-expanded', 'false');
      const comment = document.createElement('button');
      comment.type = 'button';
      comment.textContent = 'Comment on diagram';
      comment.disabled = true;
      comment.dataset.markviewMermaidComment = /[^\p{White_Space}]/u.test(code.textContent) ? 'available' : 'empty';
      const attached = document.createElement('span');
      attached.setAttribute('data-markview-mermaid-comments', '');
      controls.append(toggle, comment, attached);
      fence.before(controls);
    }
    const result = await renderSource(code.textContent);
    if (!isCurrent()) return;
    if (typeof result.svg === 'string') {
      // An SVG loaded as an image cannot execute code, follow links, or load
      // external subresources. Its contents never enter the review page DOM.
      const diagram = document.createElement('img');
      diagram.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(result.svg);
      diagram.alt = result.title || 'Mermaid diagram';
      diagram.style.maxWidth = '100%';
      diagram.setAttribute('data-markview-review-exclude', '');
      try {
        await diagram.decode();
        if (!isCurrent()) return;
        (controls || fence).before(diagram);
        fence.hidden = true;
        if (toggle) {
          toggle.hidden = false;
          toggle.addEventListener('click', () => {
            fence.hidden = !fence.hidden;
            toggle.textContent = fence.hidden ? 'Show source' : 'Hide source';
            toggle.setAttribute('aria-expanded', String(!fence.hidden));
            review.dispatchEvent(new Event('markview-mermaid-visibility'));
          });
          review.dispatchEvent(new Event('markview-mermaid-visibility'));
        }
        return;
      } catch {
        if (!isCurrent()) return;
        result.error = 'Mermaid diagram output could not be displayed.';
      }
    }
    const diagnostic = document.createElement('p');
    diagnostic.setAttribute('data-markview-review-exclude', '');
    diagnostic.textContent = typeof result.error === 'string' ? result.error : 'Mermaid rendering failed.';
    fence.after(diagnostic);
  }

  window.markviewRenderMermaid = main => {
    // The same source revision can be installed more than once. Track the
    // lifetime of this body independently from its review revision.
    const generation = Symbol();
    installedGeneration = generation;
    for (const code of main.querySelectorAll('pre > code.language-mermaid')) {
      void renderFence(main, code, generation);
    }
    main.dispatchEvent(new Event('markview-mermaid-visibility'));
  };
})();
