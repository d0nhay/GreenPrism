  // ---- Settings ----
  let settingsSaveTimeout = null;
  let settingsBadgeTimeout = null;
  let settingsSaveInFlight = false;
  let settingsSavePending = false;

  function showSettingsSavedBadge() {
    const badge = document.getElementById('settingsSavedBadge');
    if (!badge) return;
    badge.classList.add('visible');
    if (settingsBadgeTimeout) clearTimeout(settingsBadgeTimeout);
    settingsBadgeTimeout = setTimeout(() => {
      badge.classList.remove('visible');
    }, 1500);
  }

  function toggleDiscordRpc(enabled) {
    if (state) {
      state.discord_rpc = Boolean(enabled);
    }
  }

  function isAutoTranslateEnabled() {
    try {
      return localStorage.getItem('gp_auto_translate_mods') !== '0';
    } catch (_e) {
      return true;
    }
  }

  function toggleAutoTranslate(enabled) {
    try {
      localStorage.setItem('gp_auto_translate_mods', enabled ? '1' : '0');
    } catch (_e) {}
    showSettingsSavedBadge();
  }

  async function autoSaveSettings(immediate = false) {
    if (settingsSaveTimeout) {
      clearTimeout(settingsSaveTimeout);
      settingsSaveTimeout = null;
    }
    if (!immediate) {
      settingsSaveTimeout = setTimeout(() => {
        _doSaveSettings();
      }, 500);
      return;
    }
    await _doSaveSettings();
  }

  async function _doSaveSettings() {
    if (!window.pywebview || !window.pywebview.api || !window.pywebview.api.save_settings) return;
    if (settingsSaveInFlight) {
      settingsSavePending = true;
      return;
    }
    settingsSaveInFlight = true;
    try {
      do {
        settingsSavePending = false;
        const theme = document.documentElement.getAttribute('data-theme') || 'emerald';
        const glow = false;
        const frameless = true;
        const autoDeps = document.getElementById('setAutoDeps').checked;
        const hideOnLaunch = document.getElementById('setHideOnLaunch').checked;
        const discordRpc = document.getElementById('setDiscordRpc') ? document.getElementById('setDiscordRpc').checked : true;
        const cfKeyVal = document.getElementById('setCfKey') ? document.getElementById('setCfKey').value : '';
        const newState = await window.pywebview.api.save_settings(
          document.getElementById('setNick').value,
          document.getElementById('setRam').value,
          cfKeyVal,
          document.getElementById('setJava').value,
          document.getElementById('setMcDir').value,
          theme,
          glow,
          frameless,
          autoDeps,
          hideOnLaunch,
          discordRpc
        );
        if (!settingsSavePending) {
          state = newState;
          renderAll();
          showSettingsSavedBadge();
        }
      } while (settingsSavePending);
    } catch (e) {
      console.error('Settings save error:', e);
    } finally {
      settingsSaveInFlight = false;
    }
  }

  async function saveSettings() {
    await autoSaveSettings(true);
  }

  async function pickMcDir() {
    const folder = await window.pywebview.api.choose_mc_dir();
    if (folder) {
      document.getElementById('setMcDir').value = folder;
      autoSaveSettings(true);
    }
  }
  async function pickGlobalJava() {
    const file = await window.pywebview.api.choose_java_file();
    if (file) {
      document.getElementById('setJava').value = file;
      autoSaveSettings(true);
    }
  }

  // ---- Custom Background ----
  let currentBgUri = '';
  let appliedBgUri = null;
  let currentBgDim = 55;
  let currentBgBlur = 4; // stored in px (0..20), shown as 0..100%
  let currentBgPosX = 50;
  let currentBgPosY = 50;
  let currentBgScale = 100;
  let bgBlurRaf = null;

  function _parseClampedFloat(val, min, max, fallback) {
    const n = parseFloat(val);
    if (!Number.isFinite(n)) return fallback;
    return Math.max(min, Math.min(max, n));
  }

  function _blurPxToPct(px) {
    return Math.max(0, Math.min(100, Math.round((_parseClampedFloat(px, 0, 20, 4) / 20) * 100)));
  }

  function _blurPctToPx(pct) {
    return Math.round(_parseClampedFloat(pct, 0, 100, 20) * 0.2 * 100) / 100;
  }

  function updateBgPositionAndScaleUI() {
    const img = document.getElementById('customBgImg');
    const preview = document.getElementById('bgPreviewThumb');
    const posStr = `${currentBgPosX}% ${currentBgPosY}%`;
    const scaleRatio = currentBgScale / 100;

    if (img) {
      img.style.backgroundPosition = posStr;
      img.style.transformOrigin = posStr;
      img.style.transform = `scale(${(scaleRatio * 1.05).toFixed(4)})`;
    }
    if (preview) {
      preview.style.backgroundPosition = posStr;
    }
  }

  function applyCustomBackground(uri, dim, blur, posX, posY, scale) {
    currentBgUri = uri || '';
    if (dim !== undefined && dim !== null) currentBgDim = Math.round(_parseClampedFloat(dim, 0, 90, currentBgDim));
    if (blur !== undefined && blur !== null) currentBgBlur = _parseClampedFloat(blur, 0, 20, currentBgBlur);
    if (posX !== undefined && posX !== null) currentBgPosX = _parseClampedFloat(posX, 0, 100, currentBgPosX);
    if (posY !== undefined && posY !== null) currentBgPosY = _parseClampedFloat(posY, 0, 100, currentBgPosY);
    if (scale !== undefined && scale !== null) currentBgScale = _parseClampedFloat(scale, 100, 250, currentBgScale);

    if (state) {
      state.custom_bg_uri = currentBgUri;
      state.custom_bg_dim = currentBgDim;
      state.custom_bg_blur = currentBgBlur;
      state.custom_bg_pos_x = currentBgPosX;
      state.custom_bg_pos_y = currentBgPosY;
      state.custom_bg_scale = currentBgScale;
    }

    const root = document.getElementById('customBgRoot');
    const img = document.getElementById('customBgImg');
    const dimEl = document.getElementById('customBgDim');
    const preview = document.getElementById('bgPreviewThumb');
    const emptyHint = document.getElementById('bgEmptyHint');
    const cropBtn = document.getElementById('bgCropBtn');
    const resetBtn = document.getElementById('bgResetBtn');
    const slidersWrap = document.getElementById('bgSlidersWrap');
    const titleEl = document.getElementById('bgStatusTitle');
    const subEl = document.getElementById('bgStatusSub');
    const dimSlider = document.getElementById('bgDimSlider');
    const blurSlider = document.getElementById('bgBlurSlider');
    const dimLabel = document.getElementById('bgDimLabel');
    const blurLabel = document.getElementById('bgBlurLabel');

    const uriChanged = (currentBgUri !== appliedBgUri);
    appliedBgUri = currentBgUri;

    if (currentBgUri) {
      document.body.classList.add('has-custom-bg');
      if (root) root.style.display = 'block';
      if (img) {
        if (uriChanged) img.style.backgroundImage = `url("${currentBgUri}")`;
        img.style.filter = `blur(${currentBgBlur}px)`;
      }
      if (dimEl) {
        dimEl.style.backgroundColor = `rgba(0, 0, 0, ${currentBgDim / 100})`;
      }
      if (preview) {
        if (uriChanged) preview.style.backgroundImage = `url("${currentBgUri}")`;
        preview.classList.add('clickable');
      }
      if (emptyHint) emptyHint.style.display = 'none';
      if (cropBtn) cropBtn.style.display = 'inline-flex';
      if (resetBtn) resetBtn.style.display = 'inline-flex';
      if (slidersWrap) slidersWrap.style.display = 'block';
      if (titleEl) titleEl.textContent = 'Свой фон';
      if (subEl) subEl.textContent = 'Нажмите «Кадрировать» или на миниатюру, чтобы выбрать область';
    } else {
      document.body.classList.remove('has-custom-bg');
      if (root) root.style.display = 'none';
      if (img && uriChanged) img.style.backgroundImage = 'none';
      if (preview) {
        if (uriChanged) preview.style.backgroundImage = 'none';
        preview.classList.remove('clickable');
      }
      if (emptyHint) emptyHint.style.display = 'block';
      if (cropBtn) cropBtn.style.display = 'none';
      if (resetBtn) resetBtn.style.display = 'none';
      if (slidersWrap) slidersWrap.style.display = 'none';
      if (titleEl) titleEl.textContent = 'Стандартный фон';
      if (subEl) subEl.textContent = 'Картинка не выбрана (используется цвет темы)';
    }

    updateBgPositionAndScaleUI();

    if (dimSlider) {
      dimSlider.value = currentBgDim;
      dimSlider.style.setProperty('--pct', `${(currentBgDim / 90) * 100}%`);
    }
    if (dimLabel) dimLabel.textContent = `${currentBgDim}%`;

    const blurPct = _blurPxToPct(currentBgBlur);
    if (blurSlider) {
      blurSlider.value = blurPct;
      blurSlider.style.setProperty('--pct', `${blurPct}%`);
    }
    if (blurLabel) blurLabel.textContent = `${blurPct}%`;
  }

  function onBgDimInput(val) {
    currentBgDim = Math.round(_parseClampedFloat(val, 0, 90, currentBgDim));
    if (state) state.custom_bg_dim = currentBgDim;
    const dimEl = document.getElementById('customBgDim');
    if (dimEl) dimEl.style.backgroundColor = `rgba(0, 0, 0, ${currentBgDim / 100})`;
    const label = document.getElementById('bgDimLabel');
    if (label) label.textContent = `${currentBgDim}%`;
    const slider = document.getElementById('bgDimSlider');
    if (slider) slider.style.setProperty('--pct', `${(currentBgDim / 90) * 100}%`);
  }

  function onBgBlurInput(val) {
    const pct = Math.round(_parseClampedFloat(val, 0, 100, _blurPxToPct(currentBgBlur)));
    currentBgBlur = _blurPctToPx(pct);
    if (state) state.custom_bg_blur = currentBgBlur;
    const label = document.getElementById('bgBlurLabel');
    if (label) label.textContent = `${pct}%`;
    const slider = document.getElementById('bgBlurSlider');
    if (slider) slider.style.setProperty('--pct', `${pct}%`);
    if (!bgBlurRaf) {
      bgBlurRaf = requestAnimationFrame(() => {
        bgBlurRaf = null;
        const img = document.getElementById('customBgImg');
        if (img) img.style.filter = `blur(${currentBgBlur}px)`;
      });
    }
  }

  async function onBgSettingChange() {
    if (state) {
      state.custom_bg_dim = currentBgDim;
      state.custom_bg_blur = currentBgBlur;
      state.custom_bg_pos_x = currentBgPosX;
      state.custom_bg_pos_y = currentBgPosY;
      state.custom_bg_scale = currentBgScale;
    }
    if (window.pywebview && window.pywebview.api && window.pywebview.api.save_background_settings) {
      try {
        await window.pywebview.api.save_background_settings(
          currentBgDim,
          currentBgBlur,
          currentBgPosX,
          currentBgPosY,
          currentBgScale
        );
        showSettingsSavedBadge();
      } catch (_e) {}
    }
  }

  // ---- Discord-style Background Crop Modal ----
  const bgCrop = {
    open: false,
    bound: false,
    natW: 1600,
    natH: 900,
    stageW: 570,
    stageH: 330,
    frameW: 400,
    frameH: 250,
    coverW: 400,
    coverH: 250,
    zoom: 1,
    offsetX: 0,
    offsetY: 0,
  };

  function _bgCropMaxOffsets() {
    const imgW = bgCrop.coverW * bgCrop.zoom;
    const imgH = bgCrop.coverH * bgCrop.zoom;
    return {
      imgW,
      imgH,
      maxX: Math.max(0, (imgW - bgCrop.frameW) / 2),
      maxY: Math.max(0, (imgH - bgCrop.frameH) / 2),
    };
  }

  function _clampBgCropOffsets() {
    const { maxX, maxY } = _bgCropMaxOffsets();
    bgCrop.offsetX = Math.max(-maxX, Math.min(maxX, bgCrop.offsetX));
    bgCrop.offsetY = Math.max(-maxY, Math.min(maxY, bgCrop.offsetY));
  }

  function _renderBgCrop() {
    const img = document.getElementById('bgCropImg');
    const slider = document.getElementById('bgCropZoomSlider');
    const label = document.getElementById('bgCropZoomLabel');
    const { imgW, imgH } = _bgCropMaxOffsets();
    if (img) {
      const tx = bgCrop.stageW / 2 - imgW / 2 + bgCrop.offsetX;
      const ty = bgCrop.stageH / 2 - imgH / 2 + bgCrop.offsetY;
      img.style.width = `${imgW.toFixed(2)}px`;
      img.style.height = `${imgH.toFixed(2)}px`;
      img.style.transform = `translate3d(${tx.toFixed(2)}px, ${ty.toFixed(2)}px, 0)`;
    }
    const pctVal = Math.round(bgCrop.zoom * 100);
    if (slider) {
      slider.value = pctVal;
      slider.style.setProperty('--pct', `${((pctVal - 100) / 150) * 100}%`);
    }
    if (label) label.textContent = `${pctVal}%`;
  }

  function _layoutBgCrop(initFromState = false) {
    const stage = document.getElementById('bgCropStage');
    const frame = document.getElementById('bgCropFrame');
    if (!stage || !frame) return;
    const rect = stage.getBoundingClientRect();
    bgCrop.stageW = Math.max(200, rect.width || 570);
    bgCrop.stageH = Math.max(180, rect.height || 330);

    const winAspect = Math.max(1.2, Math.min(2.1, window.innerWidth / Math.max(1, window.innerHeight)));
    const padX = 64;
    const padY = 48;
    const maxFW = Math.max(140, bgCrop.stageW - padX);
    const maxFH = Math.max(100, bgCrop.stageH - padY);
    if (maxFW / maxFH > winAspect) {
      bgCrop.frameH = maxFH;
      bgCrop.frameW = maxFH * winAspect;
    } else {
      bgCrop.frameW = maxFW;
      bgCrop.frameH = maxFW / winAspect;
    }
    frame.style.width = `${bgCrop.frameW.toFixed(2)}px`;
    frame.style.height = `${bgCrop.frameH.toFixed(2)}px`;

    const natAspect = bgCrop.natW / Math.max(1, bgCrop.natH);
    const frameAspect = bgCrop.frameW / Math.max(1, bgCrop.frameH);
    if (natAspect > frameAspect) {
      bgCrop.coverH = bgCrop.frameH;
      bgCrop.coverW = bgCrop.frameH * natAspect;
    } else {
      bgCrop.coverW = bgCrop.frameW;
      bgCrop.coverH = bgCrop.frameW / natAspect;
    }

    if (initFromState) {
      bgCrop.zoom = _parseClampedFloat(currentBgScale, 100, 250, 100) / 100;
      const { maxX, maxY } = _bgCropMaxOffsets();
      bgCrop.offsetX = (0.5 - _parseClampedFloat(currentBgPosX, 0, 100, 50) / 100) * 2 * maxX;
      bgCrop.offsetY = (0.5 - _parseClampedFloat(currentBgPosY, 0, 100, 50) / 100) * 2 * maxY;
    }
    _clampBgCropOffsets();
    _renderBgCrop();
  }

  function _bindBgCropStage() {
    if (bgCrop.bound) return;
    const stage = document.getElementById('bgCropStage');
    if (!stage) return;
    bgCrop.bound = true;

    let dragging = false;
    let pointerId = null;
    let startX = 0;
    let startY = 0;
    let startOffX = 0;
    let startOffY = 0;

    stage.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 && e.pointerType === 'mouse') return;
      dragging = true;
      pointerId = e.pointerId;
      startX = e.clientX;
      startY = e.clientY;
      startOffX = bgCrop.offsetX;
      startOffY = bgCrop.offsetY;
      stage.classList.add('dragging');
      try { stage.setPointerCapture(pointerId); } catch (_e) {}
      e.preventDefault();
    });

    stage.addEventListener('pointermove', (e) => {
      if (!dragging || e.pointerId !== pointerId) return;
      bgCrop.offsetX = startOffX + (e.clientX - startX);
      bgCrop.offsetY = startOffY + (e.clientY - startY);
      _clampBgCropOffsets();
      _renderBgCrop();
    });

    const endDrag = (e) => {
      if (!dragging || (pointerId !== null && e.pointerId !== pointerId)) return;
      dragging = false;
      stage.classList.remove('dragging');
      try { stage.releasePointerCapture(pointerId); } catch (_e) {}
      pointerId = null;
    };
    stage.addEventListener('pointerup', endDrag);
    stage.addEventListener('pointercancel', endDrag);

    stage.addEventListener('wheel', (e) => {
      e.preventDefault();
      const step = e.deltaY < 0 ? 5 : -5;
      const curPct = Math.round(bgCrop.zoom * 100);
      onBgCropZoomInput(Math.max(100, Math.min(250, curPct + step)));
    }, { passive: false });

    window.addEventListener('resize', () => {
      if (bgCrop.open) _layoutBgCrop(false);
    });
  }

  function openBgCropModal() {
    if (!currentBgUri) return;
    const modal = document.getElementById('bgCropModal');
    const img = document.getElementById('bgCropImg');
    if (!modal || !img) return;
    _bindBgCropStage();
    bgCrop.open = true;
    modal.classList.add('open');

    const startLayout = () => {
      if (!bgCrop.open) return;
      if (img.naturalWidth > 0 && img.naturalHeight > 0) {
        bgCrop.natW = img.naturalWidth;
        bgCrop.natH = img.naturalHeight;
      }
      _layoutBgCrop(true);
    };

    if (img.getAttribute('src') !== currentBgUri) {
      img.onload = () => requestAnimationFrame(startLayout);
      img.src = currentBgUri;
    } else if (img.complete && img.naturalWidth > 0) {
      requestAnimationFrame(startLayout);
    } else {
      img.onload = () => requestAnimationFrame(startLayout);
    }
  }

  function closeBgCropModal() {
    bgCrop.open = false;
    const modal = document.getElementById('bgCropModal');
    if (modal) modal.classList.remove('open');
  }

  function onBgCropZoomInput(val) {
    const oldZoom = bgCrop.zoom || 1;
    const newZoom = _parseClampedFloat(val, 100, 250, 100) / 100;
    const ratio = newZoom / oldZoom;
    bgCrop.zoom = newZoom;
    bgCrop.offsetX *= ratio;
    bgCrop.offsetY *= ratio;
    _clampBgCropOffsets();
    _renderBgCrop();
  }

  function resetBgCropModal() {
    bgCrop.zoom = 1;
    bgCrop.offsetX = 0;
    bgCrop.offsetY = 0;
    _clampBgCropOffsets();
    _renderBgCrop();
  }

  async function applyBgCropModal() {
    const { maxX, maxY } = _bgCropMaxOffsets();
    currentBgPosX = maxX > 0.001
      ? Math.max(0, Math.min(100, Math.round((0.5 - bgCrop.offsetX / (2 * maxX)) * 1000) / 10))
      : 50;
    currentBgPosY = maxY > 0.001
      ? Math.max(0, Math.min(100, Math.round((0.5 - bgCrop.offsetY / (2 * maxY)) * 1000) / 10))
      : 50;
    currentBgScale = Math.max(100, Math.min(250, Math.round(bgCrop.zoom * 100)));
    updateBgPositionAndScaleUI();
    closeBgCropModal();
    await onBgSettingChange();
    showToast('Положение фона сохранено');
  }

  async function selectCustomBackground() {
    if (!window.pywebview || !window.pywebview.api) return;
    try {
      const res = await window.pywebview.api.select_background_image();
      if (res && res.ok && res.bg_uri) {
        applyCustomBackground(
          res.bg_uri,
          res.dim ?? currentBgDim,
          res.blur ?? currentBgBlur,
          res.pos_x ?? 50,
          res.pos_y ?? 50,
          res.scale ?? 100
        );
        openBgCropModal();
      } else if (res && res.error) {
        showToast(res.error, 'warn');
      }
    } catch (e) {
      showToast('Ошибка выбора фона: ' + e, 'error');
    }
  }

  async function resetCustomBackground() {
    if (!window.pywebview || !window.pywebview.api) return;
    try {
      const res = await window.pywebview.api.reset_background_image();
      if (res && res.ok) {
        closeBgCropModal();
        applyCustomBackground('', currentBgDim, currentBgBlur, 50, 50, 100);
        showToast('Кастомный фон сброшен');
      }
    } catch (e) {
      showToast('Ошибка сброса фона: ' + e, 'error');
    }
  }

