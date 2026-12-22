  /* ---------------- Universal Drag & Drop and Modpack Importer ---------------- */
  let dndCounter = 0;

  function isFileDragEvent(e) {
    const dt = e && e.dataTransfer;
    if (!dt || !dt.types) return false;
    return Array.from(dt.types).includes('Files');
  }

  window.addEventListener('dragenter', (e) => {
    if (!isFileDragEvent(e)) return;
    e.preventDefault();
    dndCounter++;
    const ov = document.getElementById('dropOverlay');
    if (ov) ov.classList.add('active');
  });

  window.addEventListener('dragover', (e) => {
    if (!isFileDragEvent(e)) return;
    e.preventDefault();
    if (e.dataTransfer) {
      e.dataTransfer.dropEffect = 'copy';
    }
  });

  window.addEventListener('dragleave', (e) => {
    if (!isFileDragEvent(e)) return;
    e.preventDefault();
    dndCounter--;
    if (dndCounter <= 0) {
      dndCounter = 0;
      const ov = document.getElementById('dropOverlay');
      if (ov) ov.classList.remove('active');
    }
  });

  window.addEventListener('drop', (e) => {
    dndCounter = 0;
    const ov = document.getElementById('dropOverlay');
    if (ov) ov.classList.remove('active');
    if (!isFileDragEvent(e) || !e.dataTransfer.files || !e.dataTransfer.files.length) return;
    e.preventDefault();
  });

  let currentRawZipInfo = null;
  let rawZipSelectedLoader = 'Fabric';

  window.onRawZipDetected = function(info) {
    currentRawZipInfo = info;
    const modal = document.getElementById('rawZipModal');
    if (!modal) return;

    document.getElementById('rawZipName').value = info.default_name || 'Сборка';
    rawZipSelectedLoader = info.detected_loader || 'Fabric';
    selectRawZipLoader(rawZipSelectedLoader);

    const hintEl = document.getElementById('rawZipFoldersHint');
    if (hintEl && Array.isArray(info.folders)) {
      hintEl.innerHTML = info.folders.map(f => {
        let label = f;
        if (f === 'mods' && info.mods_count) label += ` (${info.mods_count} шт.)`;
        return `<span class="drop-badge">📁 ${esc(label)}</span>`;
      }).join('');
    }

    populateRawZipVersions(info.detected_version);
    modal.classList.add('open');
  };

  function selectRawZipLoader(loader) {
    rawZipSelectedLoader = loader;
    document.querySelectorAll('#rawZipLoaderPills .pill').forEach(btn => {
      btn.classList.toggle('active', btn.getAttribute('data-rzloader') === loader);
    });
    populateRawZipVersions(currentRawZipInfo ? currentRawZipInfo.detected_version : null);
  }

  function populateRawZipVersions(preferVer) {
    const sel = document.getElementById('rawZipVersion');
    if (!sel || !state || !state.versions) return;
    const rawList = state.versions[rawZipSelectedLoader] || state.versions.Vanilla || [];
    const vlist = rawList
      .map(v => (typeof v === 'object' && v !== null) ? String(v.id || '') : String(v || ''))
      .filter(Boolean);
    sel.innerHTML = vlist.map(v => `<option value="${esc(v)}" ${v === preferVer ? 'selected' : ''}>${esc(v)}</option>`).join('');
    if (!sel.value && vlist.length > 0) sel.value = vlist[0];
    syncCustomSelect('rawZipVersion');
  }

  function closeRawZipModal() {
    currentRawZipInfo = null;
    const modal = document.getElementById('rawZipModal');
    if (modal) modal.classList.remove('open');
  }

  async function confirmRawZipImport() {
    if (!currentRawZipInfo) return;
    const name = (document.getElementById('rawZipName').value || '').trim() || currentRawZipInfo.default_name;
    const version = document.getElementById('rawZipVersion').value;
    const btn = document.getElementById('rawZipSubmitBtn');
    if (btn) {
      btn.disabled = true;
      btn.textContent = 'Распаковка...';
    }

    const zipPath = currentRawZipInfo.path;
    const rootPrefix = currentRawZipInfo.root_prefix || '';
    closeRawZipModal();
    if (btn) {
      btn.disabled = false;
      btn.textContent = 'Создать и распаковать';
    }

    showToast('Распаковка сборки в фоновом режиме...');
    const res = await window.pywebview.api.finish_raw_zip_import(zipPath, name, rawZipSelectedLoader, version, rootPrefix);
    if (res && res.ok) {
      state = res.state;
      renderAll();
      openInstanceDetail(res.inst_id);
    } else if (res && res.error) {
      showToast(res.error, 'error');
    }
  }

  let lastSkippedInstId = null;

  window.onCurseForgeSkippedMods = function(instId, packName, skippedMods) {
    lastSkippedInstId = instId;
    const modal = document.getElementById('skippedModsModal');
    if (!modal) return;

    document.getElementById('skippedPackName').textContent = packName || 'CurseForge';
    const listEl = document.getElementById('skippedModsList');
    if (listEl) {
      listEl.innerHTML = (skippedMods || []).map(m => `
        <div class="skipped-mod-row">
          <span style="font-size:12.5px;font-weight:650;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:280px;" title="${esc(m.name)}">${esc(m.name)}</span>
          <button type="button" class="btn btn-ghost" style="padding:4px 10px;font-size:11.5px;" onclick="window.pywebview.api.open_url('${esc(m.url)}')">
            Скачать ↗
          </button>
        </div>
      `).join('');
    }

    modal.classList.add('open');
  };

  function closeSkippedModsModal() {
    const modal = document.getElementById('skippedModsModal');
    if (modal) modal.classList.remove('open');
  }

  function openSkippedModsFolder() {
    if (lastSkippedInstId) {
      window.pywebview.api.open_instance_folder(lastSkippedInstId, 'mods');
    }
  }

  async function importArchiveFromFileDialog() {
    const res = await window.pywebview.api.import_archive_dialog();
    if (!res || res.cancelled) return;
    if (!res.ok) {
      showToast(res.error || 'Ошибка открытия диалога', 'error');
    } else {
      showToast('Анализ архива сборки...');
    }
  }

  /* ---------------- GreenPrism Rescue (Crash Analyzer Modal) ---------------- */
  let currentRescueReport = null;
  let currentRescueMclogsUrl = '';

  window.triggerCrashRescue = async function() {
    try {
      if (!window.pywebview || !window.pywebview.api || !window.pywebview.api.get_last_crash_report) return;
      const rep = await window.pywebview.api.get_last_crash_report();
      if (rep) window.onCrashRescue(rep);
    } catch (e) {
      console.error('Crash Rescue fetch error:', e);
    }
  };

  window.onCrashRescue = function(report) {
    if (!report) return;
    currentRescueReport = report;
    currentRescueMclogsUrl = '';

    const modal = document.getElementById('rescueModal');
    if (!modal) return;

    const iconWrap = document.getElementById('rescueIconWrap');
    if (iconWrap) iconWrap.classList.toggle('warn', report.severity === 'warn');

    document.getElementById('rescueExitCode').textContent = `Код ${report.exit_code}`;
    const instLabel = String(report.inst_name || 'Сборка').trim();
    const envLabel = `${report.loader || ''} ${report.version || ''}`.trim();
    const subParts = [instLabel];
    if (envLabel && envLabel.toLowerCase() !== instLabel.toLowerCase()) {
      subParts.push(envLabel);
    }
    if (report.crash_report_file) subParts.push(report.crash_report_file);
    document.getElementById('rescueMetaSub').textContent = subParts.join(' • ');

    document.getElementById('rescueTitle').textContent = report.title || 'Игра завершилась с ошибкой';
    document.getElementById('rescueDetail').textContent = report.detail || '';

    const culpritWrap = document.getElementById('rescueCulpritWrap');
    const files = Array.isArray(report.culprit_files) ? report.culprit_files : [];
    if (files.length) {
      culpritWrap.style.display = 'flex';
      culpritWrap.style.flexWrap = 'wrap';
      culpritWrap.style.gap = '6px';
      culpritWrap.innerHTML = files.map(fn => `<span class="rescue-file-chip" title="${esc(fn)}">${esc(fn)}</span>`).join('');
    } else {
      culpritWrap.style.display = 'none';
      culpritWrap.innerHTML = '';
    }

    const errEl = document.getElementById('rescuePrimaryErr');
    if (report.primary_error) {
      errEl.textContent = report.primary_error;
      errEl.style.display = 'block';
    } else {
      errEl.textContent = '';
      errEl.style.display = 'none';
    }

    const primaryBtn = document.getElementById('rescuePrimaryBtn');
    const relaunchBtn = document.getElementById('rescueRelaunchBtn');
    const act = report.action || null;
    if (act && act.label) {
      primaryBtn.style.display = 'inline-flex';
      primaryBtn.disabled = false;
      primaryBtn.textContent = act.label;
    } else {
      primaryBtn.style.display = 'none';
    }
    relaunchBtn.style.display = 'none';

    const logBox = document.getElementById('rescueLogExcerpt');
    const toggleBtn = document.getElementById('rescueToggleLogBtn');
    logBox.textContent = report.excerpt || report.primary_error || 'Фрагмент лога недоступен.';
    logBox.classList.remove('open');
    toggleBtn.textContent = 'Показать кусок лога';

    const mcRow = document.getElementById('rescueMclogsRow');
    const mcBtn = document.getElementById('rescueMclogsBtn');
    mcRow.classList.remove('open');
    mcBtn.disabled = false;
    mcBtn.textContent = 'Залить лог на mclo.gs';

    modal.classList.add('open');
  };

  function closeRescueModal() {
    const modal = document.getElementById('rescueModal');
    if (modal) modal.classList.remove('open');
  }

  function toggleRescueLog() {
    const logBox = document.getElementById('rescueLogExcerpt');
    const btn = document.getElementById('rescueToggleLogBtn');
    if (!logBox || !btn) return;
    const opened = logBox.classList.toggle('open');
    btn.textContent = opened ? 'Скрыть кусок лога' : 'Показать кусок лога';
  }

  async function runRescuePrimaryAction() {
    const rep = currentRescueReport;
    if (!rep || !rep.action) return;
    const act = rep.action;
    const btn = document.getElementById('rescuePrimaryBtn');
    const relaunchBtn = document.getElementById('rescueRelaunchBtn');

    if (act.type === 'increase_ram') {
      btn.disabled = true;
      btn.textContent = 'Применение...';
      try {
        const res = await window.pywebview.api.rescue_increase_ram_and_relaunch(rep.inst_id, act.new_ram_mb);
        if (res && res.state) { state = res.state; renderAll(); }
        if (res && res.ok) {
          closeRescueModal();
          showToast(`RAM увеличена до ${Math.round((res.ram_mb || act.new_ram_mb) / 1024 * 10) / 10} ГБ, запуск игры...`);
        } else {
          btn.disabled = false;
          btn.textContent = act.label;
          showToast((res && res.error) || 'Не удалось обновить RAM', 'error');
        }
      } catch (e) {
        btn.disabled = false;
        btn.textContent = act.label;
        showToast('Ошибка: ' + e, 'error');
      }
      return;
    }

    if (act.type === 'disable_mod') {
      btn.disabled = true;
      btn.textContent = 'Отключение...';
      try {
        const res = await window.pywebview.api.rescue_disable_mods(rep.inst_id, act.filenames || []);
        if (res && res.state) { state = res.state; renderAll(); }
        if (res && res.ok) {
          btn.textContent = 'Отключено (.disabled)';
          relaunchBtn.style.display = 'inline-flex';
          showToast(`Отключено: ${(res.disabled || []).join(', ')}`);
          if (detailInstId === rep.inst_id && detailTab === 'mod') {
            loadDetailContent();
          }
        } else {
          btn.disabled = false;
          btn.textContent = act.label;
          showToast((res && res.errors && res.errors[0]) || 'Не удалось отключить файл', 'error');
        }
      } catch (e) {
        btn.disabled = false;
        btn.textContent = act.label;
        showToast('Ошибка: ' + e, 'error');
      }
      return;
    }

    if (act.type === 'search_modrinth') {
      closeRescueModal();
      browseContentType = 'mod';
      currentPlatform = 'Modrinth';
      switchView('mods');
      const sel = document.getElementById('targetInstanceSelect');
      if (sel && rep.inst_id) {
        sel.value = rep.inst_id;
        syncCustomSelect('targetInstanceSelect');
      }
      const inp = document.getElementById('searchInput');
      if (inp) inp.value = act.query || '';
      runSearch(true);
      return;
    }

    if (act.type === 'open_jvm_args') {
      closeRescueModal();
      if (rep.inst_id) {
        openEditModal(rep.inst_id);
        setEditModalTab('launch');
      }
      return;
    }

    if (act.type === 'open_settings') {
      closeRescueModal();
      switchView('settings');
      return;
    }

    if (act.type === 'open_mods') {
      closeRescueModal();
      if (rep.inst_id) {
        openInstanceDetail(rep.inst_id);
        setDetailTab('mod');
      }
      return;
    }

    if (act.type === 'open_logs') {
      closeRescueModal();
      if (rep.inst_id) {
        openInstanceDetail(rep.inst_id);
        setDetailTab('logs');
      }
      return;
    }

    if (act.type === 'repair_instance') {
      closeRescueModal();
      if (rep.inst_id) {
        showToast('Перепроверка файлов сборки...');
        launchInst(rep.inst_id, true);
      }
    }
  }

  function rescueRelaunch() {
    const rep = currentRescueReport;
    closeRescueModal();
    if (rep && rep.inst_id) {
      launchInst(rep.inst_id, false);
    }
  }

  async function uploadRescueMclogs() {
    const rep = currentRescueReport;
    const btn = document.getElementById('rescueMclogsBtn');
    if (!btn) return;
    btn.disabled = true;
    btn.textContent = 'Загрузка...';
    try {
      const res = await window.pywebview.api.rescue_upload_mclogs(rep ? rep.inst_id : null);
      if (res && res.ok && res.url) {
        currentRescueMclogsUrl = res.url;
        const urlEl = document.getElementById('rescueMclogsUrl');
        const rowEl = document.getElementById('rescueMclogsRow');
        if (urlEl) urlEl.textContent = res.url;
        if (rowEl) rowEl.classList.add('open');

        let copied = false;
        try {
          await navigator.clipboard.writeText(res.url);
          copied = true;
        } catch (_e) {
          try {
            const ta = document.createElement('textarea');
            ta.value = res.url;
            ta.style.position = 'fixed';
            ta.style.opacity = '0';
            document.body.appendChild(ta);
            ta.select();
            copied = document.execCommand('copy');
            ta.remove();
          } catch (_e2) {}
        }
        btn.textContent = 'Загружено';
        showToast(copied ? 'Ссылка mclo.gs скопирована в буфер обмена' : 'Лог загружен на mclo.gs');
      } else {
        btn.disabled = false;
        btn.textContent = 'Залить лог на mclo.gs';
        showToast((res && res.error) || 'Не удалось загрузить лог', 'error');
      }
    } catch (e) {
      btn.disabled = false;
      btn.textContent = 'Залить лог на mclo.gs';
      showToast('Ошибка загрузки: ' + e, 'error');
    }
  }

  function openRescueMclogsUrl() {
    if (currentRescueMclogsUrl && window.pywebview && window.pywebview.api) {
      window.pywebview.api.open_url(currentRescueMclogsUrl);
    }
  }

  if (window.pywebview) initApp();
  else window.addEventListener('pywebviewready', initApp);
