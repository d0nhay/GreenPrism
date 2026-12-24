  // ---- Edit Appearance & Per-Instance Launch Settings ----
  let editOrigLoader = 'Vanilla';
  let editOrigLoaderVer = '';
  let editOrigMcVer = '';
  let editOrigModsCount = 0;
  let editSelectedLoader = 'Vanilla';
  let editLoaderFetchSeq = 0;

  function setSettingsTab(tabKey) {
    document.querySelectorAll('#settingsTabs .settings-tab-btn').forEach(btn => {
      btn.classList.toggle('active', btn.dataset.stab === tabKey);
    });
    document.querySelectorAll('#view-settings .settings-pane').forEach(pane => {
      pane.classList.toggle('active', pane.id === `settingsPane-${tabKey}`);
    });
  }

  let launcherUpdateInfo = null;
  let updateCheckBusy = false;

  function appendInlineMarkdown(parent, text) {
    const tokenRe = /(`[^`\n]+`|\*\*[^*\n]+\*\*|\*[^*\n]+\*)/g;
    let lastIdx = 0;
    let m;
    while ((m = tokenRe.exec(text)) !== null) {
      if (m.index > lastIdx) {
        parent.appendChild(document.createTextNode(text.slice(lastIdx, m.index)));
      }
      const tok = m[0];
      if (tok.startsWith('`') && tok.endsWith('`')) {
        const code = document.createElement('code');
        code.className = 'un-code';
        code.textContent = tok.slice(1, -1);
        parent.appendChild(code);
      } else if (tok.startsWith('**') && tok.endsWith('**')) {
        const strong = document.createElement('strong');
        strong.className = 'un-strong';
        strong.textContent = tok.slice(2, -2);
        parent.appendChild(strong);
      } else if (tok.startsWith('*') && tok.endsWith('*')) {
        const em = document.createElement('em');
        em.textContent = tok.slice(1, -1);
        parent.appendChild(em);
      } else {
        parent.appendChild(document.createTextNode(tok));
      }
      lastIdx = tokenRe.lastIndex;
    }
    if (lastIdx < text.length) {
      parent.appendChild(document.createTextNode(text.slice(lastIdx)));
    }
  }

  function renderUpdateNotesSafe(container, rawText) {
    container.textContent = '';
    const lines = String(rawText || '').replace(/\r\n/g, '\n').split('\n');
    for (const rawLine of lines) {
      const trimmed = rawLine.trim();
      if (!trimmed) continue;

      const headingMatch = trimmed.match(/^#{1,6}\s+(.*)$/);
      if (headingMatch) {
        const h = document.createElement('div');
        h.className = 'un-heading';
        appendInlineMarkdown(h, headingMatch[1]);
        container.appendChild(h);
        continue;
      }

      const listMatch = rawLine.match(/^(\s*)[-*•]\s+(.*)$/);
      if (listMatch) {
        const isSub = listMatch[1].length >= 2;
        const row = document.createElement('div');
        row.className = 'un-li' + (isSub ? ' is-sub' : '');
        const bullet = document.createElement('span');
        bullet.className = 'un-bullet';
        bullet.textContent = isSub ? '◦' : '•';
        const body = document.createElement('span');
        body.className = 'un-li-text';
        appendInlineMarkdown(body, listMatch[2]);
        row.appendChild(bullet);
        row.appendChild(body);
        container.appendChild(row);
        continue;
      }

      const quoteMatch = trimmed.match(/^>\s?(.*)$/);
      if (quoteMatch) {
        const q = document.createElement('div');
        q.className = 'un-quote';
        appendInlineMarkdown(q, quoteMatch[1]);
        container.appendChild(q);
        continue;
      }

      const p = document.createElement('p');
      p.className = 'un-p';
      appendInlineMarkdown(p, trimmed);
      container.appendChild(p);
    }
  }

  function renderLauncherUpdateUI(res, isChecking = false) {
    const pill = document.getElementById('tbUpdatePill');
    const pillText = document.getElementById('tbUpdateText');
    const dot = document.getElementById('settingsUpdateDot');
    const card = document.getElementById('updateStatusCard');
    const title = document.getElementById('updateStatusTitle');
    const sub = document.getElementById('updateStatusSub');
    const actions = document.getElementById('updateActionsRow');
    const notesBox = document.getElementById('updateNotesBox');
    const checkBtn = document.getElementById('checkUpdateBtn');

    if (checkBtn) {
      checkBtn.disabled = isChecking;
      checkBtn.style.opacity = isChecking ? '0.65' : '1';
    }

    if (isChecking) {
      if (title) title.textContent = 'Проверка обновлений…';
      if (sub) sub.textContent = 'Запрос к последнему релизу на GitHub';
      return;
    }

    if (!res || !res.ok) {
      if (pill) pill.style.display = 'none';
      if (dot) dot.style.display = 'none';
      if (card) card.classList.remove('has-update');
      if (actions) actions.style.display = 'none';
      if (notesBox) { notesBox.style.display = 'none'; notesBox.textContent = ''; }
      if (checkBtn) {
        checkBtn.classList.remove('is-compact');
        checkBtn.title = 'Проверить обновления';
        checkBtn.setAttribute('aria-label', 'Проверить обновления');
      }
      if (title) title.textContent = 'Не удалось проверить обновления';
      if (sub) sub.textContent = (res && res.error) ? res.error : 'Проверьте подключение к интернету и попробуйте позже';
      return;
    }

    if (res.has_update) {
      const latest = res.latest_version || '';
      const cur = res.current_version || '1.3.0';
      if (pill) {
        pill.style.display = 'inline-flex';
        pill.title = `Доступно обновление v${latest} — нажмите, чтобы посмотреть`;
      }
      if (pillText) pillText.textContent = `v${latest}`;
      if (dot) dot.style.display = 'inline-block';
      if (card) card.classList.add('has-update');
      if (checkBtn) {
        checkBtn.classList.add('is-compact');
        checkBtn.title = 'Проверить снова';
        checkBtn.setAttribute('aria-label', 'Проверить снова');
      }
      if (title) title.textContent = `Доступно обновление: v${latest}`;
      const pubDate = res.published_at ? String(res.published_at).slice(0, 10) : '';
      if (sub) sub.textContent = `Текущая версия: v${cur}${pubDate ? ` • Релиз от ${pubDate}` : ''}`;
      if (actions) actions.style.display = 'flex';
      if (notesBox) {
        if (res.notes) {
          renderUpdateNotesSafe(notesBox, res.notes);
          notesBox.style.display = 'block';
        } else {
          notesBox.style.display = 'none';
          notesBox.textContent = '';
        }
      }
      return;
    }

    if (pill) pill.style.display = 'none';
    if (dot) dot.style.display = 'none';
    if (card) card.classList.remove('has-update');
    if (actions) actions.style.display = 'none';
    if (notesBox) { notesBox.style.display = 'none'; notesBox.textContent = ''; }
    if (checkBtn) {
      checkBtn.classList.remove('is-compact');
      checkBtn.title = 'Проверить обновления';
      checkBtn.setAttribute('aria-label', 'Проверить обновления');
    }
    const cur = res.current_version || '1.3.0';
    if (title) title.textContent = `Установлена актуальная версия (v${cur})`;
    if (sub) sub.textContent = 'Новых релизов на GitHub пока нет';
  }

  async function checkLauncherUpdates(silent = false) {
    if (updateCheckBusy || !window.pywebview || !window.pywebview.api || !window.pywebview.api.check_launcher_update) return;
    updateCheckBusy = true;
    renderLauncherUpdateUI(launcherUpdateInfo, true);
    try {
      const res = await window.pywebview.api.check_launcher_update();
      launcherUpdateInfo = res;
      renderLauncherUpdateUI(res, false);
      if (!silent) {
        if (!res || !res.ok) {
          showToast('Не удалось проверить обновления', 'warn');
        } else if (res.has_update) {
          showToast(`Доступна новая версия v${res.latest_version}`);
        } else {
          showToast('У вас последняя версия лаунчера');
        }
      }
    } catch (_e) {
      const errRes = { ok: false, has_update: false, error: 'Ошибка соединения при проверке обновлений' };
      launcherUpdateInfo = errRes;
      renderLauncherUpdateUI(errRes, false);
      if (!silent) showToast('Не удалось проверить обновления', 'warn');
    } finally {
      updateCheckBusy = false;
    }
  }

  function openUpdateFromTitlebar() {
    switchView('settings');
    setSettingsTab('about');
    requestAnimationFrame(() => {
      const mainEl = document.getElementById('mainScroll');
      const card = document.getElementById('updateStatusCard');
      if (!mainEl || !card) return;
      const mRect = mainEl.getBoundingClientRect();
      const cRect = card.getBoundingClientRect();
      if (cRect.top >= mRect.top && cRect.bottom <= mRect.bottom) {
        return;
      }
      if (cRect.bottom > mRect.bottom) {
        const header = document.querySelector('#view-settings .header-row');
        const minTop = header ? (header.getBoundingClientRect().top - mRect.top + mainEl.scrollTop) : 0;
        const needed = mainEl.scrollTop + (cRect.bottom - mRect.bottom) + 20;
        mainEl.scrollTo({ top: Math.min(needed, minTop > 0 ? minTop : needed), behavior: 'smooth' });
      }
    });
  }

  let updateInstallBusy = false;

  async function installLauncherUpdate() {
    if (updateInstallBusy || !window.pywebview || !window.pywebview.api || !window.pywebview.api.install_launcher_update) {
      openUpdateDownload();
      return;
    }
    updateInstallBusy = true;
    const btn = document.getElementById('installUpdateBtn');
    const prevHtml = btn ? btn.innerHTML : '';
    if (btn) {
      btn.disabled = true;
      btn.textContent = 'Обновляется…';
    }
    try {
      const res = await window.pywebview.api.install_launcher_update();
      if (res && res.ok) {
        if (btn) btn.textContent = 'Перезапуск…';
        showToast('Обновление установлено, перезапуск…');
        return;
      }
      showToast((res && res.error) || 'Не удалось установить обновление', 'warn');
    } catch (e) {
      showToast('Ошибка обновления: ' + e, 'warn');
    } finally {
      updateInstallBusy = false;
      if (btn && btn.textContent !== 'Перезапуск…') {
        btn.disabled = false;
        btn.innerHTML = prevHtml;
      }
    }
  }

  function openUpdateDownload() {
    const url = (launcherUpdateInfo && (launcherUpdateInfo.download_url || launcherUpdateInfo.release_url))
      || 'https://github.com/d0nhay/GreenPrism/releases/latest';
    if (window.pywebview && window.pywebview.api && window.pywebview.api.open_url) {
      window.pywebview.api.open_url(url);
    }
  }

  function openUpdateReleasePage() {
    const url = (launcherUpdateInfo && launcherUpdateInfo.release_url)
      || 'https://github.com/d0nhay/GreenPrism/releases/latest';
    if (window.pywebview && window.pywebview.api && window.pywebview.api.open_url) {
      window.pywebview.api.open_url(url);
    }
  }

  function openLauncherGitHub() {
    if (window.pywebview && window.pywebview.api && window.pywebview.api.open_url) {
      window.pywebview.api.open_url('https://github.com/d0nhay/GreenPrism');
    }
  }

  function openLauncherPrivacy() {
    if (window.pywebview && window.pywebview.api && window.pywebview.api.open_url) {
      window.pywebview.api.open_url('https://github.com/d0nhay/GreenPrism/blob/main/PRIVACY.md');
    }
  }

  let editCurrentTab = 'look';
  const EDIT_TAB_ORDER = { look: 0, loader: 1, launch: 2 };

  function syncEditModalTabGlider(instant = false) {
    const bar = document.getElementById('editModalTabs');
    const glider = document.getElementById('editModalTabGlider');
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

  function setEditModalTab(tab, instant = false) {
    const prevIdx = EDIT_TAB_ORDER[editCurrentTab] ?? 0;
    const nextIdx = EDIT_TAB_ORDER[tab] ?? 0;
    const dirClass = (!instant && nextIdx !== prevIdx) ? (nextIdx > prevIdx ? 'slide-right' : 'slide-left') : '';
    editCurrentTab = tab;

    document.querySelectorAll('#editModalTabs .modal-tab-btn').forEach(b =>
      b.classList.toggle('active', b.dataset.etab === tab)
    );
    const panes = {
      look: document.getElementById('editPaneLook'),
      loader: document.getElementById('editPaneLoader'),
      launch: document.getElementById('editPaneLaunch'),
    };
    Object.entries(panes).forEach(([k, el]) => {
      if (!el) return;
      el.classList.remove('slide-right', 'slide-left');
      const isAct = k === tab;
      el.classList.toggle('active', isAct);
      if (isAct && dirClass) {
        void el.offsetWidth;
        el.classList.add(dirClass);
      }
    });
    syncEditModalTabGlider(instant);
  }

  function updateEditLoaderModWarning() {
    const warnEl = document.getElementById('editLoaderModWarn');
    const txtEl = document.getElementById('editLoaderModWarnText');
    if (!warnEl) return;
    const changedType = editSelectedLoader !== editOrigLoader;
    if (changedType && editOrigModsCount > 0) {
      warnEl.style.display = 'block';
      if (txtEl) {
        txtEl.textContent = `В папке mods сейчас ${editOrigModsCount} активных .jar-файлов от ${editOrigLoader}. Они могут быть несовместимы с ${editSelectedLoader}.`;
      }
    } else {
      warnEl.style.display = 'none';
    }
  }

  async function selectEditLoader(loader, preferVer = '') {
    editSelectedLoader = loader;
    document.querySelectorAll('#editLoaderPills .pill').forEach(p =>
      p.classList.toggle('active', p.dataset.eloader === loader)
    );
    updateEditLoaderModWarning();

    const verWrap = document.getElementById('editLoaderVerWrap');
    const sel = document.getElementById('editLoaderVersion');
    const hint = document.getElementById('editLoaderVerHint');
    if (!verWrap || !sel) return;

    if (loader === 'Vanilla') {
      verWrap.style.display = 'none';
      sel.innerHTML = '';
      syncCustomSelect('editLoaderVersion');
      return;
    }

    verWrap.style.display = 'block';
    const mySeq = ++editLoaderFetchSeq;
    if (hint) hint.textContent = 'Загрузка...';
    sel.innerHTML = `<option value="">Загрузка версий...</option>`;
    syncCustomSelect('editLoaderVersion');

    try {
      const res = await window.pywebview.api.get_loader_versions(loader, editOrigMcVer);
      if (mySeq !== editLoaderFetchSeq) return;
      const list = (res && res.ok && Array.isArray(res.versions)) ? res.versions : [];
      if (!list.length) {
        if (hint) hint.textContent = `Нет сборок для ${editOrigMcVer}`;
        sel.innerHTML = `<option value="">Нет доступных версий</option>`;
        syncCustomSelect('editLoaderVersion');
        return;
      }
      if (hint) hint.textContent = `Доступно: ${list.length}`;
      const targetVer = preferVer && list.some(v => v.id === preferVer) ? preferVer : list[0].id;
      sel.innerHTML = list.map((v, idx) => {
        const suffix = idx === 0 && v.stable ? ' (рекомендуемая)' : (!v.stable ? ' (beta)' : '');
        return `<option value="${esc(v.id)}" ${v.id === targetVer ? 'selected' : ''}>${esc(v.id)}${suffix}</option>`;
      }).join('');
      sel.value = targetVer;
      syncCustomSelect('editLoaderVersion');
    } catch (_e) {
      if (mySeq !== editLoaderFetchSeq) return;
      if (hint) hint.textContent = 'Ошибка загрузки';
      sel.innerHTML = `<option value="">Не удалось загрузить версии</option>`;
      syncCustomSelect('editLoaderVersion');
    }
  }
  function updateEditRamUI(val) {
    const inp = document.getElementById('editInstRam');
    const lbl = document.getElementById('editRamLabel');
    if (!inp || !lbl) return;
    const mb = Math.max(1024, Math.min(16384, Math.round(Number(val || 4096) / 128) * 128));
    inp.value = mb;
    const pct = ((mb - 1024) / (16384 - 1024)) * 100;
    inp.style.setProperty('--pct', pct.toFixed(2) + '%');
    lbl.textContent = formatRamText(mb);
  }
  function toggleEditRamOverride(on) {
    const box = document.getElementById('editRamBox');
    if (box) box.style.display = on ? 'block' : 'none';
  }
  function syncEditJavaClearBtn() {
    const inp = document.getElementById('editInstJava');
    const btn = document.getElementById('editJavaClearBtn');
    if (btn) btn.style.display = (inp && inp.value.trim()) ? 'inline-flex' : 'none';
  }
  function clearEditJava() {
    const inp = document.getElementById('editInstJava');
    if (inp) inp.value = '';
    syncEditJavaClearBtn();
  }
  function applyEditResPreset(w, h) {
    document.getElementById('editInstWidth').value = w > 0 ? w : '';
    document.getElementById('editInstHeight').value = h > 0 ? h : '';
  }
  async function pickEditJava() {
    const file = await window.pywebview.api.choose_java_file();
    if (file) {
      document.getElementById('editInstJava').value = file;
      syncEditJavaClearBtn();
    }
  }
  function applyG1gcPreset() {
    document.getElementById('editInstJvmArgs').value =
      '-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20 -XX:InitiatingHeapOccupancyPercent=15';
    showToast('Подставлен пресет G1GC');
  }

  function openEditModal(instId) {
    const inst = state.instances.find(i => i.id === instId);
    if (!inst) return;
    editInstId = instId;
    editIcon = inst.icon || 'grass';
    editColor = isDefaultInstColor(inst.color) ? 'auto' : inst.color;
    editCustomIconUri = inst.icon_uri || '';
    document.getElementById('editInstName').value = inst.name;
    const editSub = document.getElementById('editModalSub');
    if (editSub) {
      const loaderVerLabel = `${inst.loader} ${inst.version}`.trim();
      editSub.textContent = (inst.name || '').trim().toLowerCase() === loaderVerLabel.toLowerCase()
        ? `Настройка профиля · ${loaderVerLabel}`
        : `${inst.name} · ${loaderVerLabel}`;
    }
    document.getElementById('editInstServer').value = inst.server_address || '';

    const hasRam = Number(inst.ram_mb || 0) > 0;
    document.getElementById('editRamOverride').checked = hasRam;
    toggleEditRamOverride(hasRam);
    updateEditRamUI(hasRam ? inst.ram_mb : (state.ram_mb || 4096));

    document.getElementById('editInstJava').value = inst.java_path || '';
    syncEditJavaClearBtn();
    document.getElementById('editInstJvmArgs').value = inst.jvm_args || '';
    document.getElementById('editInstWidth').value = Number(inst.win_width || 0) > 0 ? inst.win_width : '';
    document.getElementById('editInstHeight').value = Number(inst.win_height || 0) > 0 ? inst.win_height : '';

    // Состояние вкладки «Загрузчик»
    editOrigLoader = inst.loader || 'Vanilla';
    editOrigLoaderVer = String(inst.loader_version || '').trim();
    editOrigMcVer = String(inst.version || '').trim();
    editOrigModsCount = Number(inst.mods_count || 0);
    const mcTag = document.getElementById('editLoaderMcTag');
    if (mcTag) mcTag.textContent = `Minecraft ${editOrigMcVer}`;
    const disChk = document.getElementById('editDisableModsOnSwitch');
    if (disChk) disChk.checked = true;
    selectEditLoader(editOrigLoader, editOrigLoaderVer);

    const saveBtn = document.getElementById('editSaveBtn');
    if (saveBtn) { saveBtn.disabled = false; saveBtn.textContent = 'Сохранить'; }

    setEditModalTab('look', true);
    refreshEditPicker();
    document.getElementById('editModal').classList.add('open');
    requestAnimationFrame(() => syncEditModalTabGlider(true));
  }
  function closeEditModal() { editInstId = null; document.getElementById('editModal').classList.remove('open'); }
  async function saveEditInstance() {
    if (!editInstId) return;
    const id = editInstId;
    const name = document.getElementById('editInstName').value;
    const srv = document.getElementById('editInstServer').value;
    const ramMb = document.getElementById('editRamOverride').checked ? Number(document.getElementById('editInstRam').value || 0) : 0;
    const javaPath = document.getElementById('editInstJava').value;
    const jvmArgs = document.getElementById('editInstJvmArgs').value;
    const winW = Number(document.getElementById('editInstWidth').value || 0);
    const winH = Number(document.getElementById('editInstHeight').value || 0);

    const newLoader = editSelectedLoader || editOrigLoader;
    const selVerEl = document.getElementById('editLoaderVersion');
    const newLoaderVer = newLoader === 'Vanilla' ? '' : String((selVerEl && selVerEl.value) || '').trim();
    const loaderTypeChanged = newLoader !== editOrigLoader;
    const loaderVerChanged = newLoader !== 'Vanilla' && newLoaderVer && newLoaderVer !== editOrigLoaderVer;

    if (newLoader !== 'Vanilla' && loaderTypeChanged && !newLoaderVer) {
      showToast(`Нет доступной версии ${newLoader} для Minecraft ${editOrigMcVer}`, 'warn');
      return;
    }

    const saveBtn = document.getElementById('editSaveBtn');
    if (saveBtn) {
      saveBtn.disabled = true;
      saveBtn.textContent = (loaderTypeChanged || loaderVerChanged) ? 'Установка загрузчика...' : 'Сохранение...';
    }

    try {
      state = await window.pywebview.api.update_instance_appearance(
        id, name, editIcon, editColor, srv, ramMb, javaPath, jvmArgs, winW, winH
      );

      let extraMsg = '';
      if (loaderTypeChanged || loaderVerChanged) {
        const disableMods = loaderTypeChanged && Boolean(document.getElementById('editDisableModsOnSwitch')?.checked);
        const lres = await window.pywebview.api.change_instance_loader(id, newLoader, newLoaderVer, disableMods, true);
        if (!lres || !lres.ok) {
          showToast((lres && lres.error) || 'Не удалось применить загрузчик', 'error');
          return;
        }
        if (lres.state) state = lres.state;
        const verLabel = newLoaderVer ? ` ${newLoaderVer}` : '';
        extraMsg = ` • ${newLoader}${verLabel}`;
        if (lres.disabled_mods > 0) extraMsg += ` (отключено модов: ${lres.disabled_mods})`;
      }

      const updatedColor = editColor;
      closeEditModal();
      renderAll();
      if (detailInstId) {
        setAmbient(isDefaultInstColor(updatedColor) ? null : updatedColor);
        if (detailInstId === id && detailTab === 'mod') loadDetailContent();
      }
      showToast(`Настройки сборки сохранены${extraMsg}`);
    } catch (e) {
      showToast('Ошибка сохранения: ' + e, 'error');
    } finally {
      if (saveBtn) {
        saveBtn.disabled = false;
        saveBtn.textContent = 'Сохранить';
      }
    }
  }

  // ---- Confirm Modal (reusable) ----
  let pendingConfirmAction = null;

  function openConfirmModal({ title, text, confirmLabel = 'Подтвердить', danger = true, onConfirm }) {
    pendingConfirmAction = typeof onConfirm === 'function' ? onConfirm : null;
    const titleEl = document.getElementById('confirmTitle');
    const textEl = document.getElementById('confirmText');
    const okBtn = document.getElementById('confirmOkBtn');
    if (titleEl) titleEl.textContent = title || 'Подтверждение';
    if (textEl) textEl.textContent = text || '';
    if (okBtn) {
      okBtn.textContent = confirmLabel;
      okBtn.classList.toggle('btn-danger-solid', Boolean(danger));
      okBtn.classList.toggle('btn-primary', !danger);
    }
    document.getElementById('confirmModal').classList.add('open');
  }

  function askDeleteInst(id) {
    pendingDeleteId = id;
    const inst = (state && state.instances || []).find(i => i.id === id);
    const name = inst ? inst.name : id;
    openConfirmModal({
      title: 'Удаление сборки',
      text: `Удалить сборку «${name}» и все файлы в её папке? Скачанный Minecraft и Java останутся на месте.`,
      confirmLabel: 'Удалить',
      danger: true,
      onConfirm: async () => {
        state = await window.pywebview.api.delete_instance(id);
        if (detailInstId === id) { detailInstId = null; switchView('library'); }
        renderAll();
        showToast('Сборка удалена');
      }
    });
  }
  function closeConfirm() {
    pendingDeleteId = null;
    pendingConfirmAction = null;
    document.getElementById('confirmModal').classList.remove('open');
  }
  document.getElementById('confirmOkBtn').onclick = async function() {
    const action = pendingConfirmAction;
    closeConfirm();
    if (action) await action();
  };

  // ---- Create Instance ----
  function selectLoader(loader) {
    selectedLoader = loader;
    document.querySelectorAll('.pill').forEach(p => p.classList.toggle('active', p.dataset.loader === loader));
    document.getElementById('vanillaFilters').style.display = loader === 'Vanilla' ? 'flex' : 'none';
    const vf = document.getElementById('verFilterInput');
    if (vf) vf.placeholder = loader === 'Vanilla' ? 'Поиск версии (напр. b1.7)' : 'Поиск версии (напр. 1.21.4)';
    populateVersionSelect(true);
    updateCreatePreview();
  }

  function toggleVanillaFilter(vtype) {
    vanillaTypeFilters[vtype] = !vanillaTypeFilters[vtype];
    if (!Object.values(vanillaTypeFilters).some(Boolean)) vanillaTypeFilters[vtype] = true;
    const labels = { release: 'Релизы (до 1.0)', snapshot: 'Снапшоты', old_beta: 'Бета (b1.x)', old_alpha: 'Альфа (a1.x / rd)' };
    document.querySelectorAll('#vanillaFilters .chip').forEach(ch => {
      const k = ch.dataset.vtype;
      const on = vanillaTypeFilters[k];
      ch.classList.toggle('active', on);
      ch.textContent = (on ? '✓ ' : '') + labels[k];
    });
    populateVersionSelect();
  }

  function populateVersionSelect(resetToTop = false) {
    if (!state) return;
    const sel = document.getElementById('newInstVersion');
    const q = (document.getElementById('verFilterInput').value || '').trim().toLowerCase();
    const prev = sel.value;
    let optionsHtml = '';

    if (selectedLoader === 'Vanilla') {
      const list = state.versions.Vanilla || [];
      const typeTag = { release: '', snapshot: ' [снапшот]', old_beta: ' [beta]', old_alpha: ' [alpha]' };
      const filtered = list.filter(v => {
        const obj = typeof v === 'string' ? { id: v, type: 'release' } : v;
        if (!vanillaTypeFilters[obj.type]) return false;
        if (q && !obj.id.toLowerCase().includes(q)) return false;
        return true;
      });
      if (!filtered.length) { sel.innerHTML = `<option value="">Нет версий по фильтру</option>`; syncCustomSelect(sel); return; }
      optionsHtml = filtered.map(v => {
        const obj = typeof v === 'string' ? { id: v, type: 'release' } : v;
        return `<option value="${esc(obj.id)}">${esc(obj.id)}${typeTag[obj.type] || ''}</option>`;
      }).join('');
    } else {
      const list = (state.versions[selectedLoader] || []).filter(v => !q || v.toLowerCase().includes(q));
      if (!list.length) { sel.innerHTML = `<option value="">Нет версий по фильтру</option>`; syncCustomSelect(sel); return; }
      optionsHtml = list.map(v => `<option value="${esc(v)}">${esc(v)}</option>`).join('');
    }

    sel.innerHTML = optionsHtml;
    if (!resetToTop && prev && Array.from(sel.options).some(o => o.value === prev)) sel.value = prev;
    syncCustomSelect(sel);
    updateCreatePreview();
  }

  function updateCreatePreview() {
    const box = document.getElementById('createLivePreview');
    if (!box) return;
    const nameEl = document.getElementById('newInstName');
    const verEl = document.getElementById('newInstVersion');
    const rawName = (nameEl && nameEl.value ? nameEl.value.trim() : '') || 'Новая сборка';
    const ver = (verEl && verEl.value) ? verEl.value : '—';
    const loader = (typeof selectedLoader !== 'undefined' && selectedLoader) ? selectedLoader : 'Fabric';
    const isCustom = typeof createColor !== 'undefined' && !isDefaultInstColor(createColor);
    const col = isCustom ? createColor : '#1bd96a';
    const cardAccentVar = isCustom ? `--card-accent:${col};--card-glow:${hexToRgba(col, 0.36)};` : '';
    const hasCustomImg = typeof createCustomIconUri !== 'undefined' && Boolean(createCustomIconUri);
    const posterBg = hasCustomImg
      ? `<img class="inst-poster-media" src="${createCustomIconUri}" alt="" onload="handlePosterImgLoad(this)" />
         <div class="inst-poster-center">
           <div class="inst-poster-emblem"><img src="${createCustomIconUri}" alt="" /></div>
         </div>`
      : `<div class="inst-poster-art"></div>
         <div class="inst-poster-center">
           <div class="inst-poster-emblem is-svg">${getIconSvg(typeof createIcon !== 'undefined' ? createIcon : 'grass')}</div>
         </div>`;

    box.innerHTML = `
      <div class="inst-card ${hasCustomImg ? 'has-cover' : 'no-cover'} is-preview-card" style="${cardAccentVar}">
        <div class="inst-poster ${hasCustomImg ? 'poster-square' : 'poster-default'}">
          ${posterBg}
          <div class="inst-poster-scrim"></div>
          <div class="inst-poster-top">
            <span class="inst-poster-loader">${LOADER_ICONS[loader] || ''} ${esc(loader)} ${esc(ver)}</span>
            <span class="inst-poster-status is-ready">Новая</span>
          </div>
          <button type="button" class="inst-poster-play" tabindex="-1">
            <svg viewBox="0 0 24 24" fill="currentColor" stroke="none"><polygon points="6 4 20 12 6 20 6 4"/></svg>
            Играть
          </button>
        </div>
        <div class="inst-card-foot">
          <div class="inst-card-info">
            <div class="inst-name">${esc(rawName)}</div>
            <div class="inst-card-meta">${loader !== 'Vanilla' ? '0 мод. · ' : ''}Ещё не запускалась</div>
          </div>
          <div class="inst-card-actions">
            <span class="btn btn-ghost btn-icon" style="width:32px;height:32px;pointer-events:none;opacity:0.65;">
              <svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>
            </span>
          </div>
        </div>
      </div>`;
  }

  function populateCreateCopySettingsSelect() {
    const field = document.getElementById('copySettingsField');
    const sel = document.getElementById('createCopySettingsFrom');
    if (!field || !sel) return;
    const sources = ((state && state.instances) || []).filter(i => i.has_settings_files);
    if (!sources.length) {
      field.style.display = 'none';
      sel.innerHTML = `<option value="">Не переносить (чистая сборка)</option>`;
      syncCustomSelect(sel);
      return;
    }
    const prev = sel.value;
    field.style.display = 'block';
    sel.innerHTML = `<option value="">Не переносить (чистая сборка)</option>` + sources.map(inst =>
      `<option value="${esc(inst.id)}">${esc(inst.name)} (${esc(inst.loader)} ${esc(inst.version)})</option>`
    ).join('');
    if (prev && sources.some(i => i.id === prev)) sel.value = prev;
    syncCustomSelect(sel);
  }

  async function createInstance() {
    const name = document.getElementById('newInstName').value;
    const version = document.getElementById('newInstVersion').value;
    if (!version) { showToast('Выбери версию Minecraft', 'warn'); return; }
    const copySel = document.getElementById('createCopySettingsFrom');
    const copyFrom = copySel ? (copySel.value || '').trim() : '';
    state = await window.pywebview.api.create_instance(
      name, selectedLoader, version, createIcon, createColor, createCustomIconPath, copyFrom
    );
    document.getElementById('newInstName').value = '';
    createCustomIconPath = '';
    createCustomIconUri = '';
    if (copySel) {
      copySel.value = '';
      syncCustomSelect(copySel);
    }
    updateCreateCustomIconPreview();
    updateCreatePreview();
    renderAll();
    switchView('library');
    showToast(copyFrom ? 'Сборка создана (настройки перенесены)!' : 'Сборка создана!');
  }

