(() => {
  const formatTime = (date) => date.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit', second: '2-digit' });
  const updateModifiedTimes = () => {
    document.querySelectorAll('[data-markview-modified-at]').forEach((element) => {
      const millis = Number(element.dataset.timestampMs);
      if (!Number.isFinite(millis)) {
        element.textContent = 'unknown';
        return;
      }
      const modified = new Date(millis);
      element.dateTime = modified.toISOString();
      element.textContent = formatTime(modified);
    });
  };
  const updateRefreshTime = () => {
    const now = new Date();
    document.querySelectorAll('[data-markview-refreshed-at]').forEach((element) => {
      element.dateTime = now.toISOString();
      element.textContent = formatTime(now);
    });
  };
  updateModifiedTimes();
  updateRefreshTime();
  const themeButtons = document.querySelectorAll('[data-markview-theme]');
  const showTheme = (choice) => {
    if (choice === 'light' || choice === 'dark') document.documentElement.dataset.theme = choice;
    else delete document.documentElement.dataset.theme;
    themeButtons.forEach((button) => {
      button.setAttribute('aria-pressed', String(button.dataset.markviewTheme === choice));
    });
  };
  let savedTheme = 'auto';
  try {
    const stored = localStorage.getItem('markview-theme');
    if (stored === 'light' || stored === 'dark') savedTheme = stored;
  } catch { /* Preference storage is optional. */ }
  showTheme(savedTheme);
  themeButtons.forEach((button) => {
    button.addEventListener('click', () => {
      const choice = button.dataset.markviewTheme;
      showTheme(choice);
      try {
        if (choice === 'auto') localStorage.removeItem('markview-theme');
        else localStorage.setItem('markview-theme', choice);
      } catch { /* Preference storage is optional. */ }
    });
  });
  const outline = document.querySelector('[data-markview-outline]');
  const comments = document.querySelector('[data-markview-comments]');
  const buildOutline = () => {
    if (!outline) return;
    outline.replaceChildren();
    const headings = document.querySelectorAll('main h1[id], main h2[id], main h3[id], main h4[id], main h5[id], main h6[id]');
    headings.forEach((heading) => {
      const link = document.createElement('a');
      link.href = '#' + heading.id;
      link.dataset.level = heading.tagName.slice(1);
      link.textContent = heading.textContent;
      outline.append(link);
    });
    if (!headings.length) {
      const empty = document.createElement('p');
      empty.textContent = 'This document has no headings.';
      outline.append(empty);
    }
  };
  document.querySelectorAll('[data-markview-tab]').forEach((tab) => {
    tab.addEventListener('click', () => {
      const showOutline = tab.dataset.markviewTab === 'outline';
      document.querySelectorAll('[data-markview-tab]').forEach((other) => {
        other.setAttribute('aria-selected', String(other === tab));
      });
      if (comments) comments.hidden = showOutline;
      if (outline) outline.hidden = !showOutline;
    });
  });
  buildOutline();

  // Phone layout: the thumb bar shows one panel at a time as a bottom sheet.
  // Wide layouts ignore the attribute this sets.
  const sheetButtons = document.querySelectorAll('[data-markview-sheet]');
  const showSheet = (name) => {
    if (name) document.documentElement.dataset.markviewOpen = name;
    else delete document.documentElement.dataset.markviewOpen;
    sheetButtons.forEach((button) => {
      button.setAttribute('aria-expanded', String(button.dataset.markviewSheet === name));
    });
    if (name === 'comments' || name === 'outline') document.querySelector(`[data-markview-tab="${name}"]`)?.click();
  };
  sheetButtons.forEach((button) => {
    button.addEventListener('click', () => {
      const name = button.dataset.markviewSheet;
      showSheet(document.documentElement.dataset.markviewOpen === name ? null : name);
    });
  });
  document.querySelector('.markview-scrim')?.addEventListener('click', () => showSheet(null));
  document.querySelectorAll('[data-markview-nav], [data-markview-outline]').forEach((list) => {
    list.addEventListener('click', (event) => { if (event.target.closest('a')) showSheet(null); });
  });
  // A phone's keyboard covers fixed elements without resizing the page, so the
  // sheet is told how much of the screen is still visible. Pinch zoom shrinks
  // the visual viewport too, and is not a keyboard.
  const viewport = window.visualViewport;
  viewport?.addEventListener('resize', fitKeyboard);
  viewport?.addEventListener('scroll', fitKeyboard);
  function fitKeyboard() {
    const covered = viewport.scale > 1.01 ? 0 : window.innerHeight - viewport.height - viewport.offsetTop;
    const root = document.documentElement;
    root.toggleAttribute('data-markview-keyboard', window.innerHeight - viewport.height > 120 && viewport.scale <= 1.01);
    root.style.setProperty('--keyboard-h', `${Math.max(0, covered)}px`);
    root.style.setProperty('--visible-h', `${viewport.height}px`);
  }
  document.addEventListener('markview-review-reveal', () => showSheet('comments'));
  document.addEventListener('markview-review-located', () => showSheet(null));
  document.addEventListener('markview-review-finished', () => showSheet('finish'));
  document.addEventListener('markview-review-count', (event) => {
    const badge = document.querySelector('[data-markview-sheet="comments"]')?.querySelector('b');
    if (badge) badge.textContent = event.detail || '';
  });

  const main = document.querySelector('main');
  const attachCodeCopy = createMarkviewCodeCopy(main);
  window.markviewAttachCodeCopy = () => attachCodeCopy(text => navigator.clipboard.writeText(text));
  window.markviewAttachCodeCopy();
  const shell = document.currentScript;
  let loadingMermaid = false;
  let mermaidFences = [];

  function prepareMermaidFence(code) {
    const source = code.closest('.markview-code-block') || code.parentElement;
    const group = document.createElement('div');
    group.setAttribute('data-markview-mermaid-fence', '');
    source.setAttribute('data-markview-mermaid-source', '');
    source.before(group);
    group.append(source);

    if ('sourceRevision' in main.dataset) {
      const controls = document.createElement('div');
      controls.className = 'markview-mermaid-controls';
      controls.setAttribute('data-markview-review-exclude', '');
      const toggle = document.createElement('button');
      toggle.type = 'button';
      toggle.hidden = true;
      toggle.textContent = 'Show source';
      toggle.setAttribute('aria-expanded', 'false');
      toggle.setAttribute('data-markview-mermaid-toggle', '');
      const comment = document.createElement('button');
      comment.type = 'button';
      comment.textContent = 'Comment on diagram';
      comment.disabled = true;
      comment.dataset.markviewMermaidComment = /[^\p{White_Space}]/u.test(code.textContent) ? 'available' : 'empty';
      const attached = document.createElement('span');
      attached.setAttribute('data-markview-mermaid-comments', '');
      controls.append(toggle, comment, attached);
      group.prepend(controls);
    }

    function fail(message) {
      const diagnostic = document.createElement('p');
      diagnostic.setAttribute('data-markview-review-exclude', '');
      diagnostic.textContent = message;
      group.append(diagnostic);
    }

    return { code, source, group, fail };
  }

  function renderMermaid() {
    mermaidFences = [...main.querySelectorAll('pre > code.language-mermaid')].map(prepareMermaidFence);
    if (mermaidFences.length) main.dispatchEvent(new Event('markview-mermaid-fences'));
    if (loadingMermaid || !mermaidFences.length) return;
    if (window.markviewRenderMermaid) {
      window.markviewRenderMermaid(main, mermaidFences);
      return;
    }
    // Parsed replacement documents carry a different nonce. Load against
    // the shell that is actually installed, including when a fence is added.
    const script = document.createElement('script');
    script.src = shell.dataset.markviewMermaidUrl;
    if (shell.nonce) script.nonce = shell.nonce;
    loadingMermaid = true;
    function failed() {
      loadingMermaid = false;
      script.remove();
      for (const fence of mermaidFences) fence.fail('Mermaid renderer unavailable.');
    }
    script.addEventListener('load', () => {
      if (!window.markviewRenderMermaid) {
        failed();
        return;
      }
      loadingMermaid = false;
      window.markviewRenderMermaid(main, mermaidFences);
    }, { once: true });
    script.addEventListener('error', failed, { once: true });
    document.head.append(script);
  }

  renderMermaid();
  const events = new EventSource('/events');
  let loadingDocument = false;
  const refreshVerdict = () => { if (!loadingDocument) window.markviewVerdict?.refresh(); };
  events.addEventListener('annotations', (event) => {
    if (event.data === document.querySelector('main').dataset.markviewRoute) window.markviewReviewRefresh?.();
    refreshVerdict();
  });
  events.addEventListener('review-finished', () => {
    events.close();
    window.markviewVerdict?.done();
  });
  events.addEventListener('open', refreshVerdict);
  let refresh = 0;
  window.markviewReloadDocument = async () => {
    window.markviewVerdict?.invalidate();
    const sequence = ++refresh;
    loadingDocument = true;
    try {
      await reloadDocument(sequence);
    } catch {
      if (sequence === refresh) window.markviewVerdict?.unavailable();
    } finally {
      if (sequence === refresh) loadingDocument = false;
    }
  };
  events.onmessage = (event) => {
    if (window.markviewVerdict?.finished()) return;
    if (event.data === 'rescan') {
      location.reload();
      return;
    }
    if (event.data === 'reload') window.markviewReloadDocument();
  };
  async function reloadDocument(sequence) {
    const savedY = window.scrollY;
    const response = await fetch(location.pathname, { cache: 'no-store' });
    const text = await response.text();
    const next = new DOMParser().parseFromString(text, 'text/html');
    const currentMain = document.querySelector('main');
    const nextMain = next.querySelector('main');
    if (sequence !== refresh || window.markviewVerdict?.finished()) return;
    if (!response.ok) {
      if (response.status === 404 && window.markviewVerdict) location.replace('/');
      else window.markviewVerdict?.unavailable();
      return;
    }
    if (currentMain && nextMain) {
      currentMain.innerHTML = nextMain.innerHTML;
      // Only a page with review hooks has these. Assigning a missing one
      // would write the string "undefined" into the attribute.
      for (const name of ['sourceRevision', 'markviewRoute']) {
        if (name in nextMain.dataset) currentMain.dataset[name] = nextMain.dataset[name];
        else delete currentMain.dataset[name];
      }
      window.markviewAttachCodeCopy();
      window.markviewReviewRefresh?.();
      renderMermaid();
    }
    const currentNav = document.querySelector('[data-markview-nav]');
    const nextNav = next.querySelector('[data-markview-nav]');
    if (currentNav && nextNav) {
      const openDirs = new Set(
        Array.from(currentNav.querySelectorAll('details[open]')).map((el) => el.dataset.markviewDir)
      );
      currentNav.innerHTML = nextNav.innerHTML;
      currentNav.querySelectorAll('details').forEach((el) => {
        el.open = openDirs.has(el.dataset.markviewDir);
      });
    }
    const currentFooter = document.querySelector('footer');
    const nextFooter = next.querySelector('footer');
    if (currentFooter && nextFooter) currentFooter.innerHTML = nextFooter.innerHTML;
    if (next.title) document.title = next.title;
    updateModifiedTimes();
    updateRefreshTime();
    buildOutline();
    window.scrollTo(0, savedY);
    loadingDocument = false;
    await window.markviewVerdict?.refresh();
  }
})();
