  // ---------------- Профили (Microsoft OAuth 2.0 + оффлайн при наличии лицензии) ----------------
  let msAuthActive = false;
  let msAuthMode = ''; // '' | 'browser' | 'device'
  let msBrowserSessionId = '';
  let msBrowserAuthUrl = '';
  let msAuthDeviceCode = '';
  let msAuthUserCode = '';
  let msAuthVerifyUrl = 'https://www.microsoft.com/link';
  let msAuthTimer = null;
  let msAuthPollMs = 5000;

  let _skinHintBound = false;
  let profileActiveTab = 'cosmetics';
  let cosData = { is_msa: false, capes: [], saved_skins: [], active_cape_id: '', active_cape_uri: '', skin_variant: 'classic' };
  let cosBusy = false;
  let cosLoadedForKey = '';
  const capeThumbCache = {};

  function _setMsStartBtn(disabled, label) {
    const btn = document.getElementById('msStartBtn');
    if (!btn) return;
    btn.disabled = Boolean(disabled);
    const lbl = document.getElementById('msStartBtnLabel');
    if (lbl) lbl.textContent = label;
    else btn.textContent = label;
  }

  function syncSkinStagePlayerPill() {
    const nameEl = document.getElementById('skinStagePlayerName');
    const dotEl = document.getElementById('skinStagePlayerDot');
    const username = (state && state.username) ? state.username : '';
    const accType = (state && state.active_account_type) || '';
    if (nameEl) nameEl.textContent = username || 'Гость';
    if (dotEl) {
      dotEl.classList.remove('is-msa', 'is-offline');
      if (username) dotEl.classList.add(accType === 'msa' ? 'is-msa' : 'is-offline');
    }
  }

  function _bindSkinHintFade() {
    const hint = document.getElementById('skin3dHint');
    if (hint) hint.classList.remove('is-hidden');
    if (_skinHintBound) return;
    const stage = document.getElementById('skin3dStage');
    if (!stage) return;
    _skinHintBound = true;
    const hideHint = () => {
      const h = document.getElementById('skin3dHint');
      if (h) h.classList.add('is-hidden');
    };
    stage.addEventListener('pointerdown', hideHint);
    stage.addEventListener('wheel', hideHint, { passive: true });
  }

  function syncOfflinePaneUI() {
    const hasMsa = Boolean(state && state.has_msa_account);
    const lock = document.getElementById('offlineLockedNotice');
    const form = document.getElementById('offlineAddForm');
    if (lock) lock.style.display = hasMsa ? 'none' : 'flex';
    if (form) form.style.display = hasMsa ? 'flex' : 'none';
  }

  function syncProfileTabGlider(instant = false) {
    const bar = document.getElementById('profileAuthTabs');
    const glider = document.getElementById('profileTabGlider');
    if (!bar || !glider) return;
    const activeBtn = bar.querySelector('.modal-tab-btn.active');
    if (!activeBtn || !activeBtn.offsetWidth) return;
    if (instant) glider.style.transition = 'none';
    glider.style.width = activeBtn.offsetWidth + 'px';
    glider.style.transform = `translateX(${activeBtn.offsetLeft}px)`;
    if (instant) {
      void glider.offsetWidth;
      glider.style.transition = '';
    }
  }

  function setProfileAuthTab(tab, instant = false) {
    profileActiveTab = tab;
    document.querySelectorAll('#profileAuthTabs .modal-tab-btn').forEach(b =>
      b.classList.toggle('active', b.dataset.atab === tab)
    );
    const cos = document.getElementById('authPaneCosmetics');
    const msa = document.getElementById('authPaneMsa');
    const off = document.getElementById('authPaneOffline');
    const profSec = document.getElementById('profilesSection');
    const showEl = tab === 'cosmetics' ? cos : (tab === 'msa' ? msa : off);
    if (cos) cos.style.display = tab === 'cosmetics' ? 'flex' : 'none';
    if (msa) msa.style.display = tab === 'msa' ? 'flex' : 'none';
    if (off) off.style.display = tab === 'offline' ? 'flex' : 'none';
    if (profSec) profSec.style.display = tab === 'cosmetics' ? 'none' : 'flex';
    if (showEl) {
      showEl.classList.remove('profile-pane-anim');
      void showEl.offsetWidth;
      showEl.classList.add('profile-pane-anim');
    }
    syncOfflinePaneUI();
    if (tab === 'cosmetics') {
      syncCosmeticsAvailabilityUI();
    } else {
      renderProfilesList();
    }
    syncProfileTabGlider(instant);
  }

  function openProfileModal() {
    syncSkinStagePlayerPill();
    _bindSkinHintFade();
    const nickInp = document.getElementById('newProfileNick');
    if (nickInp) nickInp.value = '';
    cancelMsLogin(true);
    const startTab = (state && state.active_account_type === 'msa') ? 'cosmetics' : 'msa';
    document.getElementById('profileModal').classList.add('open');
    setProfileAuthTab(startTab, true);
    requestAnimationFrame(() => syncProfileTabGlider(true));
    startSkin3D((state && state.username) || 'Steve', (state && state.active_account_type) || 'offline');
    loadMcCosmetics(false);
  }
  function closeProfileModal() {
    cancelMsLogin(true);
    document.getElementById('profileModal').classList.remove('open');
    stopSkin3D();
  }

  function _getAccountsList() {
    if (state && Array.isArray(state.accounts)) return state.accounts;
    return [];
  }

  function renderProfilesList() {
    const list = document.getElementById('profilesList');
    const badge = document.getElementById('profilesCountBadge');
    const titleEl = document.getElementById('profilesSectionTitle');
    if (!list) return;
    const allAccounts = _getAccountsList();
    const filterType = profileActiveTab === 'offline' ? 'offline' : 'msa';
    const accounts = allAccounts.filter(a => (a.type === 'msa' ? 'msa' : 'offline') === filterType);
    if (titleEl) {
      titleEl.textContent = filterType === 'msa' ? 'Аккаунты Microsoft' : 'Оффлайн-профили';
    }
    if (badge) badge.textContent = String(accounts.length);
    syncSkinStagePlayerPill();
    if (!accounts.length) {
      const emptyTitle = filterType === 'msa' ? 'Нет лицензионных аккаунтов' : 'Нет оффлайн-профилей';
      const emptySub = filterType === 'msa'
        ? 'Войдите через Microsoft выше, чтобы начать'
        : (state && state.has_msa_account
            ? 'Введите никнейм выше и нажмите «Добавить»'
            : 'Сначала войдите в аккаунт Microsoft');
      list.innerHTML = `
        <div class="profiles-empty">
          <div class="profiles-empty-ico" aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
              <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/>
              <circle cx="9" cy="7" r="4"/>
              <line x1="19" y1="8" x2="19" y2="14"/>
              <line x1="22" y1="11" x2="16" y2="11"/>
            </svg>
          </div>
          <div class="profiles-empty-title">${emptyTitle}</div>
          <div class="profiles-empty-sub">${emptySub}</div>
        </div>
      `;
      return;
    }
    list.innerHTML = accounts.map((acc, idx) => {
      const isMsa = acc.type === 'msa';
      const active = Boolean(acc.active);
      const cachedHead = isMsa ? (msaHeadCache[acc.username.toLowerCase()] || '') : '';
      const imgSrc = cachedHead || `https://mc-heads.net/head/${encodeURIComponent(acc.username)}/36`;
      const accIdAttr = esc(acc.id || '');
      return `
        <div class="profile-row ${active ? 'active' : ''}" onclick="selectProfileById('${accIdAttr}')">
          <div class="profile-row-left">
            <div class="profile-row-avatar-wrap">
              <img id="profHead-${filterType}-${idx}" class="profile-row-avatar ${isMsa ? 'acc-head-pixel' : ''}" src="${imgSrc}" onerror="this.style.visibility='hidden'" />
              ${active ? `<span class="profile-row-status" aria-hidden="true"></span>` : ''}
            </div>
            <div class="profile-row-meta">
              <span class="profile-row-name">${esc(acc.username)}</span>
              <div class="profile-row-tags">
                <span class="tag ${isMsa ? 'tag-msa' : 'tag-offline'}">${isMsa ? 'Microsoft' : 'Оффлайн'}</span>
                ${active ? `<span class="tag tag-ready">Активен</span>` : ''}
              </div>
            </div>
          </div>
          <button class="btn btn-ghost btn-icon btn-danger profile-row-remove" title="${isMsa ? 'Выйти из Microsoft' : 'Удалить профиль'}" onclick="event.stopPropagation();removeProfileById('${accIdAttr}')">✕</button>
        </div>
      `;
    }).join('');

    accounts.forEach((acc, idx) => {
      if (acc.type === 'msa' && !msaHeadCache[acc.username.toLowerCase()]) {
        resolveMsaHead(acc.username).then(uri => {
          const el = document.getElementById(`profHead-${filterType}-${idx}`);
          if (el && uri) {
            el.src = uri;
            el.style.visibility = 'visible';
          }
        });
      }
    });
  }

  async function selectProfileById(accId) {
    const acc = _getAccountsList().find(a => a.id === accId);
    if (!acc) return;
    state = await window.pywebview.api.switch_account(acc.id);
    renderAll();
    renderProfilesList();
    loadSkin3DForUser(state.username || 'Steve', state.active_account_type || 'offline');
    cosLoadedForKey = '';
    loadMcCosmetics(true);
    showToast(`Профиль: ${state.username}${state.active_account_type === 'msa' ? ' (Microsoft)' : ''}`);
  }

  async function removeProfileById(accId) {
    const acc = _getAccountsList().find(a => a.id === accId);
    if (!acc) return;
    state = await window.pywebview.api.delete_account(acc.id);
    renderAll();
    renderProfilesList();
    loadSkin3DForUser(state.username || 'Steve', state.active_account_type || 'offline');
    cosLoadedForKey = '';
    loadMcCosmetics(true);
    showToast(acc.type === 'msa' ? `Выход из Microsoft (${acc.username})` : `Профиль удалён: ${acc.username}`);
  }

  // ---------------- Cosmetics (Skins Wardrobe & Mojang Capes) ----------------
  function extractCapeFrontFromUri(capeUri) {
    return new Promise((resolve) => {
      if (!capeUri) { resolve(''); return; }
      if (capeThumbCache[capeUri]) { resolve(capeThumbCache[capeUri]); return; }
      const img = new Image();
      img.onload = () => {
        try {
          const scaleX = img.width / 64;
          const scaleY = img.height / 32;
          const c = document.createElement('canvas');
          c.width = 40;
          c.height = 64;
          const ctx = c.getContext('2d');
          ctx.imageSmoothingEnabled = false;
          ctx.drawImage(img, 1 * scaleX, 1 * scaleY, 10 * scaleX, 16 * scaleY, 0, 0, 40, 64);
          const out = c.toDataURL('image/png');
          capeThumbCache[capeUri] = out;
          resolve(out);
        } catch (_e) {
          resolve('');
        }
      };
      img.onerror = () => resolve('');
      img.src = capeUri;
    });
  }

  function syncCosmeticsAvailabilityUI() {
    const isMsa = Boolean(state && state.active_account_type === 'msa');
    const notice = document.getElementById('cosOfflineNotice');
    const capesSec = document.getElementById('capesSection');
    const refBtn = document.getElementById('cosRefreshBtn');
    const upBtn = document.getElementById('cosUploadBtn');
    if (notice) notice.style.display = isMsa ? 'none' : 'flex';
    if (capesSec) capesSec.style.display = isMsa ? 'flex' : 'none';
    if (refBtn) refBtn.disabled = !isMsa || cosBusy;
    if (upBtn) {
      const span = upBtn.querySelector('span');
      if (span) span.textContent = isMsa ? 'Загрузить скин' : 'Примерить .png';
    }
    const cBtn = document.getElementById('cosModelClassic');
    const sBtn = document.getElementById('cosModelSlim');
    if (cBtn) cBtn.classList.toggle('active', !skinSlim);
    if (sBtn) sBtn.classList.toggle('active', skinSlim);
  }

  function setCosBusy(busy) {
    cosBusy = Boolean(busy);
    const upBtn = document.getElementById('cosUploadBtn');
    const refBtn = document.getElementById('cosRefreshBtn');
    if (upBtn) upBtn.disabled = cosBusy;
    if (refBtn) {
      refBtn.disabled = cosBusy || !(state && state.active_account_type === 'msa');
      refBtn.classList.toggle('is-spinning', cosBusy);
    }
  }

  function renderSkinWardrobe() {
    const grid = document.getElementById('skinWardrobeGrid');
    const badge = document.getElementById('wardrobeCountBadge');
    if (!grid) return;
    const skins = Array.isArray(cosData.saved_skins) ? cosData.saved_skins : [];
    if (badge) badge.textContent = String(skins.length);
    if (!skins.length) {
      grid.innerHTML = `<div class="cos-empty">Сохранённых скинов пока нет. Нажмите «Загрузить скин» выше.</div>`;
      return;
    }
    grid.innerHTML = skins.map((s, idx) => `
      <div class="wardrobe-card ${s.is_current ? 'active' : ''}" title="${esc(s.name)} (${s.variant === 'slim' ? 'Alex' : 'Steve'})" onclick="applyWardrobeSkin('${esc(s.id)}')">
        <img id="wardHead-${idx}" class="wardrobe-head acc-head-pixel" src="" alt="" />
        <div class="wardrobe-meta">
          <span class="wardrobe-name">${esc(s.name)}</span>
          <span class="wardrobe-var">${s.variant === 'slim' ? 'Alex' : 'Steve'}</span>
        </div>
        <button type="button" class="wardrobe-del" title="Удалить из гардероба" onclick="removeWardrobeSkin('${esc(s.id)}', event)">✕</button>
      </div>
    `).join('');

    skins.forEach((s, idx) => {
      if (s.uri && typeof extractHeadFromSkinUri === 'function') {
        extractHeadFromSkinUri(s.uri).then(head => {
          const img = document.getElementById(`wardHead-${idx}`);
          if (img && head) img.src = head;
        });
      }
    });
  }

  function renderCapesGrid() {
    const grid = document.getElementById('capesGrid');
    const badge = document.getElementById('capesCountBadge');
    if (!grid) return;
    const capes = Array.isArray(cosData.capes) ? cosData.capes : [];
    const activeId = cosData.active_cape_id || '';
    if (badge) badge.textContent = String(capes.length);
    if (!capes.length) {
      grid.innerHTML = `<div class="cos-empty">На этом аккаунте Microsoft пока нет открытых плащей Mojang.</div>`;
      return;
    }
    const noneCard = `
      <button type="button" class="cape-card is-none ${!activeId ? 'active' : ''}" onclick="selectMcCape('')">
        <div class="cape-thumb cape-thumb-none">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="9"/><line x1="5.6" y1="5.6" x2="18.4" y2="18.4"/></svg>
        </div>
        <span class="cape-name">Без плаща</span>
        ${!activeId ? `<span class="cape-check">✓</span>` : ''}
      </button>
    `;
    const capeCards = capes.map((c, idx) => {
      const isAct = c.id === activeId;
      return `
        <button type="button" class="cape-card ${isAct ? 'active' : ''}" title="${esc(c.alias)}" onclick="selectMcCape('${esc(c.id)}')">
          <div class="cape-thumb">
            <img id="capeThumb-${idx}" class="acc-head-pixel" src="" alt="" />
          </div>
          <span class="cape-name">${esc(c.alias)}</span>
          ${isAct ? `<span class="cape-check">✓</span>` : ''}
        </button>
      `;
    }).join('');
    grid.innerHTML = noneCard + capeCards;

    capes.forEach((c, idx) => {
      if (c.uri) {
        extractCapeFrontFromUri(c.uri).then(thumb => {
          const img = document.getElementById(`capeThumb-${idx}`);
          if (img && thumb) img.src = thumb;
        });
      }
    });
  }

  async function loadMcCosmetics(force = false) {
    if (!window.pywebview || !window.pywebview.api || !window.pywebview.api.get_mc_cosmetics) return;
    const key = `${(state && state.active_account_type) || 'none'}:${(state && state.username) || ''}`;
    syncCosmeticsAvailabilityUI();
    if (!force && cosLoadedForKey === key && Array.isArray(cosData.saved_skins)) {
      renderSkinWardrobe();
      renderCapesGrid();
      return;
    }
    const wGrid = document.getElementById('skinWardrobeGrid');
    const cGrid = document.getElementById('capesGrid');
    if (wGrid && !cosData.saved_skins.length) wGrid.innerHTML = `<div class="cos-empty">Загрузка скинов…</div>`;
    if (cGrid && state && state.active_account_type === 'msa' && !cosData.capes.length) cGrid.innerHTML = `<div class="cos-empty">Загрузка плащей…</div>`;

    setCosBusy(true);
    try {
      const res = await window.pywebview.api.get_mc_cosmetics();
      if (!res) return;
      cosData = {
        is_msa: Boolean(res.is_msa),
        capes: Array.isArray(res.capes) ? res.capes : [],
        saved_skins: Array.isArray(res.saved_skins) ? res.saved_skins : [],
        active_cape_id: res.active_cape_id || '',
        active_cape_uri: res.active_cape_uri || '',
        skin_variant: res.skin_variant || 'classic',
      };
      if (res.ok) cosLoadedForKey = key;
      if (res.is_msa) {
        if (typeof setSkinModelUI === 'function') setSkinModelUI(res.skin_variant === 'slim');
        if (res.skin_uri && typeof applySkinDataUri === 'function') applySkinDataUri(res.skin_uri);
        if (typeof applyCapeDataUri === 'function') applyCapeDataUri(res.active_cape_uri || '');
      }
      renderSkinWardrobe();
      renderCapesGrid();
      if (!res.ok && res.error && force) {
        showToast(res.error, 'warn');
      }
    } catch (_e) {
      if (force) showToast('Не удалось загрузить скины и плащи', 'warn');
    } finally {
      setCosBusy(false);
    }
  }

  async function _afterSkinChanged(res, toastOk) {
    if (res.skin_variant && typeof setSkinModelUI === 'function') {
      setSkinModelUI(res.skin_variant === 'slim');
    }
    if (res.skin_uri && typeof applySkinDataUri === 'function') {
      applySkinDataUri(res.skin_uri);
    }
    if (Array.isArray(res.saved_skins)) {
      cosData.saved_skins = res.saved_skins;
      renderSkinWardrobe();
    }
    if (state && state.username && res.uploaded_to_mojang !== false) {
      delete msaHeadCache[state.username.toLowerCase()];
      if (typeof updateProfileSkin === 'function') {
        updateProfileSkin(state.username, state.active_account_type || 'msa');
      }
      renderProfilesList();
    }
    showToast(toastOk);
  }

  async function uploadMcSkinFromPicker() {
    if (cosBusy || !window.pywebview) return;
    setCosBusy(true);
    try {
      const variant = skinSlim ? 'slim' : 'classic';
      const res = await window.pywebview.api.upload_mc_skin_file(variant);
      if (!res || res.cancelled) return;
      if (!res.ok) {
        if (Array.isArray(res.saved_skins)) {
          cosData.saved_skins = res.saved_skins;
          renderSkinWardrobe();
        }
        showToast(res.error || 'Не удалось загрузить скин', 'warn');
        return;
      }
      await _afterSkinChanged(
        res,
        res.uploaded_to_mojang ? 'Скин обновлён в Minecraft!' : 'Скин сохранён и применён локально'
      );
    } catch (_e) {
      showToast('Ошибка при загрузке скина', 'warn');
    } finally {
      setCosBusy(false);
    }
  }

  function onStageSkinUploadClick() {
    uploadMcSkinFromPicker();
  }

  async function applyWardrobeSkin(skinId) {
    if (cosBusy || !window.pywebview || !skinId) return;
    setCosBusy(true);
    try {
      const res = await window.pywebview.api.apply_saved_skin(skinId, '');
      if (!res || !res.ok) {
        showToast((res && res.error) || 'Не удалось применить скин', 'warn');
        return;
      }
      await _afterSkinChanged(
        res,
        res.uploaded_to_mojang ? 'Скин установлен в Minecraft!' : 'Скин применён для предпросмотра'
      );
    } catch (_e) {
      showToast('Ошибка при смене скина', 'warn');
    } finally {
      setCosBusy(false);
    }
  }

  async function removeWardrobeSkin(skinId, ev) {
    if (ev) ev.stopPropagation();
    if (cosBusy || !window.pywebview || !skinId) return;
    try {
      const res = await window.pywebview.api.delete_saved_skin(skinId);
      if (res && res.ok && Array.isArray(res.saved_skins)) {
        cosData.saved_skins = res.saved_skins;
        renderSkinWardrobe();
        showToast('Скин удалён из гардероба');
      }
    } catch (_e) {}
  }

  async function changeMcSkinVariant(variant) {
    const isSlim = variant === 'slim';
    if (typeof setSkinModelUI === 'function') setSkinModelUI(isSlim);
    if (!state || state.active_account_type !== 'msa' || cosBusy) return;
    setCosBusy(true);
    try {
      const res = await window.pywebview.api.set_mc_skin_variant(variant);
      if (!res || !res.ok) {
        showToast((res && res.error) || 'Не удалось сменить модель рук', 'warn');
        return;
      }
      if (Array.isArray(res.saved_skins)) {
        cosData.saved_skins = res.saved_skins;
        renderSkinWardrobe();
      }
      showToast(`Модель рук обновлена: ${isSlim ? 'Alex (3px)' : 'Steve (4px)'}`);
    } catch (_e) {
      showToast('Ошибка смены модели рук', 'warn');
    } finally {
      setCosBusy(false);
    }
  }

  async function selectMcCape(capeId) {
    if (cosBusy || !state || state.active_account_type !== 'msa' || !window.pywebview) return;
    const prevId = cosData.active_cape_id || '';
    const prevUri = cosData.active_cape_uri || '';
    if (prevId === capeId) return;
    const targetCape = capeId ? (cosData.capes || []).find(c => c.id === capeId) : null;
    const nextUri = targetCape ? (targetCape.uri || '') : '';

    cosData.active_cape_id = capeId;
    cosData.active_cape_uri = nextUri;
    renderCapesGrid();
    if (typeof applyCapeDataUri === 'function') applyCapeDataUri(nextUri);

    setCosBusy(true);
    try {
      const res = await window.pywebview.api.set_mc_cape(capeId);
      if (!res || !res.ok) {
        cosData.active_cape_id = prevId;
        cosData.active_cape_uri = prevUri;
        renderCapesGrid();
        if (typeof applyCapeDataUri === 'function') applyCapeDataUri(prevUri);
        showToast((res && res.error) || 'Не удалось сменить плащ', 'warn');
        return;
      }
      showToast(capeId ? `Плащ надет: ${targetCape ? targetCape.alias : ''}` : 'Плащ снят');
    } catch (_e) {
      cosData.active_cape_id = prevId;
      cosData.active_cape_uri = prevUri;
      renderCapesGrid();
      if (typeof applyCapeDataUri === 'function') applyCapeDataUri(prevUri);
      showToast('Ошибка при смене плаща', 'warn');
    } finally {
      setCosBusy(false);
    }
  }

  async function addNewProfile() {
    const nick = document.getElementById('newProfileNick').value;
    const res = await window.pywebview.api.add_profile(nick);
    if (!res.ok) { showToast(res.error || 'Ошибка', 'warn'); return; }
    state = res.state;
    document.getElementById('newProfileNick').value = '';
    renderAll();
    renderProfilesList();
    loadSkin3DForUser(state.username, state.active_account_type || 'offline');
    showToast(`Добавлен профиль: ${state.username}`);
  }

  function _setMsAuthStatus(msg, isError = false) {
    const el = document.getElementById('msDeviceStatus');
    if (!el) return;
    el.textContent = msg;
    el.classList.toggle('is-error', Boolean(isError));
  }

  function _setMsBrowserStatus(msg, isError = false) {
    const el = document.getElementById('msBrowserStatus');
    if (!el) return;
    el.textContent = msg;
    el.classList.toggle('is-error', Boolean(isError));
  }

  function cancelMsLogin(silent = false) {
    if (msAuthMode === 'browser' || msBrowserSessionId) {
      if (window.pywebview && window.pywebview.api && window.pywebview.api.ms_auth_browser_cancel) {
        window.pywebview.api.ms_auth_browser_cancel().catch(() => {});
      }
    }
    msAuthActive = false;
    msAuthMode = '';
    msBrowserSessionId = '';
    msBrowserAuthUrl = '';
    msAuthDeviceCode = '';
    if (msAuthTimer) {
      clearTimeout(msAuthTimer);
      msAuthTimer = null;
    }
    const idle = document.getElementById('msAuthIdle');
    const bBox = document.getElementById('msBrowserBox');
    const dBox = document.getElementById('msDeviceBox');
    if (idle) idle.style.display = 'flex';
    if (bBox) bBox.style.display = 'none';
    if (dBox) dBox.style.display = 'none';
    _setMsStartBtn(false, 'Войти через Microsoft');
    if (!silent) {
      _setMsBrowserStatus('Браузер открыт. Подтвердите вход в аккаунт Microsoft на сайте…', false);
      _setMsAuthStatus('Ожидание подтверждения входа в браузере…', false);
    }
  }

  function reopenMsBrowserUrl() {
    if (msBrowserAuthUrl && window.pywebview && window.pywebview.api && window.pywebview.api.open_url) {
      window.pywebview.api.open_url(msBrowserAuthUrl);
    }
  }

  async function startMsBrowserLogin() {
    if (msAuthActive) return;
    _setMsStartBtn(true, 'Открытие браузера…');
    try {
      const res = await window.pywebview.api.ms_auth_browser_start();
      if (!res || !res.ok) {
        showToast((res && res.error) || 'Не удалось начать вход через Microsoft', 'warn');
        _setMsStartBtn(false, 'Войти через Microsoft');
        return;
      }
      msAuthActive = true;
      msAuthMode = 'browser';
      msBrowserSessionId = res.session_id || '';
      msBrowserAuthUrl = res.auth_url || '';

      const idle = document.getElementById('msAuthIdle');
      const bBox = document.getElementById('msBrowserBox');
      const dBox = document.getElementById('msDeviceBox');
      if (idle) idle.style.display = 'none';
      if (dBox) dBox.style.display = 'none';
      if (bBox) bBox.style.display = 'flex';
      _setMsBrowserStatus(
        res.opened
          ? 'Браузер открыт. Подтвердите вход в аккаунт Microsoft…'
          : 'Нажмите «Открыть сайт снова» и подтвердите вход в Microsoft…',
        false
      );

      msAuthTimer = setTimeout(pollMsBrowserStep, 500);
    } catch (_e) {
      showToast('Ошибка запуска входа через Microsoft', 'warn');
      _setMsStartBtn(false, 'Войти через Microsoft');
    }
  }

  async function pollMsBrowserStep() {
    if (!msAuthActive || msAuthMode !== 'browser' || !msBrowserSessionId) return;
    try {
      const res = await window.pywebview.api.ms_auth_browser_poll(msBrowserSessionId);
      if (!msAuthActive || msAuthMode !== 'browser') return;

      if (!res || res.status === 'pending') {
        msAuthTimer = setTimeout(pollMsBrowserStep, 500);
        return;
      }
      if (res.status === 'exchanging') {
        _setMsBrowserStatus('Проверка лицензии Minecraft…', false);
        msAuthTimer = setTimeout(pollMsBrowserStep, 400);
        return;
      }
      if (res.ok && res.status === 'done') {
        cancelMsLogin(true);
        state = res.state;
        delete msaHeadCache[(state.username || '').toLowerCase()];
        renderAll();
        renderProfilesList();
        loadSkin3DForUser(state.username, 'msa');
        cosLoadedForKey = '';
        loadMcCosmetics(true);
        showToast(`Вход через Microsoft выполнен: ${state.username}`);
        return;
      }

      const msg = res.error || 'Не удалось завершить вход через Microsoft';
      msAuthActive = false;
      msAuthMode = '';
      msBrowserSessionId = '';
      _setMsBrowserStatus(msg, true);
      showToast(msg, 'warn');
      _setMsStartBtn(false, 'Войти через Microsoft');
      setTimeout(() => {
        if (!msAuthActive) {
          const idle = document.getElementById('msAuthIdle');
          const bBox = document.getElementById('msBrowserBox');
          if (idle && bBox && bBox.style.display !== 'none') {
            idle.style.display = 'flex';
            bBox.style.display = 'none';
          }
        }
      }, 4500);
    } catch (_e) {
      if (msAuthActive && msAuthMode === 'browser') {
        msAuthTimer = setTimeout(pollMsBrowserStep, 700);
      }
    }
  }

  async function copyMsCode() {
    if (!msAuthUserCode) return;
    try {
      await navigator.clipboard.writeText(msAuthUserCode);
      showToast(`Код скопирован: ${msAuthUserCode}`);
    } catch (_e) {
      showToast('Выделите код вручную и скопируйте', 'warn');
    }
  }

  async function openMsVerifyLink() {
    await copyMsCode();
    if (window.pywebview && window.pywebview.api && window.pywebview.api.open_url) {
      window.pywebview.api.open_url(msAuthVerifyUrl || 'https://www.microsoft.com/link');
    }
  }

  async function startMsLogin() {
    if (msAuthActive) return;
    _setMsStartBtn(true, 'Получение кода…');
    try {
      const res = await window.pywebview.api.ms_auth_start();
      if (!res || !res.ok) {
        showToast((res && res.error) || 'Не удалось начать вход через Microsoft', 'warn');
        _setMsStartBtn(false, 'Войти через Microsoft');
        return;
      }
      msAuthActive = true;
      msAuthMode = 'device';
      msAuthDeviceCode = res.device_code || '';
      msAuthUserCode = res.user_code || '';
      msAuthVerifyUrl = res.verification_uri || 'https://www.microsoft.com/link';
      msAuthPollMs = Math.max(2500, (Number(res.interval) || 5) * 1000);

      const codeEl = document.getElementById('msDeviceCode');
      const hostEl = document.getElementById('msVerifyHost');
      const idle = document.getElementById('msAuthIdle');
      const bBox = document.getElementById('msBrowserBox');
      const box = document.getElementById('msDeviceBox');
      if (codeEl) codeEl.textContent = msAuthUserCode;
      if (hostEl) hostEl.textContent = msAuthVerifyUrl.replace(/^https?:\/\//i, '');
      if (idle) idle.style.display = 'none';
      if (bBox) bBox.style.display = 'none';
      if (box) box.style.display = 'flex';
      _setMsAuthStatus('Код скопирован? Нажмите «Скопировать и открыть» и подтвердите вход.', false);

      try {
        await navigator.clipboard.writeText(msAuthUserCode);
        showToast(`Код скопирован: ${msAuthUserCode}`);
      } catch (_e) {}

      msAuthTimer = setTimeout(pollMsLoginStep, msAuthPollMs);
    } catch (_e) {
      showToast('Ошибка соединения с Microsoft', 'warn');
      _setMsStartBtn(false, 'Войти через Microsoft');
    }
  }

  async function pollMsLoginStep() {
    if (!msAuthActive || msAuthMode !== 'device' || !msAuthDeviceCode) return;
    try {
      const res = await window.pywebview.api.ms_auth_poll(msAuthDeviceCode);
      if (!msAuthActive || msAuthMode !== 'device') return;

      if (!res) {
        msAuthTimer = setTimeout(pollMsLoginStep, msAuthPollMs);
        return;
      }
      if (res.status === 'pending') {
        _setMsAuthStatus('Ожидание подтверждения входа в браузере…', false);
        msAuthTimer = setTimeout(pollMsLoginStep, msAuthPollMs);
        return;
      }
      if (res.status === 'slow_down') {
        msAuthPollMs = Math.min(15000, msAuthPollMs + 3000);
        msAuthTimer = setTimeout(pollMsLoginStep, msAuthPollMs);
        return;
      }
      if (res.ok && res.status === 'done') {
        cancelMsLogin(true);
        state = res.state;
        delete msaHeadCache[(state.username || '').toLowerCase()];
        renderAll();
        renderProfilesList();
        loadSkin3DForUser(state.username, 'msa');
        cosLoadedForKey = '';
        loadMcCosmetics(true);
        showToast(`Вход через Microsoft выполнен: ${state.username}`);
        return;
      }

      // Error / expired / declined
      const msg = res.error || 'Не удалось завершить вход через Microsoft';
      msAuthActive = false;
      msAuthMode = '';
      msAuthDeviceCode = '';
      _setMsAuthStatus(msg, true);
      showToast(msg, 'warn');
      _setMsStartBtn(false, 'Войти через Microsoft');
      setTimeout(() => {
        if (!msAuthActive) {
          const idle = document.getElementById('msAuthIdle');
          const box = document.getElementById('msDeviceBox');
          if (idle && box && box.style.display !== 'none') {
            idle.style.display = 'flex';
            box.style.display = 'none';
          }
        }
      }, 4500);
    } catch (_e) {
      if (msAuthActive && msAuthMode === 'device') {
        _setMsAuthStatus('Сбой сети, повторяю проверку…', false);
        msAuthTimer = setTimeout(pollMsLoginStep, msAuthPollMs);
      }
    }
  }

