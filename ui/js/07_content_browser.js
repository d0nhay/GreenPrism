  // ---- Content Browser ----
  let browseViewMode = (function() {
    try {
      const saved = localStorage.getItem('greenprism_browse_view');
      return (saved === 'grid2' || saved === 'grid3') ? saved : 'list';
    } catch (_e) {
      return 'list';
    }
  })();

  function applyBrowseViewMode() {
    const isGrid = browseViewMode === 'grid2' || browseViewMode === 'grid3';
    ['modsResults', 'mpResults'].forEach(id => {
      const el = document.getElementById(id);
      if (!el) return;
      el.classList.toggle('is-grid', isGrid);
      el.classList.toggle('cols-2', browseViewMode === 'grid2');
      el.classList.toggle('cols-3', browseViewMode === 'grid3');
    });
    document.querySelectorAll('.browse-view-pills button[data-bview]').forEach(b => {
      b.classList.toggle('active', b.dataset.bview === browseViewMode);
    });
  }

  function setBrowseViewMode(mode) {
    browseViewMode = (mode === 'grid2' || mode === 'grid3') ? mode : 'list';
    try {
      localStorage.setItem('greenprism_browse_view', browseViewMode);
    } catch (_e) {}
    applyBrowseViewMode();
  }

  function populateTargetSelect(preferId) {
    const sel = document.getElementById('targetInstanceSelect');
    const prev = preferId || sel.value;
    const eligible = browseContentType === 'mod'
      ? (state.instances || []).filter(i => i.loader !== 'Vanilla')
      : (state.instances || []);

    if (!eligible.length) {
      sel.innerHTML = `<option value="">${browseContentType === 'mod' ? 'Нет сборок с модами (Fabric/Quilt/Forge/NeoForge)' : 'Нет сборок'}</option>`;
      syncCustomSelect(sel);
      return;
    }
    sel.innerHTML = eligible.map(i => `<option value="${esc(i.id)}">${esc(i.name)} (${esc(i.loader)} ${esc(i.version)})</option>`).join('');
    if (eligible.some(i => i.id === prev)) sel.value = prev;
    syncCustomSelect(sel);
  }

  function setPlatform(plat) {
    currentPlatform = plat;
    const isCF = plat === 'CurseForge';
    document.getElementById('platMR').className = isCF ? '' : 'active-mr';
    document.getElementById('platCF').className = isCF ? 'active-cf' : '';
    document.getElementById('searchBtn').className = 'btn ' + (isCF ? 'btn-cf' : 'btn-primary');
    setAmbient(isCF ? '#f16436' : null);
    updateTitlebarBreadcrumb();
    runSearch(true);
  }

  function contentCardHtml(m, idx, btnClass, animIdx) {
    const installed = Boolean(m.installed);
    return `
      <div class="mod-card mod-card-clickable" style="animation-delay:${Math.min(animIdx * 24, 220)}ms;" onclick="openProjectModal(${idx})">
        ${m.icon_url
          ? `<img class="mod-icon" src="${esc(m.icon_url)}" loading="lazy" alt="" />`
          : `<div class="mod-icon">${esc((m.title[0] || 'M').toUpperCase())}</div>`}
        <div class="mod-info">
          <div class="mod-title-line">
            <span class="mod-title">${esc(m.title)}</span>
            <span class="mod-installed-pill" id="modPill-${idx}" style="${installed ? '' : 'display:none;'}">✓ Установлено</span>
            <span class="mod-stat">by ${esc(m.author)}</span>
            <span class="mod-stat">
              <svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>
              ${fmtNum(m.downloads)}
            </span>
          </div>
          <div class="mod-desc">${esc(m.description)}</div>
        </div>
        <div class="mod-action" onclick="event.stopPropagation()">
          <button class="btn btn-ghost btn-icon" title="Открыть страницу" onclick="window.pywebview.api.open_url('${esc(m.web_url)}')">
            <svg viewBox="0 0 24 24" fill="none" stroke-width="2"><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/><polyline points="15 3 21 3 21 9"/><line x1="10" y1="14" x2="21" y2="3"/></svg>
          </button>
          <button class="btn btn-ghost" style="padding:9px 11px;font-size:12.5px;" title="Выбрать конкретную версию" onclick="openVersionsModal(${idx})">
            <svg viewBox="0 0 24 24" fill="none" stroke-width="2"><line x1="8" y1="6" x2="21" y2="6"/><line x1="8" y1="12" x2="21" y2="12"/><line x1="8" y1="18" x2="21" y2="18"/><line x1="3" y1="6" x2="3.01" y2="6"/><line x1="3" y1="12" x2="3.01" y2="12"/><line x1="3" y1="18" x2="3.01" y2="18"/></svg>
            Версии
          </button>
          <button class="btn ${installed ? 'btn-ghost is-installed' : btnClass} btn-install" ${installed ? 'disabled' : ''} id="modBtn-${idx}" onclick="installItem(${idx})">
            ${installed ? '✓ Установлено' : 'Установить'}
          </button>
        </div>
      </div>
    `;
  }

  function updateResultsMeta() {
    const meta = document.getElementById('resultsMeta');
    const wrap = document.getElementById('loadMoreWrap');
    const btn = document.getElementById('loadMoreBtn');
    if (!lastSearchItems.length) {
      meta.style.display = 'none';
      wrap.style.display = 'none';
      return;
    }
    meta.style.display = 'flex';
    const label = CONTENT_LABELS[browseContentType].plural;
    document.getElementById('resultsCountText').textContent =
      `Показано ${lastSearchItems.length} из ${searchTotal.toLocaleString('ru-RU')} ${label}`;
    wrap.style.display = searchHasMore ? 'flex' : 'none';
    btn.disabled = searchLoading;
    btn.textContent = searchLoading ? 'Загрузка...' : 'Загрузить ещё';
  }

  // ---- Sticky Search Bar Tracker ----
  let _stickySearchBound = false;
  function initStickySearchBars() {
    if (_stickySearchBound) return;
    const mainEl = document.querySelector('main');
    if (!mainEl) return;
    _stickySearchBound = true;
    const update = () => {
      const stuck = mainEl.scrollTop > 36;
      const b1 = document.getElementById('modsSearchBar');
      const b2 = document.getElementById('mpSearchBar');
      if (b1) b1.classList.toggle('is-stuck', stuck);
      if (b2) b2.classList.toggle('is-stuck', stuck);
    };
    mainEl.addEventListener('scroll', update, { passive: true });
    update();
  }
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initStickySearchBars);
  } else {
    initStickySearchBars();
  }

  // ---- Smart T9 / Autocomplete Search & Live Debounced Filtering ----
  const RU_EN_LAYOUT_MAP = {
    'й':'q','ц':'w','у':'e','к':'r','е':'t','н':'y','г':'u','ш':'i','щ':'o','з':'p','х':'[','ъ':']',
    'ф':'a','ы':'s','в':'d','а':'f','п':'g','р':'h','о':'j','л':'k','д':'l','ж':';','э':"'",
    'я':'z','ч':'x','с':'c','м':'v','и':'b','т':'n','ь':'m','б':',','ю':'.','ё':'`',
  };
  function fixRuEnLayout(str) {
    let changed = false;
    let out = '';
    for (const ch of String(str || '').toLowerCase()) {
      if (RU_EN_LAYOUT_MAP[ch]) {
        out += RU_EN_LAYOUT_MAP[ch];
        changed = true;
      } else {
        out += ch;
      }
    }
    return { text: out, changed };
  }

  const SEARCH_SUGGEST_DICT = {
    mod: [
      { q: 'Sodium', desc: 'Максимальный FPS и оптимизация рендера', aliases: ['фпс', 'fps', 'оптимизация', 'содиум', 'render'] },
      { q: 'Iris Shaders', desc: 'Поддержка шейдеров для Sodium', aliases: ['шейдеры', 'shaders', 'ирис', 'optifine'] },
      { q: 'Lithium', desc: 'Оптимизация физики и логики игры', aliases: ['фпс', 'оптимизация', 'литий', 'tps'] },
      { q: 'Entity Culling', desc: 'Не рендерить невидимых мобов и блоки', aliases: ['фпс', 'куллинг', 'энтити', 'оптимизация'] },
      { q: 'FerriteCore', desc: 'Снижение потребления оперативной памяти', aliases: ['ram', 'озу', 'память', 'феррит', 'оптимизация'] },
      { q: 'ImmediatelyFast', desc: 'Ускорение интерфейса, текста и мобов', aliases: ['фпс', 'оптимизация', 'gui'] },
      { q: 'Create', desc: 'Механизмы, шестерёнки, поезда и заводы', aliases: ['криэйт', 'креат', 'механизмы', 'заводы', 'поезда'] },
      { q: "Xaero's Minimap", desc: 'Удобная миникарта и вейпоинты', aliases: ['миникарта', 'карта', 'map', 'minimap', 'вейпоинт', 'ксаеро'] },
      { q: 'JourneyMap', desc: 'Карта мира в реальном времени', aliases: ['карта', 'миникарта', 'map', 'джорни'] },
      { q: 'JEI', desc: 'Just Enough Items — просмотр рецептов', aliases: ['рецепты', 'крафты', 'предметы', 'nei', 'rei', 'emi'] },
      { q: 'REI', desc: 'Roughly Enough Items — рецепты (Fabric)', aliases: ['рецепты', 'крафты', 'jei'] },
      { q: 'EMI', desc: 'Современный просмотрщик рецептов и крафтов', aliases: ['рецепты', 'крафты', 'jei', 'rei'] },
      { q: 'Mod Menu', desc: 'Меню списка установленных модов', aliases: ['меню', 'моды', 'настройки'] },
      { q: 'Cloth Config API', desc: 'Библиотека конфигов для модов', aliases: ['конфиг', 'библиотека', 'api'] },
      { q: 'Fabric API', desc: 'Базовая библиотека для модов Fabric', aliases: ['фабрик', 'библиотека', 'api'] },
      { q: 'AppleSkin', desc: 'Показ сытости и насыщения еды', aliases: ['еда', 'голод', 'сытость', 'food'] },
      { q: 'Jade', desc: 'Информация о блоке или мобе под прицелом', aliases: ['подсказки', 'блок', 'waila', 'hwyla', 'джейд'] },
      { q: 'Simple Voice Chat', desc: 'Голосовой чат прямо в игре', aliases: ['войс', 'голос', 'чат', 'voice', 'микрофон'] },
      { q: 'ReplayMod', desc: 'Запись и монтаж видео из игры', aliases: ['реплей', 'видео', 'запись', 'камера'] },
      { q: 'Fresh Animations', desc: 'Плавно анимированные мобы', aliases: ['анимации', 'мобы', 'анимация'] },
      { q: 'Sodium Extra', desc: 'Расширенные настройки графики для Sodium', aliases: ['графика', 'туман', 'частицы', 'fps', 'extra'] },
      { q: 'Zoomify', desc: 'Плавный зум как в OptiFine', aliases: ['зум', 'zoom', 'приближение', 'optifine'] },
      { q: 'Distant Horizons', desc: 'Огромная дальность прорисовки (LOD)', aliases: ['дальность', 'прорисовка', 'lod', 'горизонт'] },
      { q: 'Dynamic Lights', desc: 'Свет от факела в руке', aliases: ['свет', 'факел', 'динамический'] },
      { q: 'Carry On', desc: 'Перенос сундуков и мобов в руках', aliases: ['сундук', 'носить', 'перенос'] },
      { q: 'Farmer\'s Delight', desc: 'Кулинария, новые блюда и фермерство', aliases: ['еда', 'ферма', 'готовка', 'блюда'] },
      { q: 'Terralith', desc: 'Новые биомы и генерация мира', aliases: ['биомы', 'генерация', 'мир', 'terralith'] },
      { q: 'Sound Physics Remastered', desc: 'Реалистичная физика и эхо звука', aliases: ['звук', 'эхо', 'аудио', 'реализм'] },
      { q: 'Skin Layers 3D', desc: 'Объёмный второй слой скина', aliases: ['скин', '3d', 'слой'] },
      { q: 'Mouse Tweaks', desc: 'Удобное перетаскивание предметов в инвентаре', aliases: ['мышь', 'инвентарь', 'твики'] },
      { q: 'YetAnotherConfigLib', desc: 'Современная библиотека настроек (YACL)', aliases: ['yacl', 'конфиг', 'библиотека'] },
      { q: 'LambDynamicLights', desc: 'Динамическое освещение от факелов', aliases: ['свет', 'факел', 'динамический', 'dynamic'] },
      { q: 'Waystones', desc: 'Обелиски для телепортации по миру', aliases: ['телепорт', 'вейстоун', 'камень'] },
      { q: 'Sophisticated Backpacks', desc: 'Улучшаемые рюкзаки для вещей', aliases: ['рюкзак', 'backpack', 'инвентарь'] },
      { q: 'Better Combat', desc: 'Улучшенная боевая система', aliases: ['бой', 'оружие', 'анимации', 'меч'] },
      { q: 'Plasmo Voice', desc: 'Популярный голосовой чат для серверов', aliases: ['войс', 'голос', 'чат', 'voice', 'плазмо'] },
    ],
    shader: [
      { q: 'Complementary Unbound', desc: 'Красивые и хорошо оптимизированные шейдеры', aliases: ['комплементари', 'шейдер', 'fps', 'лучшие'] },
      { q: 'Complementary Reimagined', desc: 'Стиль ванильного Minecraft с тенями', aliases: ['комплементари', 'ваниль', 'шейдер'] },
      { q: 'BSL Shaders', desc: 'Классические яркие и мягкие шейдеры', aliases: ['бсл', 'шейдер', 'тени'] },
      { q: 'Photon', desc: 'Реалистичное небо, облака и освещение', aliases: ['фотон', 'облака', 'реализм'] },
      { q: 'Sildur\'s Vibrant Shaders', desc: 'Насыщенные цвета и тёплый свет', aliases: ['силдур', 'яркие', 'слабый пк'] },
      { q: 'Solas Shader', desc: 'Атмосферные фэнтези-шейдеры', aliases: ['солас', 'фэнтези', 'небо'] },
      { q: 'MakeUp - Ultra Fast', desc: 'Очень лёгкие шейдеры для слабых ПК', aliases: ['слабый пк', 'фпс', 'лёгкие', 'fps'] },
      { q: 'Rethinking Voxels', desc: 'Воксельное освещение и мягкие тени', aliases: ['воксель', 'лучи', 'rtx'] },
      { q: 'Bliss Shaders', desc: 'Реалистичный туман и погода', aliases: ['блисс', 'туман', 'погода'] },
      { q: 'Mellow', desc: 'Уютные минималистичные шейдеры', aliases: ['уют', 'лёгкие', 'ваниль'] },
    ],
    resourcepack: [
      { q: 'Fresh Animations', desc: 'Живые анимации всех мобов', aliases: ['анимации', 'мобы', 'анимация'] },
      { q: 'Faithful 32x', desc: 'Классические текстуры в двойном разрешении', aliases: ['фейсфул', 'hd', 'текстуры', 'ваниль'] },
      { q: 'Bare Bones', desc: 'Стиль официальных трейлеров Minecraft', aliases: ['трейлер', 'минимализм', 'бэр'] },
      { q: 'Stay True', desc: 'Улучшенная ваниль без потери стиля', aliases: ['ваниль', 'улучшенная', 'текстуры'] },
      { q: 'Translations for Sodium', desc: 'Переводы для Sodium и аддонов', aliases: ['русский', 'перевод', 'sodium'] },
      { q: 'Icons', desc: 'Иконки в меню и интерфейсе', aliases: ['иконки', 'меню', 'gui'] },
      { q: 'Low Fire', desc: 'Низкий огонь, не мешает в PvP', aliases: ['огонь', 'пвп', 'pvp'] },
      { q: 'Fullbright UB', desc: 'Полная яркость в пещерах и ночью', aliases: ['яркость', 'ночь', 'гамма', 'пещеры'] },
      { q: 'Dramatic Skys', desc: 'Реалистичное небо и облака', aliases: ['небо', 'облака', 'sky'] },
    ],
    datapack: [
      { q: 'Terralith', desc: '85+ новых биомов без модов', aliases: ['биомы', 'генерация', 'мир'] },
      { q: 'Incendium', desc: 'Масштабная переработка Незера', aliases: ['незер', 'ад', 'nether'] },
      { q: 'Nullscape', desc: 'Впечатляющая переработка Энда', aliases: ['энд', 'край', 'end'] },
      { q: 'Dungeons and Taverns', desc: 'Новые данжи, структуры и таверны', aliases: ['данжи', 'структуры', 'приключения'] },
      { q: 'Tectonic', desc: 'Огромные горы и реалистичный ландшафт', aliases: ['горы', 'ландшафт', 'генерация'] },
      { q: 'Structory', desc: 'Атмосферные постройки в мире', aliases: ['постройки', 'структуры', 'мир'] },
    ],
    modpack: [
      { q: 'Fabulously Optimized', desc: 'Максимум FPS и функции OptiFine на Fabric', aliases: ['фпс', 'оптимизация', 'optifine', 'fps'] },
      { q: 'Better MC', desc: 'Огромное приключение с новыми мирами', aliases: ['приключения', 'беттер', 'лучший'] },
      { q: 'Cobblemon', desc: 'Покемоны в стиле Minecraft', aliases: ['покемоны', 'коблмон', 'pokemon'] },
      { q: 'Simply Optimized', desc: 'Чистая минимальная сборка на FPS', aliases: ['фпс', 'fps', 'оптимизация', 'лёгкая'] },
      { q: 'Prominence II', desc: 'RPG-сборка с боссами и квестами', aliases: ['рпг', 'квесты', 'боссы', 'rpg'] },
      { q: 'Create+', desc: 'Сборка вокруг механизмов Create', aliases: ['криэйт', 'механизмы', 'заводы'] },
      { q: 'Additive', desc: 'Оптимизация + улучшенный интерфейс', aliases: ['фпс', 'оптимизация', 'optifine'] },
      { q: 'Vanilla Perfected', desc: 'Улучшенная ваниль без лишнего', aliases: ['ваниль', 'улучшенная', 'фпс'] },
    ],
  };

  function _levDistCap(a, b, maxDist = 2) {
    if (a === b) return 0;
    const al = a.length, bl = b.length;
    if (Math.abs(al - bl) > maxDist) return maxDist + 1;
    let prev = new Array(bl + 1);
    let curr = new Array(bl + 1);
    for (let j = 0; j <= bl; j++) prev[j] = j;
    for (let i = 1; i <= al; i++) {
      curr[0] = i;
      let rowMin = curr[0];
      for (let j = 1; j <= bl; j++) {
        const cost = a[i - 1] === b[j - 1] ? 0 : 1;
        const val = Math.min(prev[j] + 1, curr[j - 1] + 1, prev[j - 1] + cost);
        curr[j] = val;
        if (val < rowMin) rowMin = val;
      }
      if (rowMin > maxDist) return maxDist + 1;
      const tmp = prev; prev = curr; curr = tmp;
    }
    return prev[bl];
  }

  function _highlightMatch(text, q, qFixed) {
    const safe = esc(text);
    const tryTerms = [q, qFixed].filter(t => t && t.length >= 2);
    for (const term of tryTerms) {
      const idx = text.toLowerCase().indexOf(term.toLowerCase());
      if (idx !== -1) {
        return esc(text.slice(0, idx)) + `<span class="suggest-hl">${esc(text.slice(idx, idx + term.length))}</span>` + esc(text.slice(idx + term.length));
      }
    }
    return safe;
  }

  const _browseSuggestState = {
    mods:     { timer: null, items: [], activeIdx: -1 },
    modpacks: { timer: null, items: [], activeIdx: -1 },
  };

  function _getSuggestEls(kind) {
    if (kind === 'modpacks') {
      return {
        input: document.getElementById('mpSearchInput'),
        pop: document.getElementById('mpSearchSuggestPop'),
        clearBtn: document.getElementById('mpSearchClearBtn'),
        wrap: document.getElementById('mpSearchWrap'),
      };
    }
    return {
      input: document.getElementById('searchInput'),
      pop: document.getElementById('searchSuggestPop'),
      clearBtn: document.getElementById('searchClearBtn'),
      wrap: document.getElementById('modsSearchWrap'),
    };
  }

  function closeBrowseSuggest(kind) {
    const st = _browseSuggestState[kind];
    if (st) {
      st.activeIdx = -1;
    }
    const { pop } = _getSuggestEls(kind);
    if (pop) pop.classList.remove('open');
  }

  function buildBrowseSuggestions(kind, rawQuery) {
    const dictKey = kind === 'modpacks' ? 'modpack' : (browseContentType || 'mod');
    const dict = SEARCH_SUGGEST_DICT[dictKey] || SEARCH_SUGGEST_DICT.mod;
    const loaded = kind === 'modpacks' ? (mpItems || []) : (lastSearchItems || []);
    const qRaw = String(rawQuery || '').trim();
    const q = qRaw.toLowerCase();
    const { text: qFixed, changed: layoutChanged } = fixRuEnLayout(q);

    if (!q) {
      return {
        header: 'Популярные запросы',
        items: dict.slice(0, 6).map(d => ({
          q: d.q, desc: d.desc, badge: '', badgeCls: '', icon: ''
        })),
      };
    }

    const candidates = new Map();
    const consider = (key, cand) => {
      const prev = candidates.get(key);
      if (!prev || cand.score > prev.score) candidates.set(key, cand);
    };

    const scoreEntry = (title, aliases, desc, icon, isCatalog) => {
      const tl = title.toLowerCase();
      const words = tl.split(/[\s\-_':]+/).filter(Boolean);
      const qList = layoutChanged && qFixed !== q ? [q, qFixed] : [q];
      let best = 0;
      let badge = '';
      let badgeCls = '';

      for (const term of qList) {
        const isFix = layoutChanged && term === qFixed && term !== q;
        if (tl === term) {
          const s = isFix ? 115 : 120;
          if (s > best) { best = s; badge = isFix ? 'Раскладка' : ''; badgeCls = isFix ? 'is-fix' : ''; }
        } else if (tl.startsWith(term)) {
          const s = isFix ? 98 : 105;
          if (s > best) { best = s; badge = isFix ? 'Раскладка' : ''; badgeCls = isFix ? 'is-fix' : ''; }
        } else if (words.some(w => w.startsWith(term))) {
          const s = isFix ? 86 : 92;
          if (s > best) { best = s; badge = isFix ? 'Раскладка' : ''; badgeCls = isFix ? 'is-fix' : ''; }
        } else if (tl.includes(term)) {
          const s = isFix ? 74 : 80;
          if (s > best) { best = s; badge = isFix ? 'Раскладка' : ''; badgeCls = isFix ? 'is-fix' : ''; }
        } else if (aliases && aliases.some(a => a.includes(term) || term.includes(a) && a.length >= 3)) {
          const s = 76;
          if (s > best) { best = s; badge = 'По смыслу'; badgeCls = 'is-fix'; }
        } else if (term.length >= 3) {
          const maxD = term.length >= 6 ? 2 : 1;
          let minD = maxD + 1;
          for (const w of words) {
            if (w.length < 3) continue;
            const d = _levDistCap(term, w.slice(0, Math.min(w.length, term.length + 1)), maxD);
            if (d < minD) minD = d;
            const dFull = _levDistCap(term, w, maxD);
            if (dFull < minD) minD = dFull;
          }
          if (minD <= maxD) {
            const s = (isFix ? 64 : 68) - minD * 10;
            if (s > best) { best = s; badge = isFix ? 'Раскладка' : 'Похожее'; badgeCls = 'is-fix'; }
          }
        }
      }

      if (best > 0) {
        if (!badge && isCatalog) badge = 'В каталоге';
        consider(tl, {
          q: title,
          desc: desc || '',
          icon: icon || '',
          badge,
          badgeCls,
          score: best + (isCatalog ? 2 : 0),
        });
      }
    };

    dict.forEach(d => scoreEntry(d.q, d.aliases, d.desc, '', false));
    loaded.forEach(it => {
      if (it && it.title) scoreEntry(it.title, null, it.description || '', it.icon_url || '', true);
    });

    const sorted = Array.from(candidates.values()).sort((a, b) => b.score - a.score).slice(0, 7);

    // If user typed in Russian keyboard layout and we got a Latin string, offer direct fix too
    if (layoutChanged && qFixed.length >= 2 && /[a-z]/.test(qFixed) && !sorted.some(s => s.q.toLowerCase() === qFixed)) {
      sorted.unshift({
        q: qFixed,
        desc: `Искать «${qFixed}» вместо «${qRaw}»`,
        icon: '',
        badge: 'Раскладка',
        badgeCls: 'is-fix',
        score: 999,
      });
    }

    return {
      header: sorted.length ? 'Подсказки и автоисправление' : '',
      items: sorted.slice(0, 7),
    };
  }

  function renderBrowseSuggestions(kind) {
    const { input, pop } = _getSuggestEls(kind);
    const st = _browseSuggestState[kind];
    if (!input || !pop || !st) return;

    const q = input.value;
    const { text: qFixed } = fixRuEnLayout(q.trim().toLowerCase());
    const { header, items } = buildBrowseSuggestions(kind, q);
    st.items = items;
    st.activeIdx = -1;

    if (!items.length) {
      pop.classList.remove('open');
      pop.innerHTML = '';
      return;
    }

    const searchGlyph = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>`;
    pop.innerHTML =
      (header ? `<div class="suggest-section-lbl">${esc(header)}</div>` : '') +
      items.map((it, idx) => `
        <button type="button" class="suggest-item" data-sidx="${idx}" onmousedown="event.preventDefault();pickBrowseSuggestion('${kind}', ${idx})">
          <span class="suggest-ico">${it.icon ? `<img src="${esc(it.icon)}" alt="" loading="lazy" />` : searchGlyph}</span>
          <span class="suggest-main">
            <span class="suggest-title">${_highlightMatch(it.q, q.trim(), qFixed)}</span>
            ${it.desc ? `<span class="suggest-sub">${esc(it.desc)}</span>` : ''}
          </span>
          ${it.badge ? `<span class="suggest-badge ${it.badgeCls || ''}">${esc(it.badge)}</span>` : ''}
        </button>
      `).join('');
    pop.classList.add('open');
  }

  function _updateSuggestHighlight(kind) {
    const { pop } = _getSuggestEls(kind);
    const st = _browseSuggestState[kind];
    if (!pop || !st) return;
    pop.querySelectorAll('.suggest-item').forEach((el, i) => {
      el.classList.toggle('active', i === st.activeIdx);
      if (i === st.activeIdx) el.scrollIntoView({ block: 'nearest' });
    });
  }

  function _syncBrowseClearBtn(kind) {
    const { input, clearBtn } = _getSuggestEls(kind);
    if (!input || !clearBtn) return;
    clearBtn.classList.toggle('visible', Boolean(input.value.length));
  }

  function _triggerBrowseSearch(kind, live) {
    if (kind === 'modpacks') {
      runModpackSearch(true, { live });
    } else {
      runSearch(true, { live });
    }
  }

  function onBrowseSearchInput(kind) {
    const st = _browseSuggestState[kind];
    if (!st) return;
    _syncBrowseClearBtn(kind);
    renderBrowseSuggestions(kind);
    if (st.timer) clearTimeout(st.timer);
    st.timer = setTimeout(() => {
      st.timer = null;
      _triggerBrowseSearch(kind, true);
    }, 320);
  }

  function onBrowseSearchFocus(kind) {
    _syncBrowseClearBtn(kind);
    renderBrowseSuggestions(kind);
  }

  function onBrowseSearchKeydown(e, kind) {
    const st = _browseSuggestState[kind];
    const { pop } = _getSuggestEls(kind);
    const isOpen = pop && pop.classList.contains('open') && st && st.items.length > 0;

    if (e.key === 'ArrowDown' && isOpen) {
      e.preventDefault();
      st.activeIdx = (st.activeIdx + 1) % st.items.length;
      _updateSuggestHighlight(kind);
      return;
    }
    if (e.key === 'ArrowUp' && isOpen) {
      e.preventDefault();
      st.activeIdx = st.activeIdx <= 0 ? st.items.length - 1 : st.activeIdx - 1;
      _updateSuggestHighlight(kind);
      return;
    }
    if (e.key === 'Tab' && isOpen) {
      e.preventDefault();
      pickBrowseSuggestion(kind, st.activeIdx >= 0 ? st.activeIdx : 0);
      return;
    }
    if (e.key === 'Escape') {
      closeBrowseSuggest(kind);
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      if (isOpen && st.activeIdx >= 0) {
        pickBrowseSuggestion(kind, st.activeIdx);
        return;
      }
      if (st && st.timer) { clearTimeout(st.timer); st.timer = null; }
      closeBrowseSuggest(kind);
      _triggerBrowseSearch(kind, false);
    }
  }

  function pickBrowseSuggestion(kind, idx) {
    const st = _browseSuggestState[kind];
    const { input } = _getSuggestEls(kind);
    if (!st || !input || !st.items[idx]) return;
    if (st.timer) { clearTimeout(st.timer); st.timer = null; }
    input.value = st.items[idx].q;
    _syncBrowseClearBtn(kind);
    closeBrowseSuggest(kind);
    _triggerBrowseSearch(kind, false);
  }

  function clearBrowseSearch(kind) {
    const st = _browseSuggestState[kind];
    const { input } = _getSuggestEls(kind);
    if (!input) return;
    if (st && st.timer) { clearTimeout(st.timer); st.timer = null; }
    input.value = '';
    _syncBrowseClearBtn(kind);
    input.focus();
    renderBrowseSuggestions(kind);
    _triggerBrowseSearch(kind, true);
  }

  document.addEventListener('click', (e) => {
    if (!e.target.closest('#modsSearchWrap')) closeBrowseSuggest('mods');
    if (!e.target.closest('#mpSearchWrap')) closeBrowseSuggest('modpacks');
  });

  async function runSearch(reset = true, opts = {}) {
    const isLive = Boolean(opts && opts.live);
    if (!isLive && _browseSuggestState.mods.timer) {
      clearTimeout(_browseSuggestState.mods.timer);
      _browseSuggestState.mods.timer = null;
    }
    const instId = document.getElementById('targetInstanceSelect').value;
    const box = document.getElementById('modsResults');
    if (!instId) {
      searchSession += 1;
      searchLoading = false;
      box.classList.remove('is-live-loading');
      box.innerHTML = `<div class="empty-box">${browseContentType === 'mod' ? 'Сначала создайте сборку на Fabric, Quilt, Forge или NeoForge.' : 'Сначала создайте хотя бы одну сборку.'}</div>`;
      document.getElementById('resultsMeta').style.display = 'none';
      document.getElementById('loadMoreWrap').style.display = 'none';
      return;
    }

    const keepExisting = isLive && reset && lastSearchItems.length > 0;
    if (reset) {
      searchSession += 1;
      searchOffset = 0;
      if (keepExisting) {
        box.classList.add('is-live-loading');
      } else {
        searchTotal = 0;
        searchHasMore = false;
        lastSearchItems = [];
        box.innerHTML = '<div class="skeleton"></div><div class="skeleton"></div><div class="skeleton"></div><div class="skeleton"></div>';
        document.getElementById('resultsMeta').style.display = 'none';
        document.getElementById('loadMoreWrap').style.display = 'none';
      }
    }

    const mySession = searchSession;
    searchLoading = true;
    updateResultsMeta();

    const query = document.getElementById('searchInput').value;
    const sort = document.getElementById('sortSelect').value;
    let res = null;
    try {
      res = await window.pywebview.api.search_content(browseContentType, currentPlatform, query, instId, searchOffset, sort);
    } catch (e) {
      if (mySession !== searchSession) return;
      if (reset) box.innerHTML = `<div class="empty-box" style="color:var(--danger);">${esc(e)}</div>`;
      else showToast('Ошибка поиска', 'error');
      return;
    } finally {
      if (mySession === searchSession) {
        searchLoading = false;
        box.classList.remove('is-live-loading');
        updateResultsMeta();
      }
    }

    if (mySession !== searchSession) return;

    if (!res || !res.ok) {
      const errMsg = (res && res.error) || 'Не удалось выполнить поиск';
      if (reset) {
        lastSearchItems = [];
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
      updateResultsMeta();
      return;
    }

    const newItems = res.items || [];
    searchTotal = res.total || 0;
    searchHasMore = Boolean(res.has_more);
    searchOffset = res.next_offset || (searchOffset + newItems.length);

    if (reset && !newItems.length) {
      lastSearchItems = [];
      box.innerHTML = `<div class="empty-box">Ничего не найдено под выбранную сборку.</div>`;
      updateResultsMeta();
      return;
    }

    if (reset) lastSearchItems = [];
    const startIdx = lastSearchItems.length;
    lastSearchItems = lastSearchItems.concat(newItems);
    const btnClass = currentPlatform === 'CurseForge' ? 'btn-cf' : 'btn-primary';
    const htmlChunk = newItems.map((m, i) => contentCardHtml(m, startIdx + i, btnClass, i)).join('');

    if (reset) {
      box.innerHTML = htmlChunk;
      if (isLive) {
        const mainEl = document.querySelector('main');
        if (mainEl && mainEl.scrollTop > 120) mainEl.scrollTo({ top: 0, behavior: 'smooth' });
      }
    } else {
      box.insertAdjacentHTML('beforeend', htmlChunk);
    }

    updateResultsMeta();
  }

  async function loadMoreItems() {
    if (!searchHasMore || searchLoading) return;
    await runSearch(false);
  }

  function markItemAsInstalled(idx) {
    if (idx === null || idx === undefined || !lastSearchItems || !lastSearchItems[idx]) return;
    const item = lastSearchItems[idx];
    item.installed = true;

    const pill = document.getElementById('modPill-' + idx);
    if (pill) {
      pill.style.display = 'inline-flex';
    }

    const btn = document.getElementById('modBtn-' + idx);
    if (btn) {
      btn.disabled = true;
      btn.className = 'btn btn-ghost is-installed btn-install';
      btn.style.color = '';
      btn.textContent = '✓ Установлено';
    }

    if (projModalIdx === idx) {
      const pbtn = document.getElementById('projInstallBtn');
      if (pbtn) {
        pbtn.disabled = true;
        pbtn.className = 'btn btn-ghost is-installed';
        pbtn.style.color = '';
        pbtn.textContent = '✓ Установлено';
      }
    }
  }

  async function installItem(idx) {
    const item = lastSearchItems[idx];
    if (!item) return;
    if (item.installed) {
      markItemAsInstalled(idx);
      return;
    }
    const instId = document.getElementById('targetInstanceSelect').value;
    const btn = document.getElementById('modBtn-' + idx);
    if (btn) {
      btn.disabled = true;
      btn.textContent = 'Загрузка...';
    }

    const res = await window.pywebview.api.install_content(item, instId);
    if (res.status === 'ok') {
      markItemAsInstalled(idx);
      const dc = Number(res.deps_count || 0);
      if (dc > 0) {
        const word = (dc % 10 === 1 && dc % 100 !== 11) ? 'зависимость' : ([2,3,4].includes(dc % 10) && ![12,13,14].includes(dc % 100)) ? 'зависимости' : 'зависимостей';
        showToast(`Установлено: ${item.title} (+${dc} ${word})`);
        // Помечаем уже видимые в списке зависимости как установленные
        const depIds = new Set((res.deps || []).map(d => `${d.source}:${d.id}`));
        lastSearchItems.forEach((m, i) => {
          if (depIds.has(`${m.source}:${m.id}`)) {
            markItemAsInstalled(i);
          }
        });
      } else {
        showToast(`Установлено: ${item.title}`);
      }
      if (res.manual_deps && res.manual_deps.length) {
        showToast(`Часть зависимостей (${res.manual_deps.length}) на CurseForge запрещена к автозагрузке`, 'warn');
      }
    } else if (res.status === 'manual') {
      if (item.installed) {
        markItemAsInstalled(idx);
      } else if (btn) {
        btn.disabled = false;
        btn.className = 'btn ' + (item.source === 'CurseForge' ? 'btn-cf' : 'btn-primary') + ' btn-install';
        btn.textContent = 'В браузер';
      }
      showToast('Автор запретил прямую загрузку. Открываю сайт и папку...', 'warn');
      window.pywebview.api.open_url(res.url);
      window.pywebview.api.open_instance_folder(instId, res.subfolder || '');
    } else {
      if (item.installed) {
        markItemAsInstalled(idx);
      } else if (btn) {
        btn.disabled = false;
        btn.className = 'btn ' + (item.source === 'CurseForge' ? 'btn-cf' : 'btn-primary') + ' btn-install';
        btn.textContent = 'Повторить';
      }
      showToast(res.error || 'Ошибка загрузки', 'error');
    }
  }


