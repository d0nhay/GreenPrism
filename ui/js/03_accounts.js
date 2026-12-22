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

  function setProfileAuthTab(tab) {
    document.querySelectorAll('#profileAuthTabs .modal-tab-btn').forEach(b =>
      b.classList.toggle('active', b.dataset.atab === tab)
    );
    const msa = document.getElementById('authPaneMsa');
    const off = document.getElementById('authPaneOffline');
    const showEl = tab === 'msa' ? msa : off;
    if (msa) msa.style.display = tab === 'msa' ? 'flex' : 'none';
    if (off) off.style.display = tab === 'offline' ? 'flex' : 'none';
    if (showEl) {
      showEl.classList.remove('profile-pane-anim');
      void showEl.offsetWidth;
      showEl.classList.add('profile-pane-anim');
    }
    syncOfflinePaneUI();
  }

  function openProfileModal() {
    renderProfilesList();
    syncSkinStagePlayerPill();
    _bindSkinHintFade();
    const nickInp = document.getElementById('newProfileNick');
    if (nickInp) nickInp.value = '';
    cancelMsLogin(true);
    setProfileAuthTab(state && state.has_msa_account && state.active_account_type === 'offline' ? 'offline' : 'msa');
    document.getElementById('profileModal').classList.add('open');
    startSkin3D((state && state.username) || 'Steve', (state && state.active_account_type) || 'offline');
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
    const accounts = _getAccountsList();
    if (badge) badge.textContent = String(accounts.length);
    syncSkinStagePlayerPill();
    if (!accounts.length) {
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
          <div class="profiles-empty-title">Пока нет аккаунтов</div>
          <div class="profiles-empty-sub">Войдите через Microsoft выше, чтобы начать</div>
        </div>
      `;
      return;
    }
    list.innerHTML = accounts.map((acc, idx) => {
      const isMsa = acc.type === 'msa';
      const active = Boolean(acc.active);
      const cachedHead = isMsa ? (msaHeadCache[acc.username.toLowerCase()] || '') : '';
      const imgSrc = cachedHead || `https://mc-heads.net/head/${encodeURIComponent(acc.username)}/36`;
      return `
        <div class="profile-row ${active ? 'active' : ''}" onclick="selectProfileByIdx(${idx})">
          <div class="profile-row-left">
            <div class="profile-row-avatar-wrap">
              <img id="profHead-${idx}" class="profile-row-avatar ${isMsa ? 'acc-head-pixel' : ''}" src="${imgSrc}" onerror="this.style.visibility='hidden'" />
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
          <button class="btn btn-ghost btn-icon btn-danger profile-row-remove" title="${isMsa ? 'Выйти из Microsoft' : 'Удалить профиль'}" onclick="event.stopPropagation();removeProfileByIdx(${idx})">✕</button>
        </div>
      `;
    }).join('');

    accounts.forEach((acc, idx) => {
      if (acc.type === 'msa' && !msaHeadCache[acc.username.toLowerCase()]) {
        resolveMsaHead(acc.username).then(uri => {
          const el = document.getElementById(`profHead-${idx}`);
          if (el && uri) {
            el.src = uri;
            el.style.visibility = 'visible';
          }
        });
      }
    });
  }

  async function selectProfileByIdx(idx) {
    const accounts = _getAccountsList();
    const acc = accounts[idx];
    if (!acc) return;
    state = await window.pywebview.api.switch_account(acc.id);
    renderAll();
    renderProfilesList();
    loadSkin3DForUser(state.username || 'Steve', state.active_account_type || 'offline');
    showToast(`Профиль: ${state.username}${state.active_account_type === 'msa' ? ' (Microsoft)' : ''}`);
  }

  async function removeProfileByIdx(idx) {
    const accounts = _getAccountsList();
    const acc = accounts[idx];
    if (!acc) return;
    state = await window.pywebview.api.delete_account(acc.id);
    renderAll();
    renderProfilesList();
    loadSkin3DForUser(state.username || 'Steve', state.active_account_type || 'offline');
    showToast(acc.type === 'msa' ? `Выход из Microsoft (${acc.username})` : `Профиль удалён: ${acc.username}`);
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

