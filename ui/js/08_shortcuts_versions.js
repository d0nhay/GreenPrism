  // ---------------- v6.2 Sidebar Toggle, Shortcuts, Detail QoL & Version Picker ----------------
  function toggleSidebar() {
    const hidden = document.body.classList.toggle('sidebar-hidden');
    if (state) state.sidebar_collapsed = hidden;
    if (window.pywebview) window.pywebview.api.set_sidebar_collapsed(hidden);
    if (!hidden) {
      const navTarget = activeNav === 'instance' ? 'library' : activeNav;
      setTimeout(() => moveNavIndicator(navTarget), 60);
    }
  }

  function focusActiveSearch() {
    const map = [
      ['view-browse', 'searchInput'],
      ['view-modpacks', 'mpSearchInput'],
      ['view-instance', 'detailFilterInput'],
      ['view-library', 'libSearchInput'],
      ['view-create', 'verFilterInput'],
    ];
    for (const [vid, inputId] of map) {
      const v = document.getElementById(vid);
      const inp = document.getElementById(inputId);
      if (v && v.classList.contains('active') && inp && inp.offsetParent !== null) {
        inp.focus();
        inp.select();
        return;
      }
    }
  }

  // ---------------- Quick Command Palette (Ctrl+K) ----------------
  let cmdItems = [];
  let cmdActiveIdx = 0;

  function openCommandPalette() {
    const modal = document.getElementById('cmdPaletteModal');
    const inp = document.getElementById('cmdPaletteInput');
    if (!modal || !inp) return;
    inp.value = '';
    cmdActiveIdx = 0;
    modal.classList.add('open');
    renderCommandPalette();
    setTimeout(() => inp.focus(), 20);
  }

  function closeCommandPalette() {
    const modal = document.getElementById('cmdPaletteModal');
    if (modal) modal.classList.remove('open');
  }

  function renderCommandPalette() {
    const listEl = document.getElementById('cmdPaletteList');
    const inp = document.getElementById('cmdPaletteInput');
    if (!listEl || !inp) return;
    const rawQ = (inp.value || '').trim();
    const q = rawQ.toLowerCase();

    const groups = [];
    const flat = [];

    // 1. Сборки пользователя
    const insts = (state && state.instances || []).filter(inst =>
      !q || inst.name.toLowerCase().includes(q) || inst.version.toLowerCase().includes(q) || inst.loader.toLowerCase().includes(q)
    );
    if (insts.length) {
      const items = insts.slice(0, 6).map(inst => {
        const idx = flat.length;
        const isCustom = !isDefaultInstColor(inst.color);
        const col = inst.color || '#1bd96a';
        const icoStyle = isCustom
          ? `color:${col};background:${hexToRgba(col, 0.16)};border-color:${hexToRgba(col, 0.35)};`
          : `color:var(--accent);background:var(--accent-dim);border-color:var(--accent-glow);`;
        const entry = {
          idx,
          title: inst.name,
          sub: `${inst.loader} ${inst.version}${inst.loader !== 'Vanilla' ? ` • ${inst.mods_count} мод.` : ''}`,
          icoHtml: renderInstBadgeContent(inst),
          icoStyle,
          instId: inst.id,
          run: () => { closeCommandPalette(); openInstanceDetail(inst.id); }
        };
        flat.push(entry);
        return entry;
      });
      groups.push({ label: 'Сборки', items });
    }

    // 2. Быстрый поиск в интернете, если пользователь что-то ввёл
    if (rawQ.length >= 2) {
      const searchEntries = [
        {
          title: `Искать «${rawQ}» в модах`,
          sub: 'Перейти в Поиск модов (Modrinth / CurseForge)',
          icoHtml: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2.2"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>`,
          run: () => {
            closeCommandPalette();
            switchView('mods');
            document.getElementById('searchInput').value = rawQ;
            runSearch(true);
          }
        },
        {
          title: `Искать «${rawQ}» в модпаках`,
          sub: 'Перейти в Модпаки (Modrinth .mrpack)',
          icoHtml: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/></svg>`,
          run: () => {
            closeCommandPalette();
            switchView('modpacks');
            document.getElementById('mpSearchInput').value = rawQ;
            runModpackSearch(true);
          }
        },
        {
          title: `Искать «${rawQ}» в ресурсах и шейдерах`,
          sub: 'Ресурспаки, шейдеры и датапаки',
          icoHtml: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M2 12h2M20 12h2"/></svg>`,
          run: () => {
            closeCommandPalette();
            switchView('packs');
            document.getElementById('searchInput').value = rawQ;
            runSearch(true);
          }
        }
      ].map(e => { e.idx = flat.length; flat.push(e); return e; });
      groups.push({ label: 'Поиск контента', items: searchEntries });
    }

    // 3. Разделы и команды
    const navCmds = [
      { title: 'Библиотека', sub: 'Список сборок и запуск', keys: 'библиотека главная library home', ico: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/></svg>`, run: () => { closeCommandPalette(); switchView('library'); } },
      { title: 'Вид библиотеки: Сетка', sub: 'Карточки сборок с обложками', keys: 'сетка grid cards вид карточки', ico: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/></svg>`, run: () => { closeCommandPalette(); switchView('library'); setLibViewMode('grid'); } },
      { title: 'Вид библиотеки: Компактный список', sub: 'Плотный строчный вид сборок', keys: 'список list compact компактный вид', ico: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2" stroke-linecap="round"><line x1="8" y1="6" x2="21" y2="6"/><line x1="8" y1="12" x2="21" y2="12"/><line x1="8" y1="18" x2="21" y2="18"/><line x1="3" y1="6" x2="3.01" y2="6"/><line x1="3" y1="12" x2="3.01" y2="12"/><line x1="3" y1="18" x2="3.01" y2="18"/></svg>`, run: () => { closeCommandPalette(); switchView('library'); setLibViewMode('list'); } },
      { title: 'Создать новую сборку', sub: 'Fabric, Quilt, Forge, NeoForge или Vanilla', keys: 'создать новая сборка create new quilt', ico: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><rect x="3" y="3" width="18" height="18" rx="4"/><path d="M12 8v8M8 12h8"/></svg>`, run: () => { closeCommandPalette(); switchView('create'); } },
      { title: 'Поиск модов', sub: 'Modrinth + CurseForge', keys: 'моды поиск mods modrinth curseforge', ico: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><circle cx="12" cy="12" r="9"/><polygon points="16.24 7.76 14.12 14.12 7.76 16.24 9.88 9.88 16.24 7.76"/></svg>`, run: () => { closeCommandPalette(); switchView('mods'); } },
      { title: 'Модпаки (.mrpack)', sub: 'Готовые сборки в 1 клик', keys: 'модпаки modpacks mrpack', ico: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/></svg>`, run: () => { closeCommandPalette(); switchView('modpacks'); } },
      { title: 'Ресурсы и шейдеры', sub: 'Ресурспаки, шейдеры и датапаки', keys: 'ресурсы шейдеры датапаки packs shaders', ico: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M2 12h2M20 12h2"/></svg>`, run: () => { closeCommandPalette(); switchView('packs'); } },
      { title: 'Студия профилей и 3D-скин', sub: 'Переключение ников и просмотр скина', keys: 'профиль скин ник аккаунт profile skin', ico: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/></svg>`, run: () => { closeCommandPalette(); openProfileModal(); } },
      { title: 'Настройки и темы', sub: 'RAM, Java, 9 тем оформления', keys: 'настройки темы ram java settings themes', ico: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>`, run: () => { closeCommandPalette(); switchView('settings'); } },
      { title: 'Скрыть / показать боковую панель', sub: 'Горячая клавиша Ctrl+B', keys: 'панель меню сайдбар sidebar', ico: `<svg viewBox="0 0 24 24" fill="none" stroke-width="2"><rect x="3" y="4" width="18" height="16" rx="2"/><line x1="9" y1="4" x2="9" y2="20"/></svg>`, run: () => { closeCommandPalette(); toggleSidebar(); } },
    ].filter(c => !q || c.title.toLowerCase().includes(q) || c.sub.toLowerCase().includes(q) || c.keys.includes(q));

    if (navCmds.length) {
      const items = navCmds.map(c => {
        const entry = { idx: flat.length, title: c.title, sub: c.sub, icoHtml: c.ico, run: c.run };
        flat.push(entry);
        return entry;
      });
      groups.push({ label: 'Навигация и команды', items });
    }

    cmdItems = flat;
    if (cmdActiveIdx >= cmdItems.length) cmdActiveIdx = 0;

    if (!cmdItems.length) {
      listEl.innerHTML = `<div class="empty-box" style="padding:24px;border:none;background:transparent;">Ничего не найдено</div>`;
      return;
    }

    listEl.innerHTML = groups.map(g => `
      <div class="cmd-group-label">${esc(g.label)}</div>
      ${g.items.map(it => `
        <div class="cmd-item ${it.idx === cmdActiveIdx ? 'active' : ''}" data-cidx="${it.idx}" onmouseenter="cmdActiveIdx=${it.idx};highlightCmdActive()" onclick="runCmdItem(${it.idx})">
          <div class="cmd-item-left">
            <div class="cmd-item-ico" style="${it.icoStyle || ''}">${it.icoHtml}</div>
            <div style="min-width:0;flex:1;">
              <div class="cmd-item-title">${esc(it.title)}</div>
              <div class="cmd-item-sub">${esc(it.sub)}</div>
            </div>
          </div>
          ${it.instId ? `<button type="button" class="btn btn-primary" style="padding:5px 11px;font-size:11.5px;border-radius:8px;" onclick="event.stopPropagation();closeCommandPalette();launchInst('${esc(it.instId)}')">▶ Играть</button>` : ''}
        </div>
      `).join('')}
    `).join('');
  }

  function highlightCmdActive() {
    document.querySelectorAll('#cmdPaletteList .cmd-item').forEach(el => {
      el.classList.toggle('active', Number(el.dataset.cidx) === cmdActiveIdx);
    });
  }

  function runCmdItem(idx) {
    const it = cmdItems[idx];
    if (it && typeof it.run === 'function') it.run();
  }

  function onCmdKeyDown(e) {
    if (!cmdItems.length) return;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      cmdActiveIdx = (cmdActiveIdx + 1) % cmdItems.length;
      highlightCmdActive();
      const el = document.querySelector(`#cmdPaletteList .cmd-item[data-cidx="${cmdActiveIdx}"]`);
      if (el) el.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      cmdActiveIdx = (cmdActiveIdx - 1 + cmdItems.length) % cmdItems.length;
      highlightCmdActive();
      const el = document.querySelector(`#cmdPaletteList .cmd-item[data-cidx="${cmdActiveIdx}"]`);
      if (el) el.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Enter') {
      e.preventDefault();
      runCmdItem(cmdActiveIdx);
    }
  }

  function closeAllModals() {
    closeCommandPalette();
    closeLightbox();
    closeVersionsModal();
    closeModpackModal();
    closeProjectModal();
    closeEditModal();
    closeConfirm();
    closeProfileModal();
    closeRawZipModal();
    closeSkippedModsModal();
  }

  function closeTopmostModal() {
    if (activeDropdownSelect) {
      closeCustomDropdown();
      return;
    }
    const catPop = document.getElementById('catPopover');
    if (catPop && catPop.classList.contains('open') && typeof closeCategoryPopover === 'function') {
      closeCategoryPopover();
      return;
    }
    const order = [
      ['rescueModal', closeRescueModal],
      ['bgCropModal', closeBgCropModal],
      ['rawZipModal', closeRawZipModal],
      ['skippedModsModal', closeSkippedModsModal],
      ['cmdPaletteModal', closeCommandPalette],
      ['shotLightbox', closeLightbox],
      ['versionsModal', closeVersionsModal],
      ['modpackModal', closeModpackModal],
      ['projectModal', closeProjectModal],
      ['editModal', closeEditModal],
      ['confirmModal', closeConfirm],
      ['profileModal', closeProfileModal],
    ];
    for (const [id, fn] of order) {
      const el = document.getElementById(id);
      if (el && el.classList.contains('open')) {
        fn();
        return;
      }
    }
  }

  let pingSeq = 0;
  async function pingDetailServer(addr) {
    const el = document.getElementById('detailServerPing');
    if (!el || !addr) return;
    const seq = ++pingSeq;
    el.innerHTML = `<span class="srv-dot-wait"></span><span>${esc(addr)} • опрос...</span>`;
    const res = await window.pywebview.api.ping_mc_server(addr);
    if (seq !== pingSeq) return;
    const el2 = document.getElementById('detailServerPing');
    if (!el2) return;
    if (res && res.ok) {
      const safeFav = (typeof res.favicon === 'string' && res.favicon.length <= 150000 && /^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/=\r\n]+$/.test(res.favicon))
        ? res.favicon.replace(/[\r\n]/g, '')
        : '';
      const fav = safeFav ? `<img src="${safeFav}" alt="" />` : '';
      el2.title = `${res.motd || addr}\nВерсия: ${res.version || '?'}\nНажмите для обновления`;
      el2.innerHTML = `${fav}<span class="srv-dot-ok"></span><span>${esc(addr)} • <b>${res.online}/${res.max}</b> • ${res.ping_ms} мс</span>`;
    } else {
      el2.title = `Не удалось опросить сервер (${(res && res.error) || 'офлайн'}). Нажмите, чтобы повторить.`;
      el2.innerHTML = `<span class="srv-dot-off"></span><span>${esc(addr)} • офлайн</span>`;
    }
  }

  async function exportDetailMrpack() {
    showToast('Подготовка экспорта .mrpack...');
    const res = await window.pywebview.api.export_instance_mrpack(detailInstId);
    if (!res || res.cancelled) return;
    if (res.ok) {
      showToast(`Экспортировано: ${res.filename} (${res.size_mb} МБ, модов: ${res.linked_mods + res.bundled_mods})`);
    } else {
      showToast(res.error || 'Ошибка экспорта .mrpack', 'error');
    }
  }

  async function toggleAllDetailItems() {
    const tbtn = document.getElementById('toggleAllBtn');
    const enable = tbtn.dataset.nextEnable === '1';
    tbtn.disabled = true;
    const res = await window.pywebview.api.toggle_all_content(detailInstId, detailTab, enable);
    await loadDetailContent();
    refreshState();
    if (res && res.changed > 0) {
      showToast(enable ? `Включено: ${res.changed}` : `Отключено: ${res.changed}`);
    }
  }

  async function importLocalDetailContent() {
    const res = await window.pywebview.api.import_local_content(detailInstId, detailTab);
    if (!res || res.cancelled) return;
    if (res.ok) {
      await loadDetailContent();
      refreshState();
      showToast(`Добавлено файлов: ${res.copied}`);
    } else {
      showToast(res.error || 'Ошибка добавления файлов', 'error');
    }
  }

  async function copyDetailModsList() {
    if (!detailItemsCache.length) { showToast('Список модов пуст', 'warn'); return; }
    const inst = state.instances.find(i => i.id === detailInstId);
    const header = inst ? `${inst.name} (${inst.loader} ${inst.version}) — ${detailItemsCache.length} модов:
` : '';
    const lines = detailItemsCache.map(m => `${m.enabled ? '[+]' : '[-]'} ${m.display_name}${m.subtitle ? ' (' + m.subtitle + ')' : ''}`);
    try {
      await navigator.clipboard.writeText(header + lines.join('\n'));
      showToast(`Скопирован список из ${detailItemsCache.length} модов`);
    } catch {
      showToast('Не удалось скопировать список', 'warn');
    }
  }

  // ---- Version Picker Modal ----
  let verModalItemIdx = null;
  let verModalInstId = null;
  let verModalItem = null;
  let verModalVersions = [];

  async function openVersionsModal(idx) {
    const item = lastSearchItems[idx];
    const instId = document.getElementById('targetInstanceSelect').value;
    if (!item || !instId) return;
    await openVersionsModalForItem(item, instId, idx);
  }

  async function openVersionsModalForItem(item, instId, idx = null) {
    if (!item || !instId) return;

    verModalItemIdx = idx;
    verModalInstId = instId;
    verModalItem = item;
    verModalVersions = [];

    const inst = state.instances.find(i => i.id === instId);
    document.getElementById('verModalTitle').textContent = item.title;
    document.getElementById('verModalSub').textContent = inst
      ? `${item.source} • Установка в «${inst.name}» (${inst.loader} ${inst.version})`
      : item.source;

    const ic = document.getElementById('verModalIcon');
    if (item.icon_url) { ic.src = item.icon_url; ic.style.display = 'block'; }
    else { ic.style.display = 'none'; }

    document.getElementById('verModalFilter').value = '';
    document.getElementById('verShowAllToggle').checked = false;
    document.getElementById('versionsModal').classList.add('open');
    await reloadVersionsModal();
  }

  function closeVersionsModal() {
    document.getElementById('versionsModal').classList.remove('open');
  }

  async function reloadVersionsModal() {
    if (!verModalItem) return;
    const instId = verModalInstId || document.getElementById('targetInstanceSelect').value;
    const showAll = document.getElementById('verShowAllToggle').checked;
    const body = document.getElementById('verModalBody');
    body.innerHTML = '<div class="skeleton" style="height:62px;"></div><div class="skeleton" style="height:62px;"></div><div class="skeleton" style="height:62px;"></div>';

    const res = await window.pywebview.api.get_project_versions(verModalItem, instId, showAll);
    if (!res.ok) {
      body.innerHTML = `<div class="empty-box" style="color:var(--danger);">${esc(res.error)}</div>`;
      return;
    }
    verModalVersions = res.versions || [];
    renderVersionsModalList();
  }

  function renderVersionsModalList() {
    const body = document.getElementById('verModalBody');
    const q = (document.getElementById('verModalFilter').value || '').trim().toLowerCase();
    const showAll = document.getElementById('verShowAllToggle').checked;

    const filtered = verModalVersions.map((v, i) => ({ ...v, _idx: i })).filter(v => {
      if (!q) return true;
      const hay = `${v.name} ${v.version_number} ${v.filename} ${v.channel} ${(v.game_versions || []).join(' ')} ${(v.loaders || []).join(' ')}`.toLowerCase();
      return hay.includes(q);
    });

    if (!filtered.length) {
      body.innerHTML = showAll
        ? `<div class="empty-box">По фильтру версий не найдено.</div>`
        : `<div class="empty-box">Совместимых версий не найдено. Включите <b>«Показать все версии»</b> выше.</div>`;
      return;
    }

    const chanLabel = { release: 'Release', beta: 'Beta', alpha: 'Alpha' };
    const btnClass = verModalItem && verModalItem.source === 'CurseForge' ? 'btn-cf' : 'btn-primary';

    body.innerHTML = filtered.map(v => {
      const ch = ['release', 'beta', 'alpha'].includes(v.channel) ? v.channel : 'release';
      const mcStr = (v.game_versions || []).slice(0, 4).join(', ');
      const metaParts = [v.filename, v.size_kb ? `${v.size_kb} КБ` : '', v.date, mcStr, v.downloads ? `⬇ ${fmtNum(v.downloads)}` : ''].filter(Boolean);
      return `
      <div class="ver-row-card ${v.compatible ? '' : 'incompat'}">
        <div style="min-width:0;flex:1;">
          <div style="display:flex;align-items:center;gap:7px;flex-wrap:wrap;">
            <span style="font-size:13.5px;font-weight:750;word-break:break-word;">${esc(v.name)}</span>
            <span class="chan-pill chan-${ch}">${chanLabel[ch]}</span>
            ${!v.compatible ? `<span class="compat-warn">Другая версия MC/загрузчик</span>` : ''}
          </div>
          <div style="font-size:11.5px;color:var(--muted);margin-top:4px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(metaParts.join(' • '))}</div>
        </div>
        <button class="btn ${btnClass}" style="padding:8px 13px;font-size:12.5px;min-width:110px;" id="verPickBtn-${v._idx}" onclick="installPickedVersion(${v._idx})">Установить</button>
      </div>`;
    }).join('');
  }

  async function installPickedVersion(vIdx) {
    const vEntry = verModalVersions[vIdx];
    if (!vEntry || !verModalItem) return;
    const instId = verModalInstId || document.getElementById('targetInstanceSelect').value;
    const btn = document.getElementById('verPickBtn-' + vIdx);
    btn.disabled = true;
    btn.textContent = 'Загрузка...';

    const res = await window.pywebview.api.install_specific_version(verModalItem, instId, vEntry);
    if (res.status === 'ok') {
      btn.disabled = true;
      btn.className = 'btn btn-ghost is-installed';
      btn.textContent = '✓ Установлено';

      // Обновляем карточку в основном списке поиска
      if (verModalItemIdx !== null) {
        markItemAsInstalled(verModalItemIdx);
      } else if (typeof detailInstId !== 'undefined' && detailInstId && detailInstId === instId && typeof loadDetailContent === 'function') {
        loadDetailContent();
      }

      const dc = Number(res.deps_count || 0);
      if (dc > 0) {
        const word = (dc % 10 === 1 && dc % 100 !== 11) ? 'зависимость' : ([2,3,4].includes(dc % 10) && ![12,13,14].includes(dc % 100)) ? 'зависимости' : 'зависимостей';
        showToast(`Установлено: ${vEntry.filename} (+${dc} ${word})`);
        // Помечаем уже видимые в списке зависимости как установленные
        const depIds = new Set((res.deps || []).map(d => `${d.source}:${d.id}`));
        lastSearchItems.forEach((m, i) => {
          if (depIds.has(`${m.source}:${m.id}`)) {
            markItemAsInstalled(i);
          }
        });
      } else {
        showToast(`Установлено: ${vEntry.filename}`);
      }
      if (res.manual_deps && res.manual_deps.length) {
        showToast(`Часть зависимостей (${res.manual_deps.length}) на CurseForge запрещена к автозагрузке`, 'warn');
      }
    } else if (res.status === 'manual') {
      btn.disabled = false;
      btn.textContent = 'В браузер';
      showToast('Автор запретил прямую загрузку. Открываю сайт и папку...', 'warn');
      window.pywebview.api.open_url(res.url);
      window.pywebview.api.open_instance_folder(instId, res.subfolder || '');
    } else {
      btn.disabled = false;
      btn.textContent = 'Повторить';
      showToast(res.error || 'Ошибка установки', 'error');
    }
  }


