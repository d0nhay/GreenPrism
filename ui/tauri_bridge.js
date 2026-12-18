// GreenPrism Rust + Tauri v2 bridge for the existing pywebview frontend.
(function () {
  if (window.__GP_TAURI_BRIDGE__) return;
  window.__GP_TAURI_BRIDGE__ = true;

  function getInvoke() {
    if (window.__TAURI__ && window.__TAURI__.core && typeof window.__TAURI__.core.invoke === 'function') {
      return window.__TAURI__.core.invoke;
    }
    if (window.__TAURI__ && typeof window.__TAURI__.invoke === 'function') {
      return window.__TAURI__.invoke;
    }
    return null;
  }

  function callApi(method, args) {
    const invoke = getInvoke();
    if (!invoke) {
      return Promise.reject(new Error('Tauri IPC not available for ' + method));
    }
    return invoke('api_dispatch', { method: String(method), args: Array.isArray(args) ? args : [] });
  }

  const apiProxy = new Proxy({}, {
    get(_target, prop) {
      if (typeof prop !== 'string') return undefined;
      if (prop === 'then' || prop === 'toJSON') return undefined;
      return function (...args) {
        return callApi(prop, args);
      };
    },
    has() {
      return true;
    }
  });

  window.pywebview = {
    api: apiProxy,
    platform: 'tauri'
  };

  function safeToast(text, kind) {
    if (typeof window.showToast === 'function') {
      window.showToast(text, kind);
    } else if (typeof showToast === 'function') {
      showToast(text, kind);
    }
  }

  function dispatchGpEvent(evt) {
    const data = (evt && evt.payload) || evt || {};
    const kind = data.event;
    const p = data.payload;
    try {
      switch (kind) {
        case 'status':
          if (typeof window.onStatusUpdate === 'function' && p) {
            window.onStatusUpdate(p.text, p.progress, p.active);
          }
          break;
        case 'log':
          if (typeof window.onLogLine === 'function' && p) {
            window.onLogLine(p.inst_id, p.line);
          }
          break;
        case 'state':
          if (typeof window.onStateChanged === 'function') {
            window.onStateChanged();
          }
          break;
        case 'versions':
          if (typeof window.onVersionsLoaded === 'function') {
            window.onVersionsLoaded(p);
          }
          break;
        case 'dl_speed':
          if (typeof window.onDownloadSpeed === 'function') {
            window.onDownloadSpeed(p);
          }
          break;
        case 'window_max':
          if (typeof window.onWindowStateChanged === 'function') {
            window.onWindowStateChanged(Boolean(p));
          }
          break;
        case 'resize_end':
          if (typeof window.onResizeEnd === 'function') {
            window.onResizeEnd();
          }
          break;
        case 'raw_zip':
          if (typeof window.onRawZipDetected === 'function') {
            window.onRawZipDetected(p);
          }
          break;
        case 'cf_skipped':
          if (typeof window.onCurseForgeSkippedMods === 'function' && p) {
            window.onCurseForgeSkippedMods(p.inst_id, p.pack_name, p.skipped);
          }
          break;
        case 'crash_rescue':
          if (typeof window.triggerCrashRescue === 'function') {
            window.triggerCrashRescue();
          }
          break;
        case 'toast':
          if (p) safeToast(p.text, p.kind);
          break;
        case 'archive_imported':
          if (typeof window.onStateChanged === 'function') {
            window.onStateChanged();
          }
          if (p && p.message) {
            safeToast(p.message);
          }
          if (p && p.inst_id) {
            if (typeof window.openInstanceDetail === 'function') {
              window.openInstanceDetail(p.inst_id);
            } else if (typeof openInstanceDetail === 'function') {
              openInstanceDetail(p.inst_id);
            }
          }
          break;
        default:
          break;
      }
    } catch (err) {
      console.error('[gp-event]', kind, err);
    }
  }

  let listenerRegistered = false;
  function registerEventListener() {
    if (listenerRegistered) return;
    if (window.__TAURI__ && window.__TAURI__.event && typeof window.__TAURI__.event.listen === 'function') {
      listenerRegistered = true;
      window.__TAURI__.event.listen('gp-event', dispatchGpEvent).catch((e) => {
        console.error('Failed to subscribe gp-event:', e);
        listenerRegistered = false;
      });
    } else {
      setTimeout(registerEventListener, 25);
    }
  }
  registerEventListener();
})();
