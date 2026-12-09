(() => {
  // Package code creates Image objects during layout of image shapes.
  // Disable this sink in the renderer's isolated realm before it sees input.
  class DisabledImage extends Image {
    set src(_) { throw new Error('External resources are disabled in Mermaid diagrams.'); }
  }
  globalThis.Image = DisabledImage;
  const api = globalThis.mermaid;
  if (!api) return;
  const maxTextSize = 50000;
  api.initialize({
    startOnLoad: false,
    securityLevel: 'strict',
    htmlLabels: false,
    maxTextSize,
    suppressErrorRendering: true,
    flowchart: { htmlLabels: false },
  });

  function prepare(source) {
    // Keep the authored line numbers while discarding directives and
    // comments. Send only the title from frontmatter to Mermaid's parser.
    const lines = source.replace(/\r\n?/g, '\n').replace(
      /%{2}\{[\s\S]*?(?:\}%{2}|$)/g,
      value => value.replace(/[^\n]/g, ' ')
    ).split('\n').map(line => /^\s*%%/.test(line) ? '' : line);
    let start = lines.findIndex(line => line.trim());
    let header = '';
    if (start !== -1 && lines[start].trim() === '---') {
      const end = lines.findIndex((line, index) => index > start && line.trim() === '---');
      if (end !== -1) {
        const title = lines.slice(start + 1, end)
          .find(line => /^title\s*:\s*[^|>]/.test(line.trimStart()) && !/^\s/.test(line));
        if (title) header = `---\n${title}\n---\n`;
        start = end + 1;
      }
    }
    while (start >= 0 && start < lines.length && !lines[start].trim()) start++;
    const offset = Math.max(0, start);
    return { header, body: lines.slice(offset).join('\n'), offset, headerLines: header ? 3 : 0 };
  }

  function rejectResources(source) {
    // Inspect styling where Mermaid can emit CSS. CSS-looking words in
    // ordinary labels are text. Shape declarations and Markdown images have
    // separate resource syntax, while the frame policy guards all sinks.
    const styles = [...source.matchAll(/(?:^|[;\n])\s*(?:classDef|style|linkStyle)\b[^\n]*/gi)]
      .map(([style]) => style).join('\n');
    const css = styles.replace(/\/\*[\s\S]*?\*\//g, '').replace(
      /\\(?:([0-9a-f]{1,6})\s?|(.)|\r?\n)/gi,
      (_, hex, escaped) => hex
        ? String.fromCodePoint(Math.min(parseInt(hex, 16), 0x10ffff))
        : escaped || ''
    );
    const imageShape = /@\{(?:(?:"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*')|[^{}'"])*?(?:\bimg|["']img["'])\s*:/i;
    const imageMarkup = /!\[[^\]\n]*\](?:\s*\(|\s*\[)|<\s*(?:img|image|iframe|link|video|audio|source|object|embed)\b/i;
    if (/(?:\b(?:url|src|image|(?:-webkit-)?image-set)\s*\(|@import\b)/i.test(css)
        || imageShape.test(source) || imageMarkup.test(source)) {
      throw new Error('External resources are disabled in Mermaid diagrams.');
    }
  }

  function staticSvg(markup) {
    const svg = new DOMParser().parseFromString(markup, 'image/svg+xml').documentElement;
    if (svg.localName !== 'svg' || svg.namespaceURI !== 'http://www.w3.org/2000/svg') {
      throw new Error('Mermaid returned invalid diagram output.');
    }
    for (const active of svg.querySelectorAll('a')) active.replaceWith(...active.childNodes);
    for (const element of svg.querySelectorAll('script, foreignObject, image, iframe, animate, set, animateMotion, animateTransform')) {
      element.remove();
    }
    for (const element of [svg, ...svg.querySelectorAll('*')]) {
      for (const attribute of [...element.attributes]) {
        if (attribute.localName.startsWith('on') ||
            (attribute.localName === 'href' && !attribute.value.startsWith('#'))) {
          element.removeAttributeNode(attribute);
        }
      }
    }
    const dimensions = svg.getAttribute('viewBox')?.trim().split(/\s+/).map(Number);
    if (dimensions?.length === 4 && dimensions.every(Number.isFinite)) {
      svg.setAttribute('width', dimensions[2]);
      svg.setAttribute('height', dimensions[3]);
    }
    const freeze = svg.ownerDocument.createElementNS(svg.namespaceURI, 'style');
    freeze.textContent = '* { animation: none !important; transition: none !important; }';
    svg.append(freeze);
    return { svg: new XMLSerializer().serializeToString(svg), title: svg.querySelector('title')?.textContent };
  }

  async function render({ id, source }, reply) {
    const container = document.createElement('div');
    document.body.append(container);
    const { header, body, offset, headerLines } = prepare(source);
    try {
      if (source.length > maxTextSize) throw new Error('Diagram exceeds the Mermaid source size limit.');
      rejectResources(body);
      const { svg } = await api.render('markview-diagram-' + id, header + body, container);
      reply({ id, ...staticSvg(svg) });
    } catch (error) {
      const message = String(error.message || error);
      const reported = error.hash?.loc?.first_line ?? error.line
        ?? Number(message.match(/parse error on line (\d+)/i)?.[1]);
      const line = Number.isInteger(reported) && reported > headerLines
        ? offset + reported - headerLines
        : null;
      const detail = /^parse error/i.test(message)
        ? 'Invalid diagram syntax.'
        : message.split('\n')[0].slice(0, 180);
      const errorText = line
        ? `Mermaid error on line ${line}: ${detail}`
        : `Mermaid error: ${detail}`;
      reply({ id, error: errorText });
    } finally {
      container.remove();
    }
  }

  window.addEventListener('message', function connect(event) {
    if (event.source !== parent || event.data !== 'markview-mermaid' || event.ports.length !== 1) return;
    window.removeEventListener('message', connect);
    const port = event.ports[0];
    port.postMessage({ ready: true });
    port.onmessage = ({ data }) => {
      if (Number.isSafeInteger(data?.id) && typeof data.source === 'string') {
        void render(data, result => port.postMessage(result));
      }
    };
  });
  globalThis.markviewMermaidReady = true;
})();
