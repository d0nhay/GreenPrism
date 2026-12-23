  // ---------------- v7.0 Live Download Speed Telemetry ----------------
  window.onDownloadSpeed = function(text) {
    const pill = document.getElementById('dlSpeedPill');
    if (!pill) return;
    if (text && text.trim()) {
      pill.textContent = text;
      pill.classList.add('active');
    } else {
      pill.classList.remove('active');
    }
  };

  // ---------------- v7.0 Full Project Page (Markdown + Gallery + Changelog) ----------------
  let projModalIdx = null;
  let projModalInstId = null;
  let projModalItem = null;
  let projDetailsCache = null;
  let projActiveTab = 'desc';
  let projTranslateMode = 'orig';
  let projTranslateLoading = false;
  let projTranslateSeq = 0;

  // ---------------- Shared DOM-Preserving Translator (RU) ----------------
  function _shouldTranslateStr(s) {
    const t = String(s || '').trim();
    if (t.length < 2) return false;
    if (/^https?:\/\//i.test(t)) return false;
    if (!/[A-Za-z]/.test(t)) return false;
    const letters = (t.match(/[A-Za-z\u0400-\u04FF]/g) || []).length;
    if (letters === 0) return false;
    const cyr = (t.match(/[\u0400-\u04FF]/g) || []).length;
    if (cyr / letters >= 0.35) return false;
    return true;
  }

  function _collectTranslatableTextNodes(root) {
    if (!root) return [];
    const skipTags = new Set(['CODE', 'PRE', 'SCRIPT', 'STYLE', 'SVG', 'NOSCRIPT']);
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
      acceptNode(node) {
        let p = node.parentElement;
        while (p && p !== root) {
          if (skipTags.has(p.tagName) || p.classList.contains('no-translate')) {
            return NodeFilter.FILTER_REJECT;
          }
          p = p.parentElement;
        }
        return _shouldTranslateStr(node.nodeValue) ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_SKIP;
      }
    });
    const out = [];
    let cur;
    while ((cur = walker.nextNode())) out.push(cur);
    return out;
  }

  function _splitOuterWs(str) {
    const m = String(str || '').match(/^(\s*)([\s\S]*?)(\s*)$/);
    return m ? [m[1], m[2], m[3]] : ['', String(str || ''), ''];
  }

  function restoreElementsOriginal(summaryEl, bodyRoot) {
    if (summaryEl && summaryEl.dataset.origText !== undefined) {
      summaryEl.textContent = summaryEl.dataset.origText;
    }
    if (bodyRoot) {
      const walker = document.createTreeWalker(bodyRoot, NodeFilter.SHOW_TEXT);
      let cur;
      while ((cur = walker.nextNode())) {
        if (cur._origText !== undefined) cur.nodeValue = cur._origText;
      }
    }
  }

  async function translateElementsToRu(summaryEl, bodyRoot, sessionCheck) {
    const jobs = [];
    if (summaryEl) {
      if (summaryEl.dataset.origText === undefined) {
        summaryEl.dataset.origText = summaryEl.textContent || '';
      }
      const origSum = summaryEl.dataset.origText;
      if (_shouldTranslateStr(origSum)) {
        if (summaryEl.dataset.ruText !== undefined) {
          summaryEl.textContent = summaryEl.dataset.ruText;
        } else {
          const [lead, core, trail] = _splitOuterWs(origSum);
          jobs.push({ kind: 'summary', el: summaryEl, lead, core, trail });
        }
      }
    }

    const mdBodies = bodyRoot
      ? (bodyRoot.classList && bodyRoot.classList.contains('md-body')
          ? [bodyRoot]
          : Array.from(bodyRoot.querySelectorAll('.md-body')))
      : [];

    for (const mdEl of mdBodies) {
      const nodes = _collectTranslatableTextNodes(mdEl);
      for (const node of nodes) {
        if (node._origText === undefined) node._origText = node.nodeValue;
        if (node._ruText !== undefined) {
          node.nodeValue = node._ruText;
        } else {
          const [lead, core, trail] = _splitOuterWs(node._origText);
          jobs.push({ kind: 'node', node, lead, core, trail });
        }
      }
    }

    if (!jobs.length) {
      return { ok: true, count: 0 };
    }

    if (!window.pywebview || !window.pywebview.api || !window.pywebview.api.translate_texts) {
      return { ok: false, error: 'Переводчик недоступен' };
    }

    // Deduplicate identical strings before sending to backend
    const uniqueTexts = [];
    const textToIdx = new Map();
    const jobIdx = jobs.map(j => {
      if (textToIdx.has(j.core)) return textToIdx.get(j.core);
      const idx = uniqueTexts.length;
      uniqueTexts.push(j.core);
      textToIdx.set(j.core, idx);
      return idx;
    });

    if (summaryEl && jobs.some(j => j.kind === 'summary')) summaryEl.classList.add('is-translating');
    mdBodies.forEach(el => el.classList.add('is-translating'));

    try {
      const res = await window.pywebview.api.translate_texts(uniqueTexts, 'ru');
      if (sessionCheck && !sessionCheck()) {
        return { ok: false, aborted: true };
      }
      if (!res || !res.ok || !Array.isArray(res.translations)) {
        return { ok: false, error: (res && res.error) || 'Не удалось перевести' };
      }
      for (let i = 0; i < jobs.length; i++) {
        const j = jobs[i];
        const tr = res.translations[jobIdx[i]];
        if (typeof tr !== 'string' || !tr) continue;
        const full = j.lead + tr + j.trail;
        if (j.kind === 'summary') {
          j.el.dataset.ruText = full;
          j.el.textContent = full;
        } else {
          j.node._ruText = full;
          j.node.nodeValue = full;
        }
      }
      return { ok: true, count: jobs.length };
    } catch (e) {
      if (sessionCheck && !sessionCheck()) return { ok: false, aborted: true };
      return { ok: false, error: String(e || 'Ошибка перевода') };
    } finally {
      if (summaryEl) summaryEl.classList.remove('is-translating');
      mdBodies.forEach(el => el.classList.remove('is-translating'));
    }
  }

  function _updateProjTranslateBtn() {
    const btn = document.getElementById('projTranslateBtn');
    const lbl = document.getElementById('projTranslateBtnLabel');
    if (!btn || !lbl) return;
    btn.classList.toggle('is-active', projTranslateMode === 'ru' && !projTranslateLoading);
    btn.classList.toggle('is-loading', projTranslateLoading);
    btn.disabled = projTranslateLoading;
    if (projTranslateLoading) {
      lbl.textContent = 'Перевод...';
      btn.title = 'Выполняется перевод описания';
    } else if (projTranslateMode === 'ru') {
      lbl.textContent = 'RU · Оригинал';
      btn.title = 'Показать оригинальный текст';
    } else {
      lbl.textContent = 'Перевести';
      btn.title = 'Перевести описание на русский';
    }
  }

  async function _runProjectTranslation(notifyOnErr = false) {
    if (!projModalItem) return;
    const itemId = projModalItem.id;
    const tab = projActiveTab;
    const seq = ++projTranslateSeq;
    projTranslateLoading = true;
    _updateProjTranslateBtn();

    const summaryEl = document.getElementById('projSummary');
    const bodyRoot = (tab === 'desc' || tab === 'changelog')
      ? document.getElementById('projBodyScroll')
      : null;

    const res = await translateElementsToRu(
      summaryEl,
      bodyRoot,
      () => projModalItem && projModalItem.id === itemId && projActiveTab === tab && projTranslateSeq === seq && projTranslateMode === 'ru'
    );
    if (projTranslateSeq !== seq) return;
    projTranslateLoading = false;
    if (res && res.aborted) {
      _updateProjTranslateBtn();
      return;
    }
    if (!res || !res.ok) {
      projTranslateMode = 'orig';
      if (notifyOnErr) {
        showToast((res && res.error) ? 'Ошибка перевода: ' + res.error : 'Не удалось перевести описание', 'warn');
      }
    }
    _updateProjTranslateBtn();
  }

  async function toggleProjectTranslation() {
    if (projTranslateLoading || !projModalItem) return;
    const summaryEl = document.getElementById('projSummary');
    const bodyRoot = document.getElementById('projBodyScroll');
    if (projTranslateMode === 'ru') {
      projTranslateSeq++;
      projTranslateMode = 'orig';
      restoreElementsOriginal(summaryEl, bodyRoot);
      _updateProjTranslateBtn();
      return;
    }
    projTranslateMode = 'ru';
    _updateProjTranslateBtn();
    await _runProjectTranslation(true);
  }

  function _normalizeHttpUrl(raw) {
    let v = String(raw || '').trim();
    if (!v) return '';
    if (v.startsWith('//')) v = 'https:' + v;
    if (/^https?:\/\//i.test(v)) return v;
    return '';
  }

  function _extractYoutubeWatchUrl(src) {
    const s = String(src || '').trim();
    const m = s.match(/(?:youtube\.com\/embed\/|youtube-nocookie\.com\/embed\/|youtu\.be\/)([a-zA-Z0-9_-]{6,})/);
    return m ? `https://www.youtube.com/watch?v=${m[1]}` : '';
  }

  function sanitizeProjectHtml(rawHtml) {
    if (!rawHtml) return '<p style="color:var(--muted);">Описание отсутствует.</p>';
    const doc = new DOMParser().parseFromString(rawHtml, 'text/html');

    // Превращаем встроенные YouTube-ролики в аккуратную кнопку перехода вместо тихого удаления
    doc.querySelectorAll('iframe').forEach(el => {
      const yt = _extractYoutubeWatchUrl(el.getAttribute('src') || el.getAttribute('data-src') || '');
      if (yt) {
        const a = doc.createElement('a');
        a.className = 'md-yt-card';
        a.setAttribute('data-ext-url', yt);
        a.setAttribute('title', yt);
        a.textContent = '▶ Смотреть видео на YouTube';
        el.replaceWith(a);
      } else {
        el.remove();
      }
    });

    // Разворачиваем <picture> -> оставляем внутренний <img> (или берём srcset из <source>)
    doc.querySelectorAll('picture').forEach(pic => {
      const innerImg = pic.querySelector('img');
      if (innerImg) {
        if (!innerImg.getAttribute('src')) {
          const srcEl = pic.querySelector('source[srcset]');
          if (srcEl) {
            const firstUrl = (srcEl.getAttribute('srcset') || '').split(',')[0].trim().split(/\s+/)[0];
            if (firstUrl) innerImg.setAttribute('src', firstUrl);
          }
        }
        pic.replaceWith(innerImg);
      } else {
        pic.remove();
      }
    });

    // Удаляем все потенциально опасные теги
    doc.querySelectorAll('script, style, object, embed, form, input, button, textarea, select, meta, link, base, svg, source').forEach(el => el.remove());

    const allowedAttrs = new Set(['href', 'src', 'alt', 'title', 'width', 'height', 'align', 'colspan', 'rowspan', 'open', 'class', 'data-ext-url']);

    doc.querySelectorAll('*').forEach(el => {
      const tag = el.tagName.toUpperCase();

      // Поддержка ленивой загрузки картинок (CurseForge / CDN data-src)
      if (tag === 'IMG') {
        const rawSrc = el.getAttribute('src') || el.getAttribute('data-src') || el.getAttribute('data-original') || '';
        const norm = _normalizeHttpUrl(rawSrc);
        if (norm) el.setAttribute('src', norm);
        else el.removeAttribute('src');
      }

      for (const attr of Array.from(el.attributes)) {
        const n = attr.name.toLowerCase();
        const v = (attr.value || '').trim();
        if (n.startsWith('on') || !allowedAttrs.has(n)) {
          el.removeAttribute(attr.name);
          continue;
        }
        if (n === 'class' && v !== 'md-yt-card' && v !== 'md-table-wrap') {
          el.removeAttribute(attr.name);
          continue;
        }
        if (n === 'href' || n === 'src' || n === 'data-ext-url') {
          const norm = _normalizeHttpUrl(v);
          if (norm) el.setAttribute(attr.name, norm);
          else el.removeAttribute(attr.name);
        }
        if (n === 'align' && !['left', 'center', 'right'].includes(v.toLowerCase())) {
          el.removeAttribute(attr.name);
        }
      }

      if (tag === 'A') {
        const href = el.getAttribute('href') || el.getAttribute('data-ext-url');
        el.removeAttribute('href');
        if (href) {
          el.setAttribute('data-ext-url', href);
          if (!el.getAttribute('title')) el.setAttribute('title', href);
        }
      }

      if (tag === 'IMG') {
        const src = el.getAttribute('src');
        if (!src) {
          el.remove();
          return;
        }
        el.setAttribute('loading', 'lazy');
        el.setAttribute('referrerpolicy', 'no-referrer');
        if (!el.closest('a')) {
          el.setAttribute('data-lb-src', src);
          el.setAttribute('data-lb-alt', el.getAttribute('alt') || '');
          el.style.cursor = 'pointer';
        }
      }
    });

    // Оборачиваем широкие таблицы для горизонтального скролла
    doc.querySelectorAll('table').forEach(tbl => {
      if (tbl.parentElement && tbl.parentElement.classList.contains('md-table-wrap')) return;
      const wrap = doc.createElement('div');
      wrap.className = 'md-table-wrap';
      tbl.parentNode.insertBefore(wrap, tbl);
      wrap.appendChild(tbl);
    });

    const out = doc.body.innerHTML.trim();
    return out || '<p style="color:var(--muted);">Описание отсутствует.</p>';
  }

  function renderMarkdownSafe(md) {
    if (!md) return '<p style="color:var(--muted);">Описание отсутствует.</p>';
    let text = String(md).replace(/\r\n?/g, '\n');

    // 1. Сохраняем блоки кода (внутри них Markdown и HTML НЕ рендерятся)
    const codeBlocks = [];
    text = text.replace(/```([a-zA-Z0-9_-]*)\n([\s\S]*?)```/g, (_, _lang, code) => {
      const idx = codeBlocks.length;
      codeBlocks.push(`<pre><code>${esc(code.trim())}</code></pre>`);
      return `\n\n@@CODEBLOCK_${idx}@@\n\n`;
    });

    // 2. Сохраняем инлайн-код `...`
    const inlineCodes = [];
    text = text.replace(/`([^`\n]+)`/g, (_, code) => {
      const idx = inlineCodes.length;
      inlineCodes.push(`<code>${esc(code)}</code>`);
      return `@@INLINECODE_${idx}@@`;
    });

    // 3. Убираем HTML-комментарии <!-- ... -->
    text = text.replace(/<!--[\s\S]*?-->/g, '');

    // 4. Собираем ссылочные определения Markdown: [id]: https://...
    const refMap = {};
    text = text.replace(/^[ \t]{0,3}\[([^\]]+)\]:[ \t]*<?((?:https?:|\/\/)[^\s>]+)>?(?:[ \t]+["'(][^\n]*["')])?[ \t]*$/gm, (_, id, url) => {
      refMap[id.trim().toLowerCase()] = _normalizeHttpUrl(url);
      return '';
    });

    // 5. Превращаем автоссылки <https://...> до извлечения HTML-тегов
    text = text.replace(/<(https?:\/\/[^\s<>]+)>/g, (_, url) => `[${url}](${url})`);

    // 6. Сохраняем сырые HTML-теги (<p align="center">, <img>, <details>, <table>, <iframe> и т.д.)
    const htmlTags = [];
    const stashTag = (tagStr) => {
      const idx = htmlTags.length;
      htmlTags.push(tagStr);
      return `@@HTMLTAG_${idx}@@`;
    };
    text = text.replace(/<\/?[a-zA-Z][a-zA-Z0-9-]*(?:\s+[^<>]*)?\/?>/g, stashTag);

    // 7. Экранируем оставшийся обычный текст
    text = esc(text);

    // 8. Преобразуем ссылки и картинки и сразу прячем HTML в токены, чтобы __bold__ / *italic* не ломали URL
    const urlPart = '((?:https?:|\\/\\/)[^\\s)]*(?:\\([^\\s)]*\\)[^\\s)]*)*)';
    const optTitle = '(?:\\s+(?:&quot;[^&]*&quot;|&#39;[^&]*&#39;))?';

    // Reference linked image: [![alt][imgRef]][linkRef] и [![alt](imgUrl)][linkRef]
    text = text.replace(/\[!\[([^\]]*)\]\[([^\]]*)\]\]\[([^\]]*)\]/g, (m, alt, rImg, rLink) => {
      const iUrl = refMap[(rImg || alt).trim().toLowerCase()];
      const lUrl = refMap[(rLink || alt).trim().toLowerCase()];
      if (!iUrl || !lUrl) return m;
      return stashTag(`<a href="${lUrl}"><img src="${iUrl}" alt="${alt}" /></a>`);
    });
    text = text.replace(new RegExp(`\\[!\\[([^\\]]*)\\]\\(${urlPart}${optTitle}\\)\\]\\[([^\\]]*)\\]`, 'g'), (m, alt, imgUrl, rLink) => {
      const lUrl = refMap[(rLink || alt).trim().toLowerCase()];
      if (!lUrl) return m;
      return stashTag(`<a href="${lUrl}"><img src="${_normalizeHttpUrl(imgUrl)}" alt="${alt}" /></a>`);
    });
    // Inline linked image: [![alt](imgUrl)](linkUrl)
    text = text.replace(new RegExp(`\\[!\\[([^\\]]*)\\]\\(${urlPart}${optTitle}\\)\\]\\(${urlPart}${optTitle}\\)`, 'g'), (_, alt, imgUrl, linkUrl) =>
      stashTag(`<a href="${_normalizeHttpUrl(linkUrl)}"><img src="${_normalizeHttpUrl(imgUrl)}" alt="${alt}" /></a>`)
    );
    // Reference image: ![alt][ref]
    text = text.replace(/!\[([^\]]*)\]\[([^\]]*)\]/g, (m, alt, refId) => {
      const u = refMap[(refId || alt).trim().toLowerCase()];
      return u ? stashTag(`<img src="${u}" alt="${alt}" />`) : m;
    });
    // Inline image: ![alt](url)
    text = text.replace(new RegExp(`!\\[([^\\]]*)\\]\\(${urlPart}${optTitle}\\)`, 'g'), (_, alt, url) =>
      stashTag(`<img src="${_normalizeHttpUrl(url)}" alt="${alt}" />`)
    );
    // Reference link: [text][ref]
    text = text.replace(/\[([^\]]+)\]\[([^\]]*)\]/g, (m, label, refId) => {
      const u = refMap[(refId || label).trim().toLowerCase()];
      return u ? `${stashTag(`<a href="${u}">`)}${label}${stashTag('</a>')}` : m;
    });
    // Inline link: [text](url)
    text = text.replace(new RegExp(`\\[([^\\]]+)\\]\\(${urlPart}${optTitle}\\)`, 'g'), (_, label, url) =>
      `${stashTag(`<a href="${_normalizeHttpUrl(url)}">`)}${label}${stashTag('</a>')}`
    );

    // 9. Таблицы Markdown (| A | B |\n| --- | --- |\n| 1 | 2 |)
    text = text.replace(/^(\|.+\|)\n(\|[ \t:|-]+\|)\n((?:\|.+\|(?:\n|$))+)/gm, (full, hdr, sep, body) => {
      if (!/-{2,}/.test(sep)) return full;
      const splitCells = (row) => row.trim().replace(/^\|/, '').replace(/\|$/, '').split('|').map(c => c.trim());
      const ths = splitCells(hdr).map(c => `<th>${c}</th>`).join('');
      const trs = body.trim().split('\n').map(row =>
        '<tr>' + splitCells(row).map(c => `<td>${c}</td>`).join('') + '</tr>'
      ).join('');
      return `\n\n${stashTag('<table><thead><tr>')}${ths}${stashTag('</tr></thead><tbody>')}${trs}${stashTag('</tbody></table>')}\n\n`;
    });

    // 10. Заголовки, линии, цитаты
    text = text.replace(/^####\s+(.+)$/gm, '<h4>$1</h4>');
    text = text.replace(/^###\s+(.+)$/gm, '<h3>$1</h3>');
    text = text.replace(/^##\s+(.+)$/gm, '<h2>$1</h2>');
    text = text.replace(/^#\s+(.+)$/gm, '<h1>$1</h1>');
    text = text.replace(/^(?:---+|\*\*\*+|___+)$/gm, '<hr />');
    text = text.replace(/^&gt;\s?(.*)$/gm, '<blockquote>$1</blockquote>');

    // 11. Жирный, курсив, зачёркнутый
    text = text.replace(/\*\*([^\n*]+?)\*\*/g, '<strong>$1</strong>');
    text = text.replace(/(^|[\s(>])__([^\n_]+?)__(?=[\s)<.,!?:;]|$)/g, '$1<strong>$2</strong>');
    text = text.replace(/~~([^\n~]+?)~~/g, '<del>$1</del>');
    text = text.replace(/(^|[\s(>])\*([^\n*]+?)\*(?=[\s)<.,!?:;]|$)/g, '$1<em>$2</em>');

    // 12. Маркированные и нумерованные списки
    text = text.replace(/^[ \t]*(?:[-*+])\s+(.+)$/gm, '<li>$1</li>');
    text = text.replace(/(?:<li>[^\n]*<\/li>\n?)+/g, (m) => `<ul>${m}</ul>`);
    text = text.replace(/^[ \t]*\d+\.\s+(.+)$/gm, '<oli>$1</oli>');
    text = text.replace(/(?:<oli>[^\n]*<\/oli>\n?)+/g, (m) => `<ol>${m.replace(/<(\/?)oli>/g, '<$1li>')}</ol>`);

    // 13. Восстанавливаем HTML-теги
    text = text.replace(/@@HTMLTAG_(\d+)@@/g, (_, i) => htmlTags[Number(i)] || '');

    // 14. Разбиваем на абзацы
    const blockStartRe = /^<(h[1-6]|p|div|center|details|summary|table|thead|tbody|tr|ul|ol|li|pre|blockquote|hr|img|a|figure|section)/i;
    text = text.split(/\n{2,}/).map(block => {
      const b = block.trim();
      if (!b) return '';
      if (blockStartRe.test(b) || b.startsWith('@@CODEBLOCK_')) return b;
      return `<p>${b.replace(/\n/g, '<br />')}</p>`;
    }).join('\n');

    // 15. Восстанавливаем инлайн-код и блоки кода
    text = text.replace(/@@INLINECODE_(\d+)@@/g, (_, i) => inlineCodes[Number(i)] || '');
    text = text.replace(/@@CODEBLOCK_(\d+)@@/g, (_, i) => codeBlocks[Number(i)] || '');

    // 16. Финальная строгая очистка через DOMParser
    return sanitizeProjectHtml(text);
  }

  function sanitizeCurseForgeHtml(rawHtml) {
    return sanitizeProjectHtml(rawHtml);
  }

  // Делегированный обработчик кликов по ссылкам и картинкам внутри описаний модов
  window.addEventListener('resize', () => { if (activeDropdownSelect) closeCustomDropdown(); });
  document.addEventListener('error', (e) => {
    const t = e.target;
    if (t && t.tagName === 'IMG' && t.closest('.md-body')) {
      t.style.display = 'none';
    }
  }, true);
  document.addEventListener('click', (e) => {
    if (activeDropdownSelect && !e.target.closest('#gpDropdownPortal') && !e.target.closest('.gp-select-wrap')) {
      closeCustomDropdown();
    }
    const body = e.target.closest('.md-body');
    if (!body) return;
    const link = e.target.closest('a[data-ext-url]');
    if (link) {
      e.preventDefault();
      const url = link.getAttribute('data-ext-url');
      if (url && window.pywebview) window.pywebview.api.open_url(url);
      return;
    }
    const img = e.target.closest('img[data-lb-src]');
    if (img) {
      openRemoteLightbox(img.getAttribute('data-lb-src'), img.getAttribute('data-lb-alt') || '');
    }
  });

  async function openProjectModal(idx) {
    const item = lastSearchItems[idx];
    const instId = document.getElementById('targetInstanceSelect').value;
    if (!item || !instId) return;
    await openProjectModalForItem(item, instId, idx);
  }

  async function openProjectModalForItem(item, instId, idx = null) {
    if (!item || !instId) return;

    projModalIdx = idx;
    projModalInstId = instId;
    projModalItem = item;
    projDetailsCache = null;
    projActiveTab = 'desc';
    projTranslateSeq++;
    projTranslateLoading = false;
    projTranslateMode = (typeof isAutoTranslateEnabled === 'function' && isAutoTranslateEnabled()) ? 'ru' : 'orig';

    const sumEl = document.getElementById('projSummary');
    delete sumEl.dataset.origText;
    delete sumEl.dataset.ruText;
    sumEl.classList.remove('is-translating');
    sumEl.textContent = item.description || '';
    _updateProjTranslateBtn();

    document.getElementById('projTitle').textContent = item.title || '';
    document.getElementById('projIcon').src = item.icon_url || '';
    document.getElementById('projIcon').style.display = item.icon_url ? 'block' : 'none';
    document.getElementById('projHeroBg').style.backgroundImage = item.icon_url ? `url('${item.icon_url}')` : 'none';

    const srcPill = document.getElementById('projSourcePill');
    srcPill.style.display = 'inline-flex';
    srcPill.style.alignItems = 'center';
    srcPill.style.gap = '5px';
    srcPill.innerHTML = `${PLATFORM_ICONS[item.source] || ''}<span>${esc(item.source)}</span>`;
    srcPill.style.background = item.source === 'CurseForge' ? 'rgba(241,100,54,0.2)' : 'var(--accent-dim)';
    srcPill.style.color = item.source === 'CurseForge' ? 'var(--orange)' : 'var(--accent)';

    const ibtn = document.getElementById('projInstallBtn');
    const installed = Boolean(item.installed);
    ibtn.disabled = installed;
    ibtn.className = 'btn ' + (installed ? 'btn-ghost is-installed' : (item.source === 'CurseForge' ? 'btn-cf' : 'btn-primary'));
    ibtn.style.color = '';
    ibtn.textContent = installed ? '✓ Установлено' : 'Установить';

    const initTags = [];
    if (item.downloads) initTags.push(`<span class="tag">⬇ ${fmtNum(item.downloads)}</span>`);
    if (item.author) initTags.push(`<span class="tag">by ${esc(item.author)}</span>`);
    document.getElementById('projMetaTags').innerHTML = initTags.join('');
    document.getElementById('projLinks').innerHTML = '';
    document.getElementById('projBodyScroll').innerHTML = '<div class="skeleton" style="height:140px;margin-bottom:12px;"></div><div class="skeleton" style="height:90px;"></div>';

    document.querySelectorAll('.proj-tab').forEach(t => t.classList.toggle('active', t.dataset.ptab === 'desc'));
    document.getElementById('projectModal').classList.add('open');

    const res = await window.pywebview.api.get_project_details(item, instId);
    if (!projModalItem || projModalItem.id !== item.id) return;

    if (!res.ok) {
      document.getElementById('projBodyScroll').innerHTML = `<div class="empty-box" style="color:var(--danger);">${esc(res.error)}</div>`;
      return;
    }

    projDetailsCache = res;
    if (res.title) document.getElementById('projTitle').textContent = res.title;
    if (res.description) {
      sumEl.dataset.origText = res.description;
      delete sumEl.dataset.ruText;
      sumEl.textContent = res.description;
    }
    if (res.icon_url) {
      document.getElementById('projIcon').src = res.icon_url;
      document.getElementById('projIcon').style.display = 'block';
    }
    if (res.gallery && res.gallery.length) {
      document.getElementById('projHeroBg').style.backgroundImage = `url('${res.gallery[0].url}')`;
    } else if (res.icon_url) {
      document.getElementById('projHeroBg').style.backgroundImage = `url('${res.icon_url}')`;
    }

    const tags = [
      `<span class="tag">⬇ ${fmtNum(res.downloads)}</span>`,
      res.followers ? `<span class="tag">♥ ${fmtNum(res.followers)}</span>` : '',
      res.updated ? `<span class="tag">Обновлён ${esc(res.updated)}</span>` : '',
      res.license ? `<span class="tag">${esc(res.license)}</span>` : '',
      ...(res.categories || []).slice(0, 5).map(c => `<span class="tag">${esc(c)}</span>`),
    ].filter(Boolean);
    document.getElementById('projMetaTags').innerHTML = tags.join('');

    const galTab = document.getElementById('projGalTab');
    galTab.textContent = (res.gallery && res.gallery.length) ? `Галерея (${res.gallery.length})` : 'Галерея';

    const linkBtns = [];
    const lk = res.links || {};
    if (lk.web) linkBtns.push(`<button onclick="window.pywebview.api.open_url('${esc(lk.web)}')">Сайт</button>`);
    if (lk.source) linkBtns.push(`<button onclick="window.pywebview.api.open_url('${esc(lk.source)}')">GitHub</button>`);
    if (lk.wiki) linkBtns.push(`<button onclick="window.pywebview.api.open_url('${esc(lk.wiki)}')">Wiki</button>`);
    if (lk.discord) linkBtns.push(`<button onclick="window.pywebview.api.open_url('${esc(lk.discord)}')">Discord</button>`);
    document.getElementById('projLinks').innerHTML = linkBtns.join('');

    renderProjectTab();
    if (projTranslateMode === 'ru') {
      _runProjectTranslation(false);
    }
  }

  function closeProjectModal() {
    projTranslateSeq++;
    projTranslateLoading = false;
    document.getElementById('projectModal').classList.remove('open');
    projModalItem = null;
    projModalInstId = null;
  }

  function setProjTab(tab) {
    projActiveTab = tab;
    document.querySelectorAll('.proj-tab').forEach(t => t.classList.toggle('active', t.dataset.ptab === tab));
    const sc = document.getElementById('projBodyScroll');
    if (sc) sc.scrollTop = 0;
    renderProjectTab();
    if (projTranslateMode === 'ru' && (tab === 'desc' || tab === 'changelog')) {
      _runProjectTranslation(false);
    }
  }

  function renderProjectTab() {
    const box = document.getElementById('projBodyScroll');
    if (!projDetailsCache) return;
    const d = projDetailsCache;

    if (projActiveTab === 'desc') {
      let galPreview = '';
      if (d.gallery && d.gallery.length) {
        galPreview = `<div class="proj-gallery-strip">` + d.gallery.slice(0, 3).map((g, gi) => `
          <div class="proj-gal-card" onclick="openProjectGalleryLightbox(${gi})">
            <img src="${esc(g.url)}" loading="lazy" alt="" />
            ${g.title ? `<div class="proj-gal-cap">${esc(g.title)}</div>` : ''}
          </div>
        `).join('') + `</div>`;
      }
      const rendered = d.body_format === 'html' ? sanitizeCurseForgeHtml(d.body) : renderMarkdownSafe(d.body);
      box.innerHTML = galPreview + `<div class="md-body">${rendered}</div>`;
    } else if (projActiveTab === 'gallery') {
      if (!d.gallery || !d.gallery.length) {
        box.innerHTML = `<div class="empty-box">У этого проекта нет скриншотов в галерее.</div>`;
        return;
      }
      box.innerHTML = `<div class="proj-gallery-strip">` + d.gallery.map((g, gi) => `
        <div class="proj-gal-card" onclick="openProjectGalleryLightbox(${gi})">
          <img src="${esc(g.url)}" loading="lazy" alt="" />
          <div class="proj-gal-cap">${esc(g.title || g.description || 'Скриншот')}</div>
        </div>
      `).join('') + `</div>`;
    } else if (projActiveTab === 'changelog') {
      if (!d.changelogs || !d.changelogs.length) {
        box.innerHTML = `<div class="empty-box">Список изменений недоступен.</div>`;
        return;
      }
      const chanLabel = { release: 'Release', beta: 'Beta', alpha: 'Alpha' };
      box.innerHTML = d.changelogs.map(c => {
        const ch = ['release', 'beta', 'alpha'].includes(c.channel) ? c.channel : 'release';
        return `
        <div class="changelog-card">
          <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap;margin-bottom:8px;">
            <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">
              <strong style="font-size:14px;">${esc(c.name)}</strong>
              <span class="chan-pill chan-${ch}">${chanLabel[ch]}</span>
              ${(c.game_versions || []).map(v => `<span class="tag">${esc(v)}</span>`).join('')}
            </div>
            <span style="font-size:11.5px;color:var(--muted);">${esc(c.date)}</span>
          </div>
          <div class="md-body" style="font-size:13px;">${c.changelog ? renderMarkdownSafe(c.changelog) : '<span style="color:var(--muted);">Автор не указал описание изменений для этой версии.</span>'}</div>
        </div>`;
      }).join('');
    }
  }

  function openVersionsFromProject() {
    const idx = projModalIdx;
    const it = projModalItem;
    const iid = projModalInstId;
    closeProjectModal();
    if (idx !== null) openVersionsModal(idx);
    else if (it && iid && typeof openVersionsModalForItem === 'function') openVersionsModalForItem(it, iid, null);
  }

  async function installFromProjectModal() {
    if (projModalIdx === null) return;
    const it = lastSearchItems[projModalIdx];
    if (it && it.installed) return;
    const btn = document.getElementById('projInstallBtn');
    btn.disabled = true;
    btn.textContent = 'Загрузка...';
    await installItem(projModalIdx);
    if (it && it.installed) {
      btn.disabled = true;
      btn.className = 'btn btn-ghost is-installed';
      btn.style.color = '';
      btn.textContent = '✓ Установлено';
    } else {
      btn.disabled = false;
      btn.className = 'btn ' + ((it && it.source === 'CurseForge') ? 'btn-cf' : 'btn-primary');
      btn.textContent = 'Установить';
    }
  }

