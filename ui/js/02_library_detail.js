  // ---------------- Hero Card ("Продолжить играть") ----------------
  function renderHero() {
    const box = document.getElementById('heroContainer');
    const list = state.instances || [];
    if (list.length <= 1) { box.innerHTML = ''; return; }

    // Берём последнюю запускавшуюся сборку (или первую)
    const sorted = [...list].sort((a, b) => (b.last_played || '').localeCompare(a.last_played || ''));
    const inst = sorted[0];
    const isCustom = !isDefaultInstColor(inst.color);
    const col = inst.color || '#1bd96a';
    const bgStyle = inst.cover_uri
      ? `background-image:url('${inst.cover_uri}');`
      : (isCustom
          ? `background:radial-gradient(circle at 20% 50%, ${hexToRgba(col, 0.55)}, transparent 65%);`
          : `background:radial-gradient(circle at 20% 50%, var(--accent-glow), transparent 65%);`);
    const badgeStyle = isCustom
      ? `background:${hexToRgba(col, 0.18)};color:${col};border:1px solid ${hexToRgba(col, 0.4)};`
      : `background:var(--accent-dim);color:var(--accent);border:1px solid var(--accent-glow);`;

    box.innerHTML = `
      <div class="hero-card">
        <div class="hero-bg" style="${bgStyle}"></div>
        <div class="hero-overlay"></div>
        <div class="hero-left">
          <div class="inst-badge" style="width:58px;height:58px;${badgeStyle}">${renderInstBadgeContent(inst)}</div>
          <div>
            <div class="hero-kicker">
              <svg viewBox="0 0 24 24" width="12" height="12" fill="currentColor"><polygon points="6 4 20 12 6 20 6 4"/></svg>
              ${inst.last_played ? 'Продолжить играть' : 'Рекомендуемая сборка'}
            </div>
            <div class="hero-title">${esc(inst.name)}</div>
            <div class="hero-sub">
              <span>${esc(inst.loader)} ${esc(inst.version)}</span>
              <span>•</span>
              <span>${fmtPlaytime(inst.playtime_sec)}</span>
              ${inst.loader !== 'Vanilla' ? `<span>• ${inst.mods_count} мод.</span>` : ''}
            </div>
          </div>
        </div>
        <div class="hero-right">
          <button class="btn btn-ghost" onclick="openInstanceDetail('${esc(inst.id)}')">Контент</button>
          <button class="btn btn-primary" style="padding:11px 22px;" onclick="launchInst('${esc(inst.id)}')">
            <svg viewBox="0 0 24 24" fill="currentColor" stroke="none"><polygon points="6 4 20 12 6 20 6 4"/></svg>
            ${inst.is_running ? 'Запущено' : 'Играть'}
          </button>
        </div>
      </div>
    `;
  }

  // ---------------- Library Grid & Compact List ----------------
  let libLoaderFilter = 'all';
  let libViewMode = (function() {
    try {
      return localStorage.getItem('greenprism_lib_view') || 'grid';
    } catch (_e) {
      return 'grid';
    }
  })();

  function setLibLoaderFilter(loader) {
    libLoaderFilter = loader;
    document.querySelectorAll('#libLoaderPills button').forEach(b =>
      b.classList.toggle('active', b.dataset.lf === loader)
    );
    renderInstances();
  }

  function setLibViewMode(mode) {
    libViewMode = mode === 'list' ? 'list' : 'grid';
    try {
      localStorage.setItem('greenprism_lib_view', libViewMode);
    } catch (_e) {}
    syncLibViewPills();
    renderInstances();
  }

  function syncLibViewPills() {
    document.querySelectorAll('#libViewPills button').forEach(b => {
      b.classList.toggle('active', b.dataset.vmode === libViewMode);
    });
  }

  function renderSidebarRecent() {
    const wrap = document.getElementById('sidebarRecentWrap');
    const listEl = document.getElementById('sidebarRecentList');
    if (!wrap || !listEl) return;
    const all = state.instances || [];
    if (!all.length) {
      wrap.style.display = 'none';
      listEl.innerHTML = '';
      return;
    }
    wrap.style.display = 'block';
    const top = [...all]
      .sort((a, b) => (b.last_played || '').localeCompare(a.last_played || ''))
      .slice(0, 4);
    listEl.innerHTML = top.map(inst => {
      const isCustom = !isDefaultInstColor(inst.color);
      const col = inst.color || '#1bd96a';
      const icoStyle = isCustom
        ? `background:${hexToRgba(col, 0.16)};color:${col};`
        : `background:var(--accent-dim);color:var(--accent);`;
      return `
        <div class="sb-recent-item ${inst.is_running ? 'is-running' : ''}" onclick="openInstanceDetail('${esc(inst.id)}')" title="${esc(inst.name)} (${esc(inst.loader)} ${esc(inst.version)})">
          <div class="sb-recent-ico" style="${icoStyle}">${renderInstBadgeContent(inst)}</div>
          <span class="sb-recent-name">${esc(inst.name)}</span>
          <button type="button" class="sb-recent-play" title="${inst.is_running ? 'Запущено' : 'Запустить'}" onclick="event.stopPropagation();launchInst('${esc(inst.id)}')">
            <svg viewBox="0 0 24 24" fill="currentColor" stroke="none"><polygon points="6 4 20 12 6 20 6 4"/></svg>
          </button>
        </div>
      `;
    }).join('');
  }

  function handlePosterImgLoad(img) {
    if (!img || !img.naturalWidth || !img.naturalHeight) return;
    const poster = img.closest('.inst-poster');
    if (!poster) return;
    const isWide = (img.naturalWidth / img.naturalHeight) > 1.35;
    poster.classList.toggle('poster-wide', isWide);
    poster.classList.toggle('poster-square', !isWide);
  }

  function renderInstances() {
    const grid = document.getElementById('instancesGrid');
    const toolbar = document.getElementById('libToolbar');
    const navCount = document.getElementById('navLibCount');
    const count = (state.instances || []).length;
    if (navCount) navCount.textContent = count ? String(count) : '';
    renderSidebarRecent();
    syncLibViewPills();
    if (!count) {
      toolbar.style.display = 'none';
      grid.classList.remove('is-list');
      grid.innerHTML = `<div class="empty-box" style="grid-column:1/-1;">Сборок пока нет. Создайте первую через кнопку «Новая сборка».</div>`;
      return;
    }
    toolbar.style.display = 'flex';
    grid.classList.toggle('is-list', libViewMode === 'list');

    const q = (document.getElementById('libSearchInput').value || '').trim().toLowerCase();
    const filtered = state.instances.filter(inst => {
      if (libLoaderFilter !== 'all' && inst.loader !== libLoaderFilter) return false;
      if (q && !inst.name.toLowerCase().includes(q) && !inst.version.toLowerCase().includes(q)) return false;
      return true;
    });
    if (!filtered.length) {
      grid.innerHTML = `<div class="empty-box" style="grid-column:1/-1;">По фильтру сборок не найдено.</div>`;
      return;
    }
    grid.innerHTML = filtered.map((inst, idx) => {
      const isCustom = !isDefaultInstColor(inst.color);
      const col = inst.color || '#1bd96a';
      const cardAccentVar = isCustom ? `--card-accent:${col};--card-glow:${hexToRgba(col, 0.36)};` : '';
      const badgeStyle = isCustom
        ? `background:${hexToRgba(col, 0.2)};color:${col};border:1px solid ${hexToRgba(col, 0.45)};`
        : `background:var(--accent-dim);color:var(--accent);border:1px solid var(--accent-glow);`;

      if (libViewMode === 'list') {
        return `
        <div class="inst-list-row" style="${cardAccentVar}animation-delay:${Math.min(idx * 25, 200)}ms;">
          <div class="inst-list-left" onclick="openInstanceDetail('${esc(inst.id)}')">
            <div class="inst-list-badge" style="${badgeStyle}">${renderInstBadgeContent(inst)}</div>
            <div class="inst-list-meta">
              <div class="inst-list-title-row">
                <span class="inst-list-title">${esc(inst.name)}</span>
                <span class="tag">${LOADER_ICONS[inst.loader] || ''} ${esc(inst.loader)} ${esc(inst.version)}</span>
                ${inst.loader !== 'Vanilla' ? `<span class="tag">${inst.mods_count} мод.</span>` : ''}
                ${inst.is_running ? `<span class="tag tag-running">● Играет</span>` : (inst.is_installed ? `<span class="tag tag-ready">Готова</span>` : '')}
              </div>
              <div class="inst-list-sub">
                <span>⏱ ${fmtPlaytime(inst.playtime_sec)}</span>
                ${inst.server_address ? `<span>• Сервер: ${esc(inst.server_address)}</span>` : ''}
              </div>
            </div>
          </div>
          <div class="inst-list-actions">
            <button class="btn btn-primary btn-play" onclick="launchInst('${esc(inst.id)}')">
              <svg viewBox="0 0 24 24" fill="currentColor" stroke="none"><polygon points="6 4 20 12 6 20 6 4"/></svg>
              ${inst.is_running ? 'Запущено' : 'Играть'}
            </button>
            <button class="btn btn-ghost btn-icon" title="Открыть сборку (моды, шейдеры, логи)" onclick="openInstanceDetail('${esc(inst.id)}')">
              <svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M12 2L2 7l10 5 10-5-10-5z"/><path d="M2 17l10 5 10-5"/><path d="M2 12l10 5 10-5"/></svg>
            </button>
            <button class="btn btn-ghost btn-icon" title="Папка сборки" onclick="window.pywebview.api.open_instance_folder('${esc(inst.id)}')">
              <svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>
            </button>
            <button class="btn btn-ghost btn-icon btn-danger" title="Удалить" onclick="askDeleteInst('${esc(inst.id)}')">
              <svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/></svg>
            </button>
          </div>
        </div>`;
      }

      const posterImgSrc = inst.cover_uri || inst.icon_uri || '';
      const hasPosterImg = Boolean(posterImgSrc);
      const centerImgSrc = inst.icon_uri || inst.cover_uri || '';
      const posterBg = hasPosterImg
        ? `<img class="inst-poster-media" src="${posterImgSrc}" alt="" onload="handlePosterImgLoad(this)" />
           <div class="inst-poster-center">
             <div class="inst-poster-emblem"><img src="${centerImgSrc}" alt="" /></div>
           </div>`
        : `<div class="inst-poster-art"></div>
           <div class="inst-poster-center">
             <div class="inst-poster-emblem is-svg">${getIconSvg(inst.icon)}</div>
           </div>`;

      return `
      <div class="inst-card ${hasPosterImg ? 'has-cover' : 'no-cover'}" style="${cardAccentVar}animation-delay:${Math.min(idx * 45, 250)}ms;">
        <div class="inst-poster ${hasPosterImg ? 'poster-square' : 'poster-default'}" onclick="openInstanceDetail('${esc(inst.id)}')">
          ${posterBg}
          <div class="inst-poster-scrim"></div>
          <div class="inst-poster-top">
            <span class="inst-poster-loader">${LOADER_ICONS[inst.loader] || ''} ${esc(inst.loader)} ${esc(inst.version)}</span>
            ${inst.is_running
              ? `<span class="inst-poster-status is-running">Играет</span>`
              : (inst.is_installed ? `<span class="inst-poster-status is-ready">Готова</span>` : '')}
          </div>
          <button type="button" class="inst-poster-play ${inst.is_running ? 'is-running' : ''}" onclick="event.stopPropagation();launchInst('${esc(inst.id)}')">
            <svg viewBox="0 0 24 24" fill="currentColor" stroke="none"><polygon points="6 4 20 12 6 20 6 4"/></svg>
            ${inst.is_running ? 'Играет' : 'Играть'}
          </button>
        </div>
        <div class="inst-card-foot">
          <div class="inst-card-info" onclick="openInstanceDetail('${esc(inst.id)}')">
            <div class="inst-name">${esc(inst.name)}</div>
            <div class="inst-card-meta">${inst.loader !== 'Vanilla' ? `${inst.mods_count} мод. · ` : ''}${fmtPlaytime(inst.playtime_sec)}</div>
          </div>
          <div class="inst-card-util">
            <button type="button" class="btn btn-ghost btn-icon" title="Папка сборки" onclick="event.stopPropagation();window.pywebview.api.open_instance_folder('${esc(inst.id)}')">
              <svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>
            </button>
            <button type="button" class="btn btn-ghost btn-icon btn-danger" title="Удалить" onclick="event.stopPropagation();askDeleteInst('${esc(inst.id)}')">
              <svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/></svg>
            </button>
          </div>
        </div>
      </div>`;
    }).join('');
    grid.querySelectorAll('.inst-poster-media').forEach(img => {
      if (img.complete && img.naturalWidth) handlePosterImgLoad(img);
    });
  }

  // ---------------- Fullscreen Instance Detail View ----------------
  async function openInstanceDetail(instId, _fromHistory = false) {
    detailInstId = instId;
    detailUpdatesMap = {};
    const inst = state.instances.find(i => i.id === instId);
    if (!inst) return;

    const isVanilla = inst.loader === 'Vanilla';
    document.querySelector('#detailTabs [data-dtab="mod"]').style.display = isVanilla ? 'none' : 'inline-block';
    detailTab = isVanilla ? 'resourcepack' : 'mod';
    document.getElementById('detailFilterInput').value = '';

    renderDetailHeader();
    switchView('instance', null, null, _fromHistory);
    const isCustom = !isDefaultInstColor(inst.color);
    setAmbient(isCustom ? inst.color : null);
    await setDetailTab(detailTab);
  }

  function renderDetailHeader() {
    const inst = state.instances.find(i => i.id === detailInstId);
    if (!inst) return;
    const isCustom = !isDefaultInstColor(inst.color);
    const col = inst.color || '#1bd96a';
    document.getElementById('detailName').textContent = inst.name;
    const iconEl = document.getElementById('detailIcon');
    iconEl.innerHTML = renderInstBadgeContent(inst);
    if (isCustom) {
      iconEl.style.background = hexToRgba(col, 0.2);
      iconEl.style.color = col;
      iconEl.style.border = `1px solid ${hexToRgba(col, 0.45)}`;
    } else {
      iconEl.style.background = 'var(--accent-dim)';
      iconEl.style.color = 'var(--accent)';
      iconEl.style.border = '1px solid var(--accent-glow)';
    }

    const bgEl = document.getElementById('detailBannerBg');
    if (inst.cover_uri) {
      bgEl.style.backgroundImage = `url('${inst.cover_uri}')`;
      document.getElementById('clearCoverBtn').style.display = 'inline-flex';
    } else {
      bgEl.style.backgroundImage = isCustom
        ? `radial-gradient(circle at 18% 50%, ${hexToRgba(col, 0.65)}, transparent 65%)`
        : `radial-gradient(circle at 18% 50%, var(--accent-glow), transparent 65%)`;
      document.getElementById('clearCoverBtn').style.display = 'none';
    }

    document.getElementById('detailTags').innerHTML = `
      <span class="tag">${LOADER_ICONS[inst.loader] || ''} ${esc(inst.loader)} ${esc(inst.version)}</span>
      ${inst.loader !== 'Vanilla' ? `<span class="tag">${inst.mods_count} мод.</span>` : ''}
      <span class="tag">⏱ ${fmtPlaytime(inst.playtime_sec)}</span>
      ${inst.server_address ? `<span class="server-status-pill" id="detailServerPing" title="Обновить статус сервера" onclick="pingDetailServer('${esc(inst.server_address)}')"><span class="srv-dot-wait"></span><span>${esc(inst.server_address)} • опрос...</span></span>` : ''}
      ${inst.is_running ? `<span class="tag tag-running">● Запущено</span>` : (inst.is_installed ? `<span class="tag tag-ready">Готова к запуску</span>` : '')}
    `;
    if (inst.server_address) pingDetailServer(inst.server_address);
  }

  function refreshUpdateButtonsUI() {
    const isModTab = detailTab === 'mod';
    const isContentTab = ['mod', 'resourcepack', 'shader', 'datapack'].includes(detailTab);

    document.getElementById('checkUpdatesBtn').style.display = isModTab ? 'inline-flex' : 'none';
    document.getElementById('copyModsListBtn').style.display = isModTab ? 'inline-flex' : 'none';
    document.getElementById('importLocalBtn').style.display = isContentTab ? 'inline-flex' : 'none';
    document.getElementById('toggleAllBtn').style.display = isContentTab ? 'inline-flex' : 'none';
    document.getElementById('detailCountPill').style.display = isContentTab ? 'inline-flex' : 'none';

    const updAllBtn = document.getElementById('updateAllModsBtn');
    const cnt = Object.keys(detailUpdatesMap || {}).length;
    if (isModTab && cnt > 0) {
      updAllBtn.style.display = 'inline-flex';
      updAllBtn.textContent = `Обновить всё (${cnt})`;
    } else {
      updAllBtn.style.display = 'none';
    }
  }

  function updateDetailCountAndToggleBtn() {
    const filesOnly = (detailItemsCache || []).filter(m => !m.is_dir);
    const enabledCount = filesOnly.filter(m => m.enabled).length;
    const pill = document.getElementById('detailCountPill');
    const tbtn = document.getElementById('toggleAllBtn');
    if (pill) pill.textContent = `${enabledCount} / ${filesOnly.length} вкл.`;
    if (tbtn) {
      const anyEnabled = enabledCount > 0;
      tbtn.dataset.nextEnable = anyEnabled ? '0' : '1';
      tbtn.textContent = anyEnabled ? 'Выкл. все' : 'Вкл. все';
      tbtn.disabled = filesOnly.length === 0;
    }
  }

  let detailTabSeq = 0;

  async function setDetailTab(tab) {
    detailTab = tab;
    detailTabSeq += 1;
    document.querySelectorAll('#detailTabs .detail-tab').forEach(b => b.classList.toggle('active', b.dataset.dtab === tab));

    const filterEl = document.getElementById('detailFilterInput');
    const addBtn = document.getElementById('detailAddBtn');
    refreshUpdateButtonsUI();

    if (tab === 'logs') {
      filterEl.style.display = 'none';
      addBtn.textContent = 'Скопировать лог';
      await loadDetailLogs();
    } else if (tab === 'worlds') {
      filterEl.style.display = 'none';
      addBtn.textContent = 'Папка бэкапов';
      await loadDetailWorlds();
    } else if (tab === 'screenshots') {
      filterEl.style.display = 'none';
      addBtn.textContent = 'Папка скриншотов';
      await loadDetailScreenshots();
    } else {
      filterEl.style.display = 'block';
      const labels = { mod: '+ Найти моды', resourcepack: '+ Ресурспаки', shader: '+ Шейдеры', datapack: '+ Датапаки' };
      addBtn.textContent = labels[tab] || '+ Добавить';
      await loadDetailContent();
    }
  }

  async function loadDetailContent() {
    const mySeq = ++detailTabSeq;
    const myInst = detailInstId;
    const myTab = detailTab;
    const area = document.getElementById('detailContentArea');
    area.innerHTML = '<div class="skeleton" style="height:64px;"></div><div class="skeleton" style="height:64px;"></div>';
    try {
      const items = await window.pywebview.api.get_instance_content(myInst, myTab);
      if (mySeq !== detailTabSeq || detailInstId !== myInst || detailTab !== myTab) return;
      detailItemsCache = items || [];
      renderDetailContent();

      if (detailItemsCache.some(m => m && m.enriched === false) && window.pywebview.api.enrich_instance_content) {
        window.pywebview.api.enrich_instance_content(myInst, myTab).then(res => {
          if (mySeq !== detailTabSeq || detailInstId !== myInst || detailTab !== myTab) return;
          if (res && res.ok && res.changed && Array.isArray(res.items)) {
            detailItemsCache = res.items;
            renderDetailContent();
          }
        }).catch(() => {});
      }
    } catch (e) {
      if (mySeq !== detailTabSeq) return;
      area.innerHTML = `<div class="empty-box" style="color:var(--danger);">Ошибка загрузки: ${esc(e)}</div>`;
    }
  }

  function renderDetailContent() {
    updateDetailCountAndToggleBtn();
    const area = document.getElementById('detailContentArea');
    const q = (document.getElementById('detailFilterInput').value || '').trim().toLowerCase();
    const list = detailItemsCache.map((m, idx) => ({ ...m, _idx: idx })).filter(m => {
      if (!q) return true;
      return [m.display_name, m.raw_name, m.author, m.clean_filename, m.version]
        .some(s => String(s || '').toLowerCase().includes(q));
    });

    if (!list.length) {
      const emptyTexts = {
        mod: 'Моды не установлены.',
        resourcepack: 'Ресурспаки не установлены.',
        shader: 'Шейдеры не установлены (для Fabric требуется мод Iris).',
        datapack: 'Датапаки не установлены.',
      };
      area.innerHTML = `<div class="empty-box">${q ? 'По фильтру ничего не найдено.' : emptyTexts[detailTab]}</div>`;
      return;
    }

    const rowsHtml = list.map(m => {
      const upd = (detailTab === 'mod' && m.enabled) ? detailUpdatesMap[m.filename] : null;
      const authorLine = m.author
        ? `<div class="ct-author">
             ${m.author_avatar ? `<img class="ct-author-avatar" src="${esc(m.author_avatar)}" alt="" loading="lazy" onerror="this.remove()" />` : ''}
             <span>${esc(m.author)}</span>
           </div>`
        : (m.subtitle ? `<div class="ct-author"><span>${esc(m.subtitle)}</span></div>` : '');

      const verTop = m.version
        ? esc(m.version)
        : (m.is_dir ? 'Папка' : `${m.size_kb} КБ`);
      const fileLabel = m.clean_filename || m.filename;

      return `
      <div class="content-table-row ${m.enabled ? '' : 'disabled'}">
        <div class="ct-col-proj">
          ${m.icon
            ? `<img class="ct-icon" src="${esc(m.icon)}" loading="lazy" alt="" />`
            : `<div class="ct-icon">${FALLBACK_CONTENT_ICONS[detailTab] || FALLBACK_CONTENT_ICONS.mod}</div>`}
          <div class="ct-proj-meta">
            <div class="ct-title-wrap">
              <button type="button" class="installed-mod-link" title="Открыть страницу проекта" onclick="openDetailItemLink(${m._idx}, this)">
                <span>${esc(m.display_name)}</span>
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="9 18 15 12 9 6"/></svg>
              </button>
              ${!m.enabled ? `<span class="ct-off-pill">Выкл.</span>` : ''}
            </div>
            ${authorLine}
          </div>
        </div>
        <div class="ct-col-ver">
          <div class="ct-ver-num">
            <span>${verTop}</span>
            ${upd ? `<span class="update-pill">↑ ${esc(upd.new_version)}</span>` : ''}
          </div>
          <div class="ct-ver-file" title="${esc(fileLabel)}">${esc(fileLabel)}</div>
        </div>
        <div class="ct-col-act">
          ${upd ? `<button class="btn btn-cf" style="padding:6px 10px;font-size:11.5px;" onclick="applySingleModUpdate('${esc(m.filename)}')">Обновить</button>` : ''}
          ${!m.is_dir ? `
          <label class="switch">
            <input type="checkbox" ${m.enabled ? 'checked' : ''} onchange="toggleDetailItem(${m._idx})">
            <span class="slider"></span>
          </label>` : ''}
          <button class="btn btn-ghost btn-icon btn-danger" style="width:32px;height:32px;" title="Удалить" onclick="deleteDetailItem(${m._idx})">✕</button>
        </div>
      </div>`;
    }).join('');

    area.innerHTML = `
      <div class="content-table">
        <div class="content-table-head">
          <span>Проект</span>
          <span>Версия</span>
          <span aria-hidden="true"></span>
        </div>
        ${rowsHtml}
      </div>`;
  }

  async function openDetailItemLink(idx, btnEl) {
    const item = detailItemsCache[idx];
    if (!item || !window.pywebview || !window.pywebview.api) return;
    if (item.project_id && typeof openProjectModalForItem === 'function') {
      const route = detailTab === 'mod' ? 'mod' : detailTab;
      await openProjectModalForItem({
        id: item.project_id,
        source: item.source || 'Modrinth',
        content_type: route,
        title: item.display_name || item.raw_name || '',
        description: '',
        icon_url: item.icon || '',
        author: item.author || '',
        downloads: 0,
        web_url: item.slug ? `https://modrinth.com/${route}/${item.slug}` : '',
        installed: true
      }, detailInstId, null);
      return;
    }
    if (!window.pywebview.api.resolve_installed_project) return;
    if (btnEl && btnEl.classList.contains('is-loading')) return;
    if (btnEl) btnEl.classList.add('is-loading');
    try {
      const res = await window.pywebview.api.resolve_installed_project(
        detailInstId,
        detailTab,
        item.filename,
        item.display_name || item.raw_name || ''
      );
      if (res && res.ok && res.item && typeof openProjectModalForItem === 'function') {
        const projItem = { ...res.item };
        if (!projItem.title) projItem.title = item.display_name || item.raw_name || '';
        if (!projItem.icon_url && item.icon) projItem.icon_url = item.icon;
        await openProjectModalForItem(projItem, detailInstId, null);
      } else if (res && res.fallback_url) {
        showToast('Не найден в каталоге — открываю сайт', 'warn');
        window.pywebview.api.open_url(res.fallback_url);
      } else {
        showToast((res && res.error) || 'Страница проекта не найдена', 'warn');
      }
    } catch (_e) {
      showToast('Не удалось открыть страницу проекта', 'warn');
    } finally {
      if (btnEl) btnEl.classList.remove('is-loading');
    }
  }

  async function checkDetailModUpdates() {
    const btn = document.getElementById('checkUpdatesBtn');
    btn.disabled = true;
    btn.textContent = 'Проверка...';
    const res = await window.pywebview.api.check_mod_updates(detailInstId);
    btn.disabled = false;
    btn.textContent = 'Обновления';
    if (!res.ok) { showToast(res.error || 'Ошибка проверки', 'error'); return; }
    detailUpdatesMap = res.updates || {};
    const cnt = Object.keys(detailUpdatesMap).length;
    refreshUpdateButtonsUI();
    renderDetailContent();
    if (cnt > 0) showToast(`Найдено обновлений: ${cnt}`, 'warn');
    else showToast(`Проверено модов: ${res.checked} — обновлений нет`);
  }

  async function applySingleModUpdate(filename) {
    const upd = detailUpdatesMap[filename];
    if (!upd) return;
    const res = await window.pywebview.api.apply_mod_updates(detailInstId, [upd]);
    if (res.ok && res.updated > 0) {
      delete detailUpdatesMap[filename];
      refreshUpdateButtonsUI();
      await loadDetailContent();
      showToast(`Обновлено до ${upd.new_version}`);
    } else {
      showToast((res.errors && res.errors[0]) || 'Не удалось обновить мод', 'error');
    }
  }

  async function applyAllDetailModUpdates() {
    const list = Object.values(detailUpdatesMap || {});
    if (!list.length) return;
    const btn = document.getElementById('updateAllModsBtn');
    btn.disabled = true;
    btn.textContent = 'Обновление...';
    const res = await window.pywebview.api.apply_mod_updates(detailInstId, list);
    btn.disabled = false;
    detailUpdatesMap = {};
    refreshUpdateButtonsUI();
    await loadDetailContent();
    showToast(`Обновлено модов: ${res.updated}`);
  }

  async function loadDetailWorlds() {
    const mySeq = ++detailTabSeq;
    const myInst = detailInstId;
    const area = document.getElementById('detailContentArea');
    area.innerHTML = '<div class="skeleton" style="height:68px;"></div>';
    try {
      const worlds = await window.pywebview.api.get_instance_worlds(myInst);
      if (mySeq !== detailTabSeq || detailInstId !== myInst || detailTab !== 'worlds') return;
      detailWorldsCache = worlds || [];
    } catch (e) {
      if (mySeq !== detailTabSeq) return;
      area.innerHTML = `<div class="empty-box" style="color:var(--danger);">Ошибка загрузки миров: ${esc(e)}</div>`;
      return;
    }
    if (!detailWorldsCache.length) {
      area.innerHTML = `<div class="empty-box">В этой сборке ещё нет одиночных миров (папка saves пуста).</div>`;
      return;
    }
    area.innerHTML = detailWorldsCache.map((w, i) => `
      <div class="installed-mod-row">
        ${w.icon
          ? `<img class="world-icon" src="${w.icon}" alt="" />`
          : `<div class="world-icon">${ICONS.grass}</div>`}
        <div style="min-width:0;flex:1;">
          <div style="font-size:14.5px;font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(w.folder)}</div>
          <div style="font-size:12px;color:var(--muted);">${w.size_mb} МБ • Изменён ${esc(w.modified)}</div>
        </div>
        <button class="btn btn-primary" style="padding:8px 13px;font-size:12.5px;" id="bkpBtn-${i}" onclick="backupDetailWorld(${i})">Бэкап (.zip)</button>
        <button class="btn btn-ghost btn-icon" title="Открыть папку мира" onclick="window.pywebview.api.open_instance_folder('${esc(detailInstId)}', 'saves/${esc(w.folder)}')">
          <svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>
        </button>
      </div>
    `).join('');
  }

  async function backupDetailWorld(idx) {
    const w = detailWorldsCache[idx];
    if (!w) return;
    const btn = document.getElementById('bkpBtn-' + idx);
    btn.disabled = true;
    btn.textContent = 'Архивация...';
    const res = await window.pywebview.api.backup_world(detailInstId, w.folder);
    btn.disabled = false;
    btn.textContent = 'Бэкап (.zip)';
    if (res.ok) showToast(`Бэкап сохранён: ${res.filename} (${res.size_mb} МБ)`);
    else showToast(res.error || 'Ошибка бэкапа', 'error');
  }

  let shotsOffset = 0;
  let shotsHasMore = false;
  let shotsLoading = false;

  async function forceRefreshVersions() {
    showToast('Обновляю список версий Mojang / Fabric / Forge...');
    await window.pywebview.api.refresh_versions_now();
  }

  function renderShotsGrid() {
    const area = document.getElementById('detailContentArea');
    if (!detailShotsCache.length) {
      area.innerHTML = `<div class="empty-box">Скриншотов нет. Снимки из игры (F2) появятся здесь.</div>`;
      return;
    }
    let html = `<div class="shots-grid">` + detailShotsCache.map((s, i) => `
      <div class="shot-card" onclick="openLightbox(${i})">
        <div class="shot-thumb-wrap">
          <img class="shot-img" src="${s.uri}" loading="lazy" alt="" />
          <button type="button" class="shot-card-copy-btn" title="Скопировать скриншот в буфер" onclick="event.stopPropagation(); copyScreenshotByFilename('${esc(s.filename)}')">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>
            <span>Скопировать</span>
          </button>
        </div>
        <div class="shot-meta">
          <span class="shot-name" title="${esc(s.filename)}">${esc(s.filename)}</span>
          <span>${esc(s.date.split(' ')[0])}</span>
        </div>
      </div>
    `).join('') + `</div>`;
    if (shotsHasMore) {
      html += `<div class="load-more-wrap"><button class="btn btn-ghost" onclick="loadDetailScreenshots(false)">Показать ещё скриншоты</button></div>`;
    }
    area.innerHTML = html;
  }

  async function loadDetailScreenshots(reset = true) {
    if (!reset && shotsLoading) return;
    const mySeq = reset ? ++detailTabSeq : detailTabSeq;
    const myInst = detailInstId;
    const area = document.getElementById('detailContentArea');
    if (reset) {
      shotsOffset = 0;
      shotsHasMore = false;
      detailShotsCache = [];
      area.innerHTML = '<div class="skeleton" style="height:120px;"></div>';
    }
    shotsLoading = true;
    try {
      const res = await window.pywebview.api.get_instance_screenshots(myInst, shotsOffset, 24);
      if (mySeq !== detailTabSeq || detailInstId !== myInst || detailTab !== 'screenshots') return;
      const items = (res && res.items) ? res.items : [];
      detailShotsCache = detailShotsCache.concat(items);
      shotsOffset = (res && res.next_offset) ? res.next_offset : detailShotsCache.length;
      shotsHasMore = Boolean(res && res.has_more);
      renderShotsGrid();
    } catch (e) {
      if (mySeq !== detailTabSeq) return;
      if (reset) area.innerHTML = `<div class="empty-box" style="color:var(--danger);">Ошибка загрузки скриншотов: ${esc(e)}</div>`;
      else showToast('Ошибка загрузки скриншотов', 'error');
    } finally {
      shotsLoading = false;
    }
  }

  let lbGalleryList = [];
  let lbGalleryIdx = 0;

  function renderLightboxCurrent() {
    const cur = lbGalleryList[lbGalleryIdx];
    if (!cur) return;
    document.getElementById('lightboxImg').src = cur.url;
    document.getElementById('lightboxCaption').textContent = cur.caption || 'Скриншот';
    const hasMany = lbGalleryList.length > 1;
    document.getElementById('lbPrevBtn').classList.toggle('hidden', !hasMany);
    document.getElementById('lbNextBtn').classList.toggle('hidden', !hasMany);
    const cntEl = document.getElementById('lightboxCounter');
    if (hasMany) {
      cntEl.style.display = 'inline';
      cntEl.textContent = `${lbGalleryIdx + 1} / ${lbGalleryList.length}`;
    } else {
      cntEl.style.display = 'none';
    }
    const isLocal = Boolean(cur.localShot);
    currentLightboxShot = isLocal ? cur.localShot : null;
    document.querySelectorAll('#shotLightbox .local-shot-only').forEach(b => b.style.display = isLocal ? 'inline-flex' : 'none');
  }

  function stepLightbox(delta) {
    if (lbGalleryList.length <= 1) return;
    lbGalleryIdx = (lbGalleryIdx + delta + lbGalleryList.length) % lbGalleryList.length;
    renderLightboxCurrent();
  }

  function openLightbox(idx) {
    if (!detailShotsCache || !detailShotsCache[idx]) return;
    lbGalleryList = detailShotsCache.map(s => ({
      url: s.uri,
      caption: `${s.filename} • ${s.date} (${s.size_kb} КБ)`,
      localShot: s,
    }));
    lbGalleryIdx = idx;
    renderLightboxCurrent();
    document.getElementById('shotLightbox').classList.add('open');
  }

  function openRemoteLightbox(url, caption) {
    lbGalleryList = [{ url, caption: caption || 'Скриншот', localShot: null }];
    lbGalleryIdx = 0;
    renderLightboxCurrent();
    document.getElementById('shotLightbox').classList.add('open');
  }

  function openProjectGalleryLightbox(gIdx) {
    if (!projDetailsCache || !projDetailsCache.gallery || !projDetailsCache.gallery.length) return;
    const d = projDetailsCache;
    lbGalleryList = d.gallery.map(g => ({
      url: g.raw_url || g.url,
      caption: g.title || g.description || d.title,
      localShot: null,
    }));
    lbGalleryIdx = Math.max(0, Math.min(gIdx, lbGalleryList.length - 1));
    renderLightboxCurrent();
    document.getElementById('shotLightbox').classList.add('open');
  }

  function closeLightbox() {
    currentLightboxShot = null;
    document.getElementById('shotLightbox').classList.remove('open');
  }
  function openShotsFolder() {
    window.pywebview.api.open_instance_folder(detailInstId, 'screenshots');
  }
  async function deleteCurrentLightboxShot() {
    if (!currentLightboxShot) return;
    const fn = currentLightboxShot.filename;
    closeLightbox();
    await window.pywebview.api.delete_screenshot(detailInstId, fn);
    showToast('Скриншот удалён');
    await loadDetailScreenshots();
  }

  async function copyScreenshotByFilename(fn) {
    if (!detailInstId || !fn) return;
    try {
      if (window.pywebview && window.pywebview.api && window.pywebview.api.copy_screenshot_to_clipboard) {
        const res = await window.pywebview.api.copy_screenshot_to_clipboard(detailInstId, fn);
        if (res && res.ok) {
          showToast('Скриншот скопирован в буфер');
          return true;
        }
      }
    } catch (_e) {}
    try {
      const shot = (detailShotsCache || []).find(s => s.filename === fn);
      if (shot && shot.uri) {
        const resp = await fetch(shot.uri);
        const blob = await resp.blob();
        if (window.ClipboardItem && navigator.clipboard && navigator.clipboard.write) {
          await navigator.clipboard.write([new ClipboardItem({ [blob.type || 'image/png']: blob })]);
          showToast('Скриншот скопирован в буфер');
          return true;
        }
      }
    } catch (_e) {}
    showToast('Не удалось скопировать скриншот', 'warn');
    return false;
  }

  async function copyCurrentLightboxShot() {
    const cur = lbGalleryList[lbGalleryIdx];
    if (!cur) return;
    if (cur.localShot && cur.localShot.filename) {
      await copyScreenshotByFilename(cur.localShot.filename);
      return;
    }
    try {
      const resp = await fetch(cur.url);
      const blob = await resp.blob();
      if (window.ClipboardItem && navigator.clipboard && navigator.clipboard.write) {
        await navigator.clipboard.write([new ClipboardItem({ [blob.type || 'image/png']: blob })]);
        showToast('Изображение скопировано в буфер');
        return true;
      }
    } catch (_e) {}
    showToast('Не удалось скопировать изображение', 'warn');
    return false;
  }

  function formatLogLine(line) {
    let cls = 'log-line';
    if (/ERROR|Exception|FATAL|Caused by/i.test(line)) cls += ' log-err';
    else if (/WARN/i.test(line)) cls += ' log-warn';
    else if (line.startsWith('[GreenPrism]')) cls += ' log-sys';
    return `<div class="${cls}">${esc(line)}</div>`;
  }

  async function loadDetailLogs() {
    const mySeq = ++detailTabSeq;
    const myInst = detailInstId;
    pendingLogLines = [];
    const logs = await window.pywebview.api.get_instance_logs(myInst);
    if (mySeq !== detailTabSeq || detailInstId !== myInst || detailTab !== 'logs') return;
    detailLogsCache = (logs || []).slice(-MAX_LIVE_LOG_LINES);
    const findings = detailLogsCache.length ? await window.pywebview.api.analyze_instance_logs(myInst) : [];
    if (mySeq !== detailTabSeq || detailInstId !== myInst || detailTab !== 'logs') return;
    const area = document.getElementById('detailContentArea');

    let diagHtml = '';
    if (findings && findings.length) {
      diagHtml = `<div class="crash-doctor-wrap">` + findings.map(f => {
        let actBtn = '';
        if (f.action === 'settings') actBtn = `<button class="btn btn-primary" style="padding:7px 12px;font-size:12px;flex-shrink:0;" onclick="switchView('settings')">${esc(f.action_label)}</button>`;
        else if (f.action === 'mods') actBtn = `<button class="btn btn-primary" style="padding:7px 12px;font-size:12px;flex-shrink:0;" onclick="setDetailTab('mod')">${esc(f.action_label)}</button>`;
        else if (f.action === 'folder') actBtn = `<button class="btn btn-ghost" style="padding:7px 12px;font-size:12px;flex-shrink:0;" onclick="openFolderFromDetail()">${esc(f.action_label)}</button>`;
        return `
        <div class="crash-card ${f.severity === 'warn' ? 'warn' : ''}">
          <div>
            <div class="crash-card-title">Диагностика: ${esc(f.title)}</div>
            <div class="crash-card-desc">${esc(f.detail)}</div>
          </div>
          ${actBtn}
        </div>`;
      }).join('') + `</div>`;
    }

    const body = detailLogsCache.length
      ? detailLogsCache.map(formatLogLine).join('')
      : `<div style="color:var(--muted);">Логи появятся здесь в реальном времени после запуска этой сборки.</div>`;
    area.innerHTML = diagHtml + `<div class="log-box" id="liveLogBox">${body}</div>`;
    const box = document.getElementById('liveLogBox');
    box.scrollTop = box.scrollHeight;
  }

  async function toggleDetailItem(idx) {
    const item = detailItemsCache[idx];
    if (!item) return;
    await window.pywebview.api.toggle_content_item(detailInstId, detailTab, item.filename);
    await loadDetailContent();
    refreshState();
  }

  async function deleteDetailItem(idx) {
    const item = detailItemsCache[idx];
    if (!item) return;
    await window.pywebview.api.delete_content_item(detailInstId, detailTab, item.filename);
    await loadDetailContent();
    refreshState();
  }

  function playFromDetail() { launchInst(detailInstId); }
  function repairDetailInstance() { showToast('Перепроверка файлов сборки...'); launchInst(detailInstId, true); }
  function openFolderFromDetail() { window.pywebview.api.open_instance_folder(detailInstId); }
  function openEditFromDetail() { openEditModal(detailInstId); }

  async function pickCoverForDetail() {
    const res = await window.pywebview.api.choose_instance_cover(detailInstId);
    if (res && res.ok) {
      state = res.state;
      renderAll();
      showToast('Обложка обновлена');
    } else if (res && res.error) {
      showToast(res.error, 'error');
    }
  }

  async function clearCoverForDetail() {
    state = await window.pywebview.api.clear_instance_cover(detailInstId);
    renderAll();
    showToast('Обложка удалена');
  }

  async function duplicateFromDetail() {
    const res = await window.pywebview.api.duplicate_instance(detailInstId);
    if (res && res.ok) {
      state = res.state;
      renderAll();
      showToast('Сборка скопирована');
      openInstanceDetail(res.new_id);
    } else {
      showToast((res && res.error) || 'Ошибка клонирования', 'error');
    }
  }

  function toggleDetailMoreMenu(e) {
    if (e) e.stopPropagation();
    const menu = document.getElementById('detailMoreMenu');
    const btn = document.getElementById('detailMoreBtn');
    if (!menu) return;
    const willOpen = !menu.classList.contains('open');
    menu.classList.toggle('open', willOpen);
    if (btn) btn.classList.toggle('is-open', willOpen);
  }
  function closeDetailMoreMenu() {
    const menu = document.getElementById('detailMoreMenu');
    const btn = document.getElementById('detailMoreBtn');
    if (menu) menu.classList.remove('open');
    if (btn) btn.classList.remove('is-open');
  }
  document.addEventListener('click', (e) => {
    const wrap = e.target && e.target.closest ? e.target.closest('.detail-more-wrap') : null;
    if (!wrap) closeDetailMoreMenu();
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') closeDetailMoreMenu();
  });

  async function goBrowseFromDetail() {
    if (detailTab === 'logs') {
      try {
        await navigator.clipboard.writeText(detailLogsCache.join('\n'));
        showToast('Лог скопирован в буфер обмена');
      } catch {
        showToast('Не удалось скопировать лог', 'warn');
      }
      return;
    }
    if (detailTab === 'worlds') {
      window.pywebview.api.open_instance_folder(detailInstId, 'backups');
      return;
    }
    if (detailTab === 'screenshots') {
      window.pywebview.api.open_instance_folder(detailInstId, 'screenshots');
      return;
    }
    if (detailTab === 'mod') switchView('mods', detailInstId);
    else switchView('packs', detailInstId, detailTab);
  }

