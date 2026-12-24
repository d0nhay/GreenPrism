  // ---------------- Модпаки (Modrinth + CurseForge) ----------------
  let mpPlatform = 'Modrinth';

  function setMpPlatform(plat) {
    mpPlatform = plat === 'CurseForge' ? 'CurseForge' : 'Modrinth';
    const isCF = mpPlatform === 'CurseForge';
    const mrBtn = document.getElementById('mpPlatMR');
    const cfBtn = document.getElementById('mpPlatCF');
    const sBtn = document.getElementById('mpSearchBtn');
    const metaLbl = document.getElementById('mpMetaPlatformLabel');
    if (mrBtn) mrBtn.className = isCF ? '' : 'active-mr';
    if (cfBtn) cfBtn.className = isCF ? 'active-cf' : '';
    if (sBtn) sBtn.className = 'btn ' + (isCF ? 'btn-cf' : 'btn-primary');
    if (metaLbl) metaLbl.textContent = isCF ? 'CurseForge (.zip)' : 'Modrinth (.mrpack)';
    setAmbient(isCF ? '#f16436' : null);
    if (typeof updateTitlebarBreadcrumb === 'function') updateTitlebarBreadcrumb();
    runModpackSearch(true);
  }

  function setMpLoader(val) {
    mpLoaderFilter = val;
    document.getElementById('mpLoadAll').className = val === 'all' ? 'active-mr' : '';
    document.getElementById('mpLoadFab').className = val === 'fabric' ? 'active-mr' : '';
    const qltBtn = document.getElementById('mpLoadQuilt');
    if (qltBtn) qltBtn.className = val === 'quilt' ? 'active-quilt' : '';
    document.getElementById('mpLoadFor').className = val === 'forge' ? 'active-cf' : '';
    const neoBtn = document.getElementById('mpLoadNeo');
    if (neoBtn) neoBtn.className = val === 'neoforge' ? 'active-cf' : '';
    runModpackSearch(true);
  }

  function modpackCardHtml(p, idx, animIdx) {
    const isCF = p.source === 'CurseForge';
    const tags = (p.loaders || []).map(l => `<span class="tag">${LOADER_ICONS[l] || ''} ${esc(l)}</span>`).join('');
    return `
      <div class="mod-card" style="animation-delay:${Math.min(animIdx * 24, 220)}ms;">
        <div class="mp-click-zone" onclick="openModpackModal(${idx})" title="Открыть описание и список модов">
          ${p.icon_url
            ? `<img class="mod-icon" src="${esc(p.icon_url)}" loading="lazy" alt="" />`
            : `<div class="mod-icon">${esc((p.title[0] || 'M').toUpperCase())}</div>`}
        </div>
        <div class="mod-info mp-click-zone" onclick="openModpackModal(${idx})">
          <div class="mp-title-row">
            <span class="mod-title mp-click-title" title="${esc(p.title)}">${esc(p.title)}</span>
          </div>
          <div class="mp-meta-line">
            ${tags}
            <span class="mod-stat">by ${esc(p.author)}</span>
            <span class="mod-stat">⬇ ${fmtNum(p.downloads)}</span>
          </div>
          <div class="mod-desc">${esc(p.description)}</div>
        </div>
        <div class="mod-action">
          <button class="btn btn-ghost btn-icon" title="Открыть на ${isCF ? 'CurseForge' : 'Modrinth'}" onclick="window.pywebview.api.open_url('${esc(p.web_url)}')">
            <svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/><polyline points="15 3 21 3 21 9"/><line x1="10" y1="14" x2="21" y2="3"/></svg>
          </button>
          <button class="btn ${isCF ? 'btn-cf' : 'btn-primary'} btn-install" style="width:136px;" id="mpBtn-${idx}" onclick="installModpackIdx(${idx})">Установить</button>
        </div>
      </div>
    `;
  }

  // ---- Modpack Details Modal (Описание, Состав модов, Версии, Галерея) ----
  let mpModalItem = null;
  let mpModalDetails = null;
  let mpModalTab = 'desc';
  let mpSelectedVerId = '';
  let mpContentsCache = {};
  let mpContentsFilter = 'all';
  let mpContentsQuery = '';
  let mpTranslateMode = 'orig';
  let mpTranslateLoading = false;
  let mpTranslateSeq = 0;

  function _updateMpTranslateBtn() {
    const btn = document.getElementById('mpTranslateBtn');
    const lbl = document.getElementById('mpTranslateBtnLabel');
    if (!btn || !lbl) return;
    btn.classList.toggle('is-active', mpTranslateMode === 'ru' && !mpTranslateLoading);
    btn.classList.toggle('is-loading', mpTranslateLoading);
    btn.disabled = mpTranslateLoading;
    if (mpTranslateLoading) {
      lbl.textContent = 'Перевод...';
      btn.title = 'Выполняется перевод описания';
    } else if (mpTranslateMode === 'ru') {
      lbl.textContent = 'RU · Оригинал';
      btn.title = 'Показать оригинальный текст';
    } else {
      lbl.textContent = 'Перевести';
      btn.title = 'Перевести описание на русский';
    }
  }

  async function _runModpackTranslation(notifyOnErr = false) {
    if (!mpModalItem || typeof translateElementsToRu !== 'function') return;
    const itemId = mpModalItem.id;
    const tab = mpModalTab;
    const seq = ++mpTranslateSeq;
    mpTranslateLoading = true;
    _updateMpTranslateBtn();

    const summaryEl = document.getElementById('mpModalSummary');
    const bodyRoot = tab === 'desc' ? document.getElementById('mpModalBodyScroll') : null;

    const res = await translateElementsToRu(
      summaryEl,
      bodyRoot,
      () => mpModalItem && mpModalItem.id === itemId && mpModalTab === tab && mpTranslateSeq === seq && mpTranslateMode === 'ru'
    );
    if (mpTranslateSeq !== seq) return;
    mpTranslateLoading = false;
    if (res && res.aborted) {
      _updateMpTranslateBtn();
      return;
    }
    if (!res || !res.ok) {
      mpTranslateMode = 'orig';
      if (notifyOnErr) {
        showToast((res && res.error) ? 'Ошибка перевода: ' + res.error : 'Не удалось перевести описание', 'warn');
      }
    }
    _updateMpTranslateBtn();
  }

  async function toggleModpackTranslation() {
    if (mpTranslateLoading || !mpModalItem) return;
    const summaryEl = document.getElementById('mpModalSummary');
    const bodyRoot = document.getElementById('mpModalBodyScroll');
    if (mpTranslateMode === 'ru') {
      mpTranslateSeq++;
      mpTranslateMode = 'orig';
      if (typeof restoreElementsOriginal === 'function') restoreElementsOriginal(summaryEl, bodyRoot);
      _updateMpTranslateBtn();
      return;
    }
    mpTranslateMode = 'ru';
    _updateMpTranslateBtn();
    await _runModpackTranslation(true);
  }

  function openModpackGalleryLightbox(gIdx) {
    if (!mpModalDetails || !mpModalDetails.gallery || !mpModalDetails.gallery[gIdx]) return;
    const g = mpModalDetails.gallery[gIdx];
    openRemoteLightbox(g.raw_url || g.url, g.title || g.description || '');
  }

  async function openModpackModal(idx) {
    const pack = mpItems[idx];
    if (!pack) return;
    mpModalItem = pack;
    mpModalDetails = null;
    mpModalTab = 'desc';
    mpSelectedVerId = '';
    mpContentsFilter = 'all';
    mpContentsQuery = '';
    mpTranslateSeq++;
    mpTranslateLoading = false;
    mpTranslateMode = (typeof isAutoTranslateEnabled === 'function' && isAutoTranslateEnabled()) ? 'ru' : 'orig';

    const mpSumEl = document.getElementById('mpModalSummary');
    delete mpSumEl.dataset.origText;
    delete mpSumEl.dataset.ruText;
    mpSumEl.classList.remove('is-translating');
    mpSumEl.textContent = pack.description || '';
    _updateMpTranslateBtn();

    document.getElementById('mpModalTitle').textContent = pack.title;
    const ic = document.getElementById('mpModalIcon');
    ic.src = pack.icon_url || '';
    ic.style.display = pack.icon_url ? 'block' : 'none';
    document.getElementById('mpModalHeroBg').style.backgroundImage = pack.icon_url ? `url('${pack.icon_url}')` : 'none';
    document.getElementById('mpModalMetaTags').innerHTML = `<span class="tag">⬇ ${fmtNum(pack.downloads)}</span><span class="tag">by ${esc(pack.author)}</span>`;
    document.getElementById('mpModalLinks').innerHTML = '';
    document.getElementById('mpModsTabBtn').textContent = 'Моды и контент';
    document.getElementById('mpVersTabBtn').textContent = 'Версии';
    document.getElementById('mpGalTabBtn').textContent = 'Галерея';
    document.getElementById('mpModalBodyScroll').innerHTML = '<div class="skeleton" style="height:140px;margin-bottom:12px;"></div><div class="skeleton" style="height:90px;"></div>';

    const isCF = pack.source === 'CurseForge';
    const srcPill = document.getElementById('mpModalSourcePill');
    if (srcPill) {
      srcPill.style.background = isCF ? 'rgba(241,100,54,0.16)' : 'var(--accent-dim)';
      srcPill.style.color = isCF ? 'var(--orange)' : 'var(--accent)';
      srcPill.innerHTML = `<img class="loader-ico" src="icons/${isCF ? 'curseforge' : 'modrinth'}.png" alt="" />${isCF ? 'CurseForge Modpack' : 'Modrinth Modpack'}`;
    }

    const ibtn = document.getElementById('mpModalInstallBtn');
    ibtn.disabled = false;
    ibtn.className = 'btn ' + (isCF ? 'btn-cf' : 'btn-primary');
    ibtn.textContent = 'Установить сборку';

    document.querySelectorAll('#mpModalTabs .proj-tab').forEach(t => t.classList.toggle('active', t.dataset.mptab === 'desc'));
    document.getElementById('modpackModal').classList.add('open');

    const res = await window.pywebview.api.get_modpack_details(pack);
    if (!mpModalItem || mpModalItem.id !== pack.id) return;

    if (!res.ok) {
      document.getElementById('mpModalBodyScroll').innerHTML = `<div class="empty-box" style="color:var(--danger);">${esc(res.error)}</div>`;
      return;
    }

    mpModalDetails = res;
    if (res.gallery && res.gallery.length) {
      document.getElementById('mpModalHeroBg').style.backgroundImage = `url('${res.gallery[0].url}')`;
    }
    const vers = res.versions || [];
    const defaultVer = vers.find(v => v.supported) || vers[0];
    mpSelectedVerId = defaultVer ? defaultVer.id : '';

    const tags = [
      `<span class="tag">⬇ ${fmtNum(res.downloads)}</span>`,
      res.followers ? `<span class="tag">♥ ${fmtNum(res.followers)}</span>` : '',
      res.updated ? `<span class="tag">Обновлён ${esc(res.updated)}</span>` : '',
      res.license ? `<span class="tag">${esc(res.license)}</span>` : '',
      ...(res.categories || []).slice(0, 5).map(c => `<span class="tag">${esc(c)}</span>`),
    ].filter(Boolean);
    document.getElementById('mpModalMetaTags').innerHTML = tags.join('');

    document.getElementById('mpVersTabBtn').textContent = vers.length ? `Версии (${vers.length})` : 'Версии';
    document.getElementById('mpGalTabBtn').textContent = (res.gallery && res.gallery.length) ? `Галерея (${res.gallery.length})` : 'Галерея';

    const linkBtns = [];
    const lk = res.links || {};
    const isCfRes = res.source === 'CurseForge' || isCF;
    if (lk.web) linkBtns.push(`<button onclick="window.pywebview.api.open_url('${esc(lk.web)}')">${isCfRes ? 'CurseForge' : 'Modrinth'}</button>`);
    if (lk.source) linkBtns.push(`<button onclick="window.pywebview.api.open_url('${esc(lk.source)}')">GitHub</button>`);
    if (lk.wiki) linkBtns.push(`<button onclick="window.pywebview.api.open_url('${esc(lk.wiki)}')">Wiki</button>`);
    if (lk.discord) linkBtns.push(`<button onclick="window.pywebview.api.open_url('${esc(lk.discord)}')">Discord</button>`);
    document.getElementById('mpModalLinks').innerHTML = linkBtns.join('');

    await renderModpackModalTab();
    if (mpTranslateMode === 'ru') {
      _runModpackTranslation(false);
    }
  }

  function closeModpackModal() {
    mpTranslateSeq++;
    mpTranslateLoading = false;
    document.getElementById('modpackModal').classList.remove('open');
    mpModalItem = null;
  }

  async function setMpModalTab(tab) {
    mpModalTab = tab;
    document.querySelectorAll('#mpModalTabs .proj-tab').forEach(t => t.classList.toggle('active', t.dataset.mptab === tab));
    const sc = document.getElementById('mpModalBodyScroll');
    if (sc) sc.scrollTop = 0;
    await renderModpackModalTab();
    if (mpTranslateMode === 'ru' && tab === 'desc') {
      _runModpackTranslation(false);
    }
  }

  function setMpContentsFilter(f) {
    mpContentsFilter = f;
    renderMpContentsList();
  }

  function onMpContentsSearch(val) {
    mpContentsQuery = (val || '').trim().toLowerCase();
    renderMpContentsList();
  }

  function inspectModpackVersionMods(verId) {
    mpSelectedVerId = verId;
    setMpModalTab('mods');
  }

  async function selectMpVersionForMods(verId) {
    mpSelectedVerId = verId;
    await loadAndRenderMpContents();
  }

  async function renderModpackModalTab() {
    const box = document.getElementById('mpModalBodyScroll');
    if (!mpModalDetails || !box) return;
    const d = mpModalDetails;

    if (mpModalTab === 'desc') {
      let galPreview = '';
      if (d.gallery && d.gallery.length) {
        galPreview = `<div class="proj-gallery-strip">` + d.gallery.slice(0, 3).map((g, gi) => `
          <div class="proj-gal-card" onclick="openModpackGalleryLightbox(${gi})">
            <img src="${esc(g.url)}" loading="lazy" alt="" />
            ${g.title ? `<div class="proj-gal-cap">${esc(g.title)}</div>` : ''}
          </div>
        `).join('') + `</div>`;
      }
      const bodyHtml = d.body_format === 'html' && typeof sanitizeProjectHtml === 'function'
        ? sanitizeProjectHtml(d.body)
        : renderMarkdownSafe(d.body);
      box.innerHTML = galPreview + `<div class="md-body">${bodyHtml}</div>`;
    } else if (mpModalTab === 'mods') {
      await loadAndRenderMpContents();
    } else if (mpModalTab === 'versions') {
      const vers = d.versions || [];
      if (!vers.length) {
        box.innerHTML = `<div class="empty-box">Список версий недоступен.</div>`;
        return;
      }
      const chanLabel = { release: 'Release', beta: 'Beta', alpha: 'Alpha' };
      box.innerHTML = `<div style="display:flex;flex-direction:column;gap:9px;">` + vers.map(v => {
        const ch = ['release', 'beta', 'alpha'].includes(v.channel) ? v.channel : 'release';
        const isSel = v.id === mpSelectedVerId;
        const ltags = (v.loaders || []).map(l => `<span class="tag">${LOADER_ICONS[l] || ''} ${esc(l)}</span>`).join('');
        const gtags = (v.game_versions || []).slice(0, 4).map(gv => `<span class="tag">${esc(gv)}</span>`).join('');
        return `
          <div class="mp-ver-row ${isSel ? 'selected-ver' : ''}">
            <div style="min-width:0;flex:1;">
              <div style="display:flex;align-items:center;gap:7px;flex-wrap:wrap;">
                <strong style="font-size:14px;">${esc(v.name)}</strong>
                <span class="chan-pill chan-${ch}">${chanLabel[ch]}</span>
                ${ltags}
                ${gtags}
              </div>
              <div style="display:flex;gap:12px;margin-top:5px;font-size:11.5px;color:var(--muted);">
                ${v.date ? `<span>📅 ${esc(v.date)}</span>` : ''}
                <span>⬇ ${fmtNum(v.downloads)}</span>
                ${!v.supported ? `<span style="color:var(--orange);">Неподдерживаемый загрузчик</span>` : ''}
              </div>
            </div>
            <div style="display:flex;gap:7px;flex-shrink:0;">
              <button class="btn btn-ghost" style="padding:7px 11px;font-size:12px;" onclick="inspectModpackVersionMods('${esc(v.id)}')">Состав</button>
              <button class="btn btn-primary" style="padding:7px 13px;font-size:12px;" ${v.supported ? '' : 'disabled'} onclick="installModpackVersionFromModal('${esc(v.id)}', this)">Установить</button>
            </div>
          </div>
        `;
      }).join('') + `</div>`;
    } else if (mpModalTab === 'gallery') {
      if (!d.gallery || !d.gallery.length) {
        box.innerHTML = `<div class="empty-box">У этого модпака нет скриншотов в галерее.</div>`;
        return;
      }
      box.innerHTML = `<div class="proj-gallery-strip">` + d.gallery.map((g, gi) => `
        <div class="proj-gal-card" onclick="openModpackGalleryLightbox(${gi})">
          <img src="${esc(g.url)}" loading="lazy" alt="" />
          <div class="proj-gal-cap">${esc(g.title || g.description || 'Скриншот')}</div>
        </div>
      `).join('') + `</div>`;
    }
  }

  async function loadAndRenderMpContents() {
    const box = document.getElementById('mpModalBodyScroll');
    if (!mpModalDetails || !box) return;
    const vers = mpModalDetails.versions || [];
    const ver = vers.find(v => v.id === mpSelectedVerId) || vers[0];
    if (!ver) {
      box.innerHTML = `<div class="empty-box">Нет доступной версии для просмотра состава.</div>`;
      return;
    }
    mpSelectedVerId = ver.id;

    const verSrc = ver.source || (mpModalItem && mpModalItem.source) || 'Modrinth';
    const cacheKey = `${verSrc}:${ver.id}`;
    if (!mpContentsCache[cacheKey]) {
      box.innerHTML = `
        <div class="empty-box" style="padding:26px;">
          <div style="font-weight:750;color:var(--text);margin-bottom:6px;">Читаю состав модпака (${esc(ver.name)})...</div>
          <div style="font-size:12.5px;color:var(--muted);">Загружаю манифест и названия модов с ${verSrc === 'CurseForge' ? 'CurseForge' : 'Modrinth'}</div>
        </div>
        <div class="skeleton" style="height:60px;margin-top:10px;"></div>
        <div class="skeleton" style="height:60px;margin-top:8px;"></div>
        <div class="skeleton" style="height:60px;margin-top:8px;"></div>
      `;
      const res = await window.pywebview.api.get_modpack_version_contents(ver.file_url, ver.id, verSrc);
      if (!mpModalItem || mpModalTab !== 'mods' || mpSelectedVerId !== ver.id) return;
      if (!res || !res.ok) {
        box.innerHTML = `<div class="empty-box" style="color:var(--danger);">${esc((res && res.error) || 'Не удалось загрузить состав')}</div>`;
        return;
      }
      mpContentsCache[cacheKey] = res;
    }

    const data = mpContentsCache[cacheKey];
    const c = data.counts || {};
    document.getElementById('mpModsTabBtn').textContent = `Моды и контент (${c.total || 0})`;

    const verOpts = vers.slice(0, 20).map(v => {
      const mcv = (v.game_versions || [])[0] || '';
      const ldr = (v.loaders || [])[0] || '';
      return `<option value="${esc(v.id)}" ${v.id === ver.id ? 'selected' : ''}>${esc(v.version_number || v.name)}${mcv ? ` (${esc(ldr)} ${esc(mcv)})` : ''}</option>`;
    }).join('');

    box.innerHTML = `
      <div class="mp-contents-bar">
        <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">
          <span style="font-size:12px;color:var(--muted);font-weight:700;">Версия:</span>
          <select id="mpContentVerSelect" onchange="selectMpVersionForMods(this.value)">${verOpts}</select>
          <div class="lib-filter-pills" id="mpContentFilterPills">
            <button class="${mpContentsFilter === 'all' ? 'active' : ''}" onclick="setMpContentsFilter('all')">Все (${c.total || 0})</button>
            <button class="${mpContentsFilter === 'mod' ? 'active' : ''}" onclick="setMpContentsFilter('mod')">Моды (${c.mod || 0})</button>
            ${c.resourcepack ? `<button class="${mpContentsFilter === 'resourcepack' ? 'active' : ''}" onclick="setMpContentsFilter('resourcepack')">Ресурспаки (${c.resourcepack})</button>` : ''}
            ${c.shader ? `<button class="${mpContentsFilter === 'shader' ? 'active' : ''}" onclick="setMpContentsFilter('shader')">Шейдеры (${c.shader})</button>` : ''}
            ${c.datapack ? `<button class="${mpContentsFilter === 'datapack' ? 'active' : ''}" onclick="setMpContentsFilter('datapack')">Датапаки (${c.datapack})</button>` : ''}
          </div>
        </div>
        <input class="input" style="padding:6px 11px;width:210px;font-size:12.5px;" placeholder="Поиск мода в сборке..." value="${esc(mpContentsQuery)}" oninput="onMpContentsSearch(this.value)" />
      </div>
      <div id="mpContentsListArea" style="display:flex;flex-direction:column;gap:8px;"></div>
    `;
    upgradeSelect('mpContentVerSelect');
    renderMpContentsList();
  }

  function renderMpContentsList() {
    const area = document.getElementById('mpContentsListArea');
    const verSrc = (mpModalItem && mpModalItem.source) || 'Modrinth';
    const data = mpContentsCache[`${verSrc}:${mpSelectedVerId}`] || mpContentsCache[mpSelectedVerId];
    if (!area || !data) return;

    const pills = document.getElementById('mpContentFilterPills');
    if (pills) {
      pills.querySelectorAll('button').forEach(btn => {
        const oc = btn.getAttribute('onclick') || '';
        btn.classList.toggle('active', oc.includes(`'${mpContentsFilter}'`));
      });
    }

    const typeLabels = { mod: 'Мод', resourcepack: 'Ресурспак', shader: 'Шейдер', datapack: 'Датапак' };
    const filtered = (data.items || []).filter(it => {
      if (mpContentsFilter !== 'all' && it.type !== mpContentsFilter) return false;
      if (mpContentsQuery) {
        const hay = `${it.title} ${it.filename} ${it.description}`.toLowerCase();
        if (!hay.includes(mpContentsQuery)) return false;
      }
      return true;
    });

    if (!filtered.length) {
      area.innerHTML = `<div class="empty-box">По фильтру ничего не найдено.</div>`;
      return;
    }

    area.innerHTML = filtered.map(it => `
      <div class="mp-mod-row">
        ${it.icon_url
          ? `<img class="mp-mod-icon" src="${esc(it.icon_url)}" loading="lazy" alt="" />`
          : `<div class="mp-mod-icon">${esc((it.title[0] || 'M').toUpperCase())}</div>`}
        <div style="min-width:0;flex:1;">
          <div style="display:flex;align-items:center;gap:7px;flex-wrap:wrap;">
            <span style="font-size:13.5px;font-weight:750;color:var(--text);">${esc(it.title)}</span>
            <span class="tag">${typeLabels[it.type] || it.type}</span>
            ${it.downloads ? `<span style="font-size:11.5px;color:var(--muted);">⬇ ${fmtNum(it.downloads)}</span>` : ''}
          </div>
          <div style="font-size:12px;color:var(--muted);margin-top:2px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(it.description || it.filename)}</div>
        </div>
        ${it.web_url ? `<button class="btn btn-ghost btn-icon" style="width:32px;height:32px;" title="Открыть на Modrinth" onclick="window.pywebview.api.open_url('${esc(it.web_url)}')">
          <svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/><polyline points="15 3 21 3 21 9"/><line x1="10" y1="14" x2="21" y2="3"/></svg>
        </button>` : ''}
      </div>
    `).join('');
  }

  async function installFromModpackModal() {
    if (!mpModalItem) return;
    const btn = document.getElementById('mpModalInstallBtn');
    await installModpackVersionFromModal(mpSelectedVerId || null, btn);
  }

  async function installModpackVersionFromModal(verId, btnEl) {
    if (!mpModalItem) return;
    const pack = mpModalItem;
    if (btnEl) { btnEl.disabled = true; btnEl.textContent = 'Установка...'; }
    showToast(`Скачиваю модпак «${pack.title}»...`);
    const res = await window.pywebview.api.install_modpack(pack, verId || null);
    if (res && res.ok) {
      state = res.state;
      renderAll();
      closeModpackModal();
      if (btnEl) { btnEl.disabled = false; btnEl.textContent = 'Установить сборку'; }
      showToast(`Модпак «${res.name}» установлен!`);
      if (res.skipped_mods && res.skipped_mods.length && typeof window.onCurseForgeSkippedMods === 'function') {
        window.onCurseForgeSkippedMods(res.inst_id, res.name, res.skipped_mods);
      }
      switchView('library');
    } else {
      if (btnEl) { btnEl.disabled = false; btnEl.textContent = 'Установить'; }
      showToast((res && res.error) || 'Ошибка установки модпака', 'error');
    }
  }

  function updateMpMeta() {
    const meta = document.getElementById('mpResultsMeta');
    const wrap = document.getElementById('mpLoadMoreWrap');
    const btn = document.getElementById('mpLoadMoreBtn');
    if (!mpItems.length) { meta.style.display = 'none'; wrap.style.display = 'none'; return; }
    meta.style.display = 'flex';
    document.getElementById('mpCountText').textContent = `Показано ${mpItems.length} из ${mpTotal.toLocaleString('ru-RU')} модпаков`;
    wrap.style.display = mpHasMore ? 'flex' : 'none';
    btn.disabled = mpLoading;
    btn.textContent = mpLoading ? 'Загрузка...' : 'Загрузить ещё';
  }

  async function runModpackSearch(reset = true, opts = {}) {
    const isLive = Boolean(opts && opts.live);
    if (!isLive && typeof _browseSuggestState !== 'undefined' && _browseSuggestState.modpacks && _browseSuggestState.modpacks.timer) {
      clearTimeout(_browseSuggestState.modpacks.timer);
      _browseSuggestState.modpacks.timer = null;
    }
    const box = document.getElementById('mpResults');
    const keepExisting = isLive && reset && mpItems.length > 0;
    if (reset) {
      mpSession += 1;
      mpOffset = 0;
      if (keepExisting) {
        box.classList.add('is-live-loading');
      } else {
        mpTotal = 0;
        mpHasMore = false;
        mpItems = [];
        box.innerHTML = '<div class="skeleton"></div><div class="skeleton"></div><div class="skeleton"></div><div class="skeleton"></div>';
        updateMpMeta();
      }
    }
    const mySession = mpSession;
    mpLoading = true;
    updateMpMeta();

    const q = document.getElementById('mpSearchInput').value;
    const sort = document.getElementById('mpSortSelect').value;
    let res = null;
    try {
      res = await window.pywebview.api.search_modpacks(mpPlatform, q, mpLoaderFilter, mpOffset, sort);
    } catch (e) {
      if (mySession !== mpSession) return;
      if (reset) box.innerHTML = `<div class="empty-box" style="color:var(--danger);">${esc(e)}</div>`;
      else showToast('Ошибка загрузки модпаков', 'error');
      return;
    } finally {
      if (mySession === mpSession) {
        mpLoading = false;
        box.classList.remove('is-live-loading');
        updateMpMeta();
      }
    }
    if (mySession !== mpSession) return;

    if (!res || !res.ok) {
      const errMsg = (res && res.error) || 'Ошибка загрузки';
      if (reset) {
        mpItems = [];
        if (res && res.need_key) {
          box.innerHTML = `
            <div class="empty-box" style="border-color:var(--orange);text-align:left;">
              <h3 style="color:var(--text);margin-bottom:8px;">Нужен бесплатный API-ключ CurseForge</h3>
              <p style="margin-bottom:14px;font-size:13.5px;">Получите API-ключ на <b>console.curseforge.com</b> и укажите его в настройках.</p>
              <button class="btn btn-cf" onclick="switchView('settings')">Открыть настройки</button>
            </div>`;
        } else {
          box.innerHTML = `<div class="empty-box" style="color:var(--danger);">${esc(errMsg)}</div>`;
        }
      } else {
        showToast(errMsg, 'error');
      }
      updateMpMeta();
      return;
    }

    const chunk = res.items || [];
    mpTotal = res.total || 0;
    mpHasMore = Boolean(res.has_more);
    mpOffset = res.next_offset || (mpOffset + chunk.length);

    if (reset && !chunk.length) {
      mpItems = [];
      box.innerHTML = `<div class="empty-box">Модпаки по запросу не найдены.</div>`;
      updateMpMeta();
      return;
    }

    if (reset) mpItems = [];
    const startIdx = mpItems.length;
    mpItems = mpItems.concat(chunk);
    const html = chunk.map((p, i) => modpackCardHtml(p, startIdx + i, i)).join('');
    if (reset) {
      box.innerHTML = html;
      if (isLive) {
        const mainEl = document.querySelector('main');
        if (mainEl && mainEl.scrollTop > 120) mainEl.scrollTo({ top: 0, behavior: 'smooth' });
      }
    } else {
      box.insertAdjacentHTML('beforeend', html);
    }
    updateMpMeta();
  }

  async function loadMoreModpacks() {
    if (!mpHasMore || mpLoading) return;
    await runModpackSearch(false);
  }

  async function installModpackIdx(idx) {
    const pack = mpItems[idx];
    if (!pack) return;
    const btn = document.getElementById('mpBtn-' + idx);
    btn.disabled = true;
    btn.textContent = 'Установка...';
    const res = await window.pywebview.api.install_modpack(pack);
    if (res && res.ok) {
      state = res.state;
      renderAll();
      btn.className = 'btn btn-ghost btn-install';
      btn.style.color = 'var(--accent)';
      btn.textContent = '✓ Установлено';
      showToast(`Модпак «${res.name}» готов в Библиотеке!`);
      if (res.skipped_mods && res.skipped_mods.length && typeof window.onCurseForgeSkippedMods === 'function') {
        window.onCurseForgeSkippedMods(res.inst_id, res.name, res.skipped_mods);
      }
    } else {
      btn.disabled = false;
      btn.textContent = 'Повторить';
      showToast((res && res.error) || 'Ошибка установки модпака', 'error');
    }
  }

  async function importLocalMrpack() {
    const res = await window.pywebview.api.import_local_mrpack();
    if (!res || res.cancelled) return;
    if (res.ok) {
      state = res.state;
      renderAll();
      showToast(`Импортирован модпак «${res.name}»!`);
      openInstanceDetail(res.inst_id);
    } else {
      showToast(res.error || 'Ошибка импорта .mrpack', 'error');
    }
  }

  async function launchInst(id, forceVerify = false, quickPlayWorld = null, quickPlayServer = null) {
    let res;
    if (quickPlayServer) {
      res = await window.pywebview.api.launch_instance(id, forceVerify, '', quickPlayServer);
    } else if (quickPlayWorld) {
      res = await window.pywebview.api.launch_instance(id, forceVerify, quickPlayWorld);
    } else {
      res = await window.pywebview.api.launch_instance(id, forceVerify);
    }
    if (!res.ok) showToast(res.error, 'warn');
  }

