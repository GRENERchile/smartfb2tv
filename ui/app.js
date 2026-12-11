const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;

let currentVideo = null;
let cachedQueue = [];
let cachedLists = [];
let pendingListVideo = null;
let saveTimer = null;
let subPollTimer = null;
let dlPollTimer = null;
let hideBarTimer = null;
let prefetchedNext = false;
let embeddedPlaying = false;
let lastStreamDiagnostic = '';
let appSettings = {
  auto_subs: true, cache_dir: '', sub_lang: 'es', whisper_model: 'base',
  download_dir: '', download_mode: 'mp4_vtt', sub_size: 'medium', saved_devices: []
};

listen('stream-error', (event) => {
  const payload = event?.payload;
  if (!payload || !currentVideo || payload.id !== currentVideo.id) return;
  const status = Number(payload.status) || 0;
  const contentType = payload.content_type || '';
  const reason = payload.category === 'network'
    ? 'No se pudo establecer conexión con el servidor multimedia.'
    : status === 400
      ? 'El CDN rechazó la solicitud del archivo de vídeo.'
      : status === 401 || status === 403
        ? 'El CDN no autorizó la descarga del recurso.'
        : status === 404
          ? 'El recurso multimedia ya no está disponible.'
          : status === 429
            ? 'El CDN limitó temporalmente las solicitudes.'
            : status >= 500
              ? 'El CDN respondió con un error temporal del servidor.'
              : 'El CDN rechazó la solicitud del recurso multimedia.';
  lastStreamDiagnostic = 'CDN Facebook' + (status ? ' HTTP ' + status : '') + ': ' + reason
    + (contentType ? ' Content-Type=' + contentType : '');
  const badge = document.getElementById('dl-badge');
  badge.textContent = status ? 'CDN Facebook: HTTP ' + status : 'Error de conexión CDN';
  badge.title = lastStreamDiagnostic;
}).catch(() => {});

function applySubSize() {
  document.body.classList.remove('sub-small', 'sub-medium', 'sub-large');
  document.body.classList.add('sub-' + (appSettings.sub_size || 'medium'));
}

function setSubtitleSrc(url) {
  const videoEl = document.getElementById('video-el');
  const old = document.getElementById('sub-track');
  if (old) old.remove();
  if (!url) return;
  const tr = document.createElement('track');
  tr.id = 'sub-track';
  tr.kind = 'subtitles';
  tr.srclang = 'es';
  tr.label = 'Automáticos';
  tr.default = true;
  tr.src = url;
  videoEl.appendChild(tr);
  tr.track.mode = 'showing';
}

function applyTransform() {
  const v = document.getElementById('video-el');
  const stage = document.getElementById('video-stage');
  if (!currentVideo || currentVideo.playback_mode === 'embedded') return;
  v.classList.remove('mode-reel', 'mode-cinema');
  if (currentVideo.display_mode === 'reel') v.classList.add('mode-reel');
  if (currentVideo.display_mode === 'cinema') v.classList.add('mode-cinema');

  let scale = 1;
  if (currentVideo.rotation === 90 || currentVideo.rotation === 270) {
    const sw = stage.clientWidth || 1280;
    const sh = stage.clientHeight || 720;
    scale = Math.min(sw / sh, sh / sw);
  }
  const mx = currentVideo.mirror ? -1 : 1;
  v.style.transform = `rotate(${currentVideo.rotation}deg) scale(${scale}) scaleX(${mx})`;

  const modeNames = { normal: 'Normal', reel: 'Reel 9:16', cinema: 'Cine' };
  document.getElementById('btn-mode').textContent = `📱 ${modeNames[currentVideo.display_mode] || 'Normal'}`;
  document.getElementById('btn-rotate').textContent = `↻ ${currentVideo.rotation}°`;
  document.getElementById('btn-mirror').textContent = currentVideo.mirror ? '⇄ Espejo: ON' : '⇄ Espejo';
}

function wakePlayerBar() {
  const bar = document.getElementById('player-bar');
  bar.classList.remove('autohide');
  clearTimeout(hideBarTimer);
  const v = document.getElementById('video-el');
  if (!document.getElementById('player-overlay').classList.contains('hidden') && (currentVideo?.playback_mode === 'embedded' || !v.paused)) {
    hideBarTimer = setTimeout(() => {
      if (!document.activeElement || !bar.contains(document.activeElement)) {
        bar.classList.add('autohide');
      }
    }, 3000);
  }
}

function clearEmbeddedPlayer() {
  const frame = document.getElementById('embed-frame');
  frame.removeAttribute('src');
  frame.srcdoc = '';
  frame.dataset.origin = '';
  frame.classList.add('hidden');
  document.getElementById('video-el').classList.remove('hidden');
}

function setMediaControlsForPlayback(mode, platform) {
  const embedded = mode === 'embedded';
  ['speed-sel', 'btn-mode', 'btn-rotate', 'btn-mirror', 'sub-lang', 'btn-download-pc'].forEach((id) => {
    document.getElementById(id).disabled = embedded;
  });
  document.getElementById('btn-cast').disabled = embedded;
}

function showEmbeddedPlayer(media) {
  const videoEl = document.getElementById('video-el');
  const frame = document.getElementById('embed-frame');
  videoEl.pause();
  videoEl.removeAttribute('src');
  videoEl.load();
  videoEl.classList.add('hidden');
  frame.classList.remove('hidden');
  frame.title = media.title || 'Reproductor integrado';
  frame.setAttribute('allow', 'autoplay; fullscreen; picture-in-picture; encrypted-media');
  frame.setAttribute('referrerpolicy', 'strict-origin-when-cross-origin');
  embeddedPlaying = false;

  if (media.platform === 'tiktok' && media.embed_url) {
    frame.removeAttribute('sandbox');
    frame.srcdoc = '';
    frame.src = media.embed_url;
    try { frame.dataset.origin = new URL(media.embed_url).origin; }
    catch { frame.dataset.origin = 'https://www.tiktok.com'; }
  } else {
    frame.removeAttribute('src');
    frame.setAttribute('sandbox', 'allow-scripts allow-forms allow-popups allow-popups-to-escape-sandbox allow-presentation');
    const markup = String(media.embed_html || '');
    const instagramBootstrap = media.platform === 'instagram'
      ? '<script async src="https://www.instagram.com/embed.js" onload="try{window.instgrm&&window.instgrm.Embeds.process()}catch(e){}"></script>'
      : '';
    const page = '<!doctype html><html><head><meta charset="utf-8">' +
      '<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1">' +
      '<style>html,body{margin:0;min-height:100%;width:100%;background:#000;color:#fff;display:flex;align-items:center;justify-content:center;font-family:Arial,sans-serif}body{overflow:auto}iframe{max-width:100%;border:0}</style>' +
      '</head><body>' + markup + instagramBootstrap + '</body></html>';
    frame.srcdoc = page;
    frame.dataset.origin = '';
  }

  document.getElementById('player-title').textContent = media.title || 'Reproducción integrada';
  document.getElementById('sub-badge').textContent = media.platform.toUpperCase() + ' · reproductor oficial';
  const diagnostic = String(media.diagnostic || '');
  const statusMatch = diagnostic.match(/HTTP\s+(\d{3})/i);
  const diagnosticBadge = document.getElementById('dl-badge');
  const stageLabel = diagnostic.toLowerCase().startsWith('cdn') ? 'CDN' : 'Extracción directa';
  diagnosticBadge.textContent = diagnostic
    ? (statusMatch ? stageLabel + ': HTTP ' + statusMatch[1] : 'Usando reproducción alternativa oficial')
    : '';
  diagnosticBadge.title = diagnostic;
  setMediaControlsForPlayback('embedded', media.platform);
  wakePlayerBar();
}

function sendTikTokCommand(type, value) {
  if (!currentVideo || currentVideo.playback_mode !== 'embedded' || currentVideo.platform !== 'tiktok') return false;
  const frame = document.getElementById('embed-frame');
  if (!frame.contentWindow || !frame.dataset.origin) return false;
  const message = { type: type, value: typeof value === 'number' ? value : null, 'x-tiktok-player': true };
  frame.contentWindow.postMessage(message, frame.dataset.origin);
  return true;
}

window.addEventListener('message', (event) => {
  const frame = document.getElementById('embed-frame');
  if (!currentVideo || currentVideo.playback_mode !== 'embedded' || currentVideo.platform !== 'tiktok') return;
  if (event.source !== frame.contentWindow || event.origin !== frame.dataset.origin) return;

  let message = event.data;
  if (typeof message === 'string') {
    try { message = JSON.parse(message); } catch { return; }
  }
  if (!message || message['x-tiktok-player'] !== true) return;
  const value = message.value;

  if (message.type === 'onPlayerReady') {
    document.getElementById('sub-badge').textContent = 'TikTok · conectado';
  } else if (message.type === 'onStateChange') {
    const state = Number(value);
    embeddedPlaying = state === 1;
    if (state === 0) playNextInQueue();
    wakePlayerBar();
  } else if (message.type === 'onCurrentTime' && value && typeof value === 'object') {
    currentVideo.position = Math.max(0, Math.floor(Number(value.currentTime) || 0));
    currentVideo.duration = Math.max(0, Math.floor(Number(value.duration) || 0));
  } else if (message.type === 'onPlayerError') {
    const code = Number(value && typeof value === 'object' ? value.errorCode : value);
    const kind = value && typeof value === 'object' ? value.errorType : '';
    const explanations = {
      1001: 'TikTok no encontró el vídeo o no está disponible para insertar.',
      2001: 'TikTok no pudo entregar el contenido por un error de servidor.',
      3001: 'El reproductor de TikTok no pudo decodificar o reproducir el vídeo.',
      3002: 'El navegador bloqueó la reproducción automática. Selecciona Play en el reproductor.'
    };
    document.getElementById('player-title').textContent =
      explanations[code] || ('TikTok: error ' + code + (kind ? ' (' + kind + ')' : ''));
  }
});

async function fallbackToOfficialEmbed() {
  if (!currentVideo || currentVideo.platform !== 'facebook' || currentVideo.playback_mode !== 'direct' || currentVideo.embed_fallback_attempted) {
    return false;
  }
  const previous = { ...currentVideo };
  currentVideo.embed_fallback_attempted = true;
  try {
    const media = await invoke('open_media_embed', { url: previous.fb_url });
    if (!media || media.mode !== 'embedded') return false;
    const mediaErrorCode = document.getElementById('video-el').error?.code || 0;
    media.diagnostic = lastStreamDiagnostic || 'El reproductor HTML5 no pudo iniciar el flujo multimedia (MediaError ' + mediaErrorCode + ').';
    clearInterval(saveTimer);
    clearInterval(subPollTimer);
    currentVideo = { ...previous, playback_mode: 'embedded', platform: media.platform };
    setSubtitleSrc(null);
    showEmbeddedPlayer(media);
    await invoke('save_history_item', { item: currentVideo });
    await invoke('report_player_state', {
      now: { fb_url: currentVideo.fb_url, title: currentVideo.title, position: currentVideo.position || 0, duration: currentVideo.duration || 0, paused: false, platform: currentVideo.platform, playback_mode: 'embedded' }
    });
    refreshLists();
    return true;
  } catch (error) {
    document.getElementById('dl-badge').textContent = 'Fallback oficial no disponible';
    return false;
  }
}

async function refreshLists() {
  const items = await invoke('get_history');
  renderGrid('recent-grid', items.slice(0, 8));
  renderGrid('history-grid', items);
  renderGrid('favorites-grid', items.filter(i => i.favorite));
  cachedQueue = await invoke('get_queue');
  renderQueue(cachedQueue);
  cachedLists = await invoke('get_lists');
  renderCustomLists(cachedLists);
}

function renderQueue(items) {
  const el = document.getElementById('queue-list');
  if (!items.length) {
    el.innerHTML = '<p style="color:#777">La cola está vacía. Añade enlaces arriba o desde el Control QR.</p>';
    return;
  }
  el.innerHTML = items.map((q, idx) => `
    <div class="qrow">
      <span style="flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${idx + 1}. ${escapeHtml(q.title)} — ${escapeHtml(q.fb_url)}</span>
      <div style="display:flex;gap:8px;">
        <button tabindex="0" onclick="playQueueIdx(${idx})">▶</button>
        <button tabindex="0" onclick="removeQueue(${idx})">✕</button>
      </div>
    </div>`).join('');
}

window.playQueueIdx = (idx) => { if (cachedQueue[idx]) playFacebookUrl(cachedQueue[idx].fb_url, 0); };
window.removeQueue = async (idx) => { await invoke('remove_from_queue', { index: idx }); refreshLists(); };

function renderCustomLists(lists) {
  const el = document.getElementById('lists-container');
  if (!lists.length) {
    el.innerHTML = '<p style="color:#777">No tienes listas personalizadas aún. Crea una arriba para tus series o recomendados.</p>';
    return;
  }
  el.innerHTML = lists.map((l, li) => `
    <div class="list-card">
      <div class="row-between" style="flex-wrap:wrap;gap:8px;margin-bottom:10px;">
        <strong style="font-size:18px;">📚 ${escapeHtml(l.name)} (${l.items.length})</strong>
        <div style="display:flex;gap:6px;flex-wrap:wrap;">
          <button tabindex="0" onclick="copyListForChat('${l.id}')">📋 Copiar para Chat</button>
          <button tabindex="0" onclick="exportListFile('${l.id}', 'md')">⬇ .md</button>
          <button tabindex="0" onclick="exportListFile('${l.id}', 'txt')">⬇ .txt</button>
          <button class="danger" tabindex="0" onclick="deleteCustomList('${l.id}')">🗑</button>
        </div>
      </div>
      ${l.items.length ? l.items.map((it, idx) => `
        <div class="qrow" style="margin-top:6px;">
          <button tabindex="0" onclick="toggleWatched('${l.id}', ${idx})">${it.watched ? '✅' : '⬜'}</button>
          <span style="flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${escapeHtml(it.title)}</span>
          <div style="display:flex;gap:6px;">
            <button tabindex="0" onclick="playListItem(${li}, ${idx})">▶</button>
            <button tabindex="0" onclick="removeFromCustomList('${l.id}', ${idx})">✕</button>
          </div>
        </div>`).join('') : '<p style="color:#777;margin:6px 0;">Lista vacía. Usa 📚 +Lista en cualquier video o desde el móvil.</p>'}
    </div>`).join('');
}

window.playListItem = (li, idx) => { const l = cachedLists[li]; if (l && l.items[idx]) playFacebookUrl(l.items[idx].fb_url, 0); };
window.deleteCustomList = async (id) => { await invoke('delete_list', { listId: id }); refreshLists(); };
window.toggleWatched = async (id, idx) => { await invoke('toggle_list_item_watched', { listId: id, index: idx }); refreshLists(); };
window.removeFromCustomList = async (id, idx) => { await invoke('remove_from_list', { listId: id, index: idx }); refreshLists(); };
window.exportListFile = async (id, ext) => {
  try { alert('Lista exportada en:\n' + await invoke('export_list_file', { listId: id, ext })); }
  catch (e) { alert(e); }
};
window.copyListForChat = async (id) => {
  const l = cachedLists.find(x => x.id === id);
  if (!l) return;
  const txt = `📺 *${l.name}*\n\n` + l.items.map((it, i) => `${i + 1}. ${it.watched ? '✅ ' : ''}${it.title}\n   ${it.fb_url}`).join('\n');
  try { await navigator.clipboard.writeText(txt); alert('¡Lista copiada al portapapeles para pegar en WhatsApp o Telegram!'); }
  catch { showModal('Copia tu lista', `<textarea rows="8" style="width:100%;background:#111;color:#fff;padding:10px;">${escapeHtml(txt)}</textarea>`); }
};

function renderGrid(elId, items) {
  const el = document.getElementById(elId);
  if (!items.length) { el.innerHTML = '<p style="color:#777">No hay videos guardados todavía.</p>'; return; }
  el.innerHTML = '';
  items.forEach(item => {
    const pct = item.duration > 0 ? Math.min(100, Math.round((item.position / item.duration) * 100)) : 0;
    const card = document.createElement('div');
    card.className = 'card';
    card.tabIndex = 0;
    card.innerHTML = `
      <div class="thumb-wrap">
        <img class="thumb" src="${item.thumbnail || ''}" onerror="this.style.visibility='hidden'" />
        ${pct > 0 ? `<div class="prog-bar"><div class="prog-fill" style="width:${pct}%"></div></div>` : ''}
      </div>
      <div class="card-body">
        <div class="card-title">${escapeHtml(item.title)}</div>
        <div class="card-actions">
          <button class="btn-fav">${item.favorite ? '★' : '☆'}</button>
          <button class="btn-addl">📚</button>
          <button class="btn-shr">🔗</button>
        </div>
      </div>`;
    card.onclick = (e) => { if (!e.target.closest('button')) playFacebookUrl(item.fb_url, item.position || 0, item); };
    card.onkeydown = (e) => { if (e.key === 'Enter' && e.target === card) playFacebookUrl(item.fb_url, item.position || 0, item); };
    card.querySelector('.btn-fav').onclick = async (e) => { e.stopPropagation(); await invoke('toggle_favorite', { fbUrl: item.fb_url }); refreshLists(); };
    card.querySelector('.btn-addl').onclick = (e) => { e.stopPropagation(); openAddToListModal(item.title, item.fb_url); };
    card.querySelector('.btn-shr').onclick = (e) => { e.stopPropagation(); openShareModal(item.title, item.fb_url); };
    el.appendChild(card);
  });
}

function startSubPolling(vid, vttBaseUrl) {
  clearInterval(subPollTimer);
  const badge = document.getElementById('sub-badge');
  let lastSt = '';
  badge.textContent = 'Subs IA: preparando...';
  subPollTimer = setInterval(async () => {
    const st = await invoke('get_sub_status', { id: vid });
    if (st === 'downloading_model') badge.textContent = 'Bajando modelo IA (1 vez)...';
    else if (st === 'processing') badge.textContent = 'Subs IA: escuchando...';
    else if (st.startsWith('ready:') || st === 'done') {
      if (st !== lastSt) {
        lastSt = st;
        setSubtitleSrc(vttBaseUrl + '?v=' + encodeURIComponent(st) + '&t=' + Date.now());
        badge.textContent = st === 'done' ? 'Subs IA: completos' : 'Subs IA: en vivo';
      }
      if (st === 'done') clearInterval(subPollTimer);
    } else if (st.startsWith('error')) {
      clearInterval(subPollTimer);
      badge.textContent = 'Error subs';
    }
  }, 2500);
}

window.playFacebookUrl = async function(fbUrl, startPos = 0, existing = null) {
  const overlay = document.getElementById('player-overlay');
  const videoEl = document.getElementById('video-el');
  const badge = document.getElementById('sub-badge');
  clearInterval(saveTimer);
  clearInterval(subPollTimer);
  prefetchedNext = false;
  lastStreamDiagnostic = '';
  overlay.classList.remove('hidden');
  clearEmbeddedPlayer();
  setMediaControlsForPlayback('direct', 'facebook');
  document.getElementById('player-title').textContent = 'Identificando plataforma y preparando reproducción...';
  document.getElementById('dl-badge').textContent = '';
  badge.textContent = '';
  wakePlayerBar();

  try {
    const selLang = appSettings.auto_subs ? (appSettings.sub_lang || 'es') : 'off';
    document.getElementById('sub-lang').value = selLang;
    const res = await invoke('open_media', { url: fbUrl, autoSubs: appSettings.auto_subs, subLang: selLang });

    if (res.mode === 'embedded') {
      currentVideo = {
        id: res.id,
        fb_url: res.source_url || fbUrl,
        title: res.title || 'Contenido audiovisual',
        uploader: '',
        thumbnail: '',
        position: 0,
        duration: 0,
        favorite: existing ? existing.favorite : false,
        display_mode: 'normal',
        rotation: 0,
        mirror: false,
        updated_at: Date.now(),
        playback_mode: 'embedded',
        platform: res.platform
      };
      setSubtitleSrc(null);
      showEmbeddedPlayer(res);
      await invoke('save_history_item', { item: currentVideo });
      await invoke('report_player_state', {
        now: { fb_url: currentVideo.fb_url, title: currentVideo.title, position: 0, duration: 0, paused: false, platform: currentVideo.platform, playback_mode: 'embedded' }
      });
      saveTimer = setInterval(async () => {
        if (!currentVideo || currentVideo.playback_mode !== 'embedded') return;
        await invoke('report_player_state', {
          now: {
            fb_url: currentVideo.fb_url,
            title: currentVideo.title,
            position: currentVideo.position || 0,
            duration: currentVideo.duration || 0,
            paused: !embeddedPlaying,
            platform: currentVideo.platform,
            playback_mode: 'embedded'
          }
        });
        await invoke('save_history_item', { item: currentVideo });
      }, 5000);
      refreshLists();
      return;
    }

    if (res.mode !== 'direct') throw new Error('El gestor de reproducción devolvió un resultado desconocido.');

    clearEmbeddedPlayer();
    setMediaControlsForPlayback('direct', 'facebook');
    document.getElementById('speed-sel').value = '1';
    videoEl.playbackRate = 1;

    currentVideo = {
      id: res.info.id, fb_url: res.info.fb_url, title: res.info.title, uploader: res.info.uploader,
      thumbnail: res.info.thumbnail, position: startPos, duration: existing ? (existing.duration || 0) : 0,
      favorite: existing ? existing.favorite : false, display_mode: existing ? (existing.display_mode || 'normal') : 'normal',
      rotation: existing ? (existing.rotation || 0) : 0, mirror: existing ? !!existing.mirror : false,
      updated_at: Date.now(), playback_mode: 'direct', platform: 'facebook', embed_fallback_attempted: false
    };

    applyTransform();
    document.getElementById('player-title').textContent = res.info.title;
    setSubtitleSrc(null);
    videoEl.src = res.local_stream_url;
    videoEl.addEventListener('loadedmetadata', () => {
      if (currentVideo && currentVideo.playback_mode === 'direct') currentVideo.duration = Math.floor(videoEl.duration || 0);
      if (startPos > 2) videoEl.currentTime = startPos;
    }, { once: true });

    await invoke('save_history_item', { item: currentVideo });
    refreshLists();

    if (res.has_native_subs) { setSubtitleSrc(res.local_vtt_url); badge.textContent = 'Subs: Facebook'; }
    else if (selLang !== 'off' && res.whisper_supported) startSubPolling(res.info.id, res.local_vtt_url);
    else badge.textContent = 'Sin subtítulos';

    saveTimer = setInterval(async () => {
      if (!currentVideo || currentVideo.playback_mode !== 'direct') return;
      const pos = Math.floor(videoEl.currentTime || 0);
      const dur = Math.floor(videoEl.duration || currentVideo.duration || 0);
      currentVideo.position = pos;
      currentVideo.duration = dur;
      await invoke('report_player_state', {
        now: { fb_url: currentVideo.fb_url, title: currentVideo.title, position: pos, duration: dur, paused: videoEl.paused, platform: currentVideo.platform, playback_mode: 'direct' }
      });
      if (!videoEl.paused) {
        currentVideo.updated_at = Date.now();
        await invoke('save_history_item', { item: currentVideo });
      }
      if (!prefetchedNext && dur > 20 && (dur - pos) < 15 && currentVideo.platform === 'facebook') {
        prefetchedNext = true;
        if (cachedQueue.length > 0) invoke('prefetch_facebook_video', { fbUrl: cachedQueue[0].fb_url });
      }
    }, 2500);
  } catch (err) {
    document.getElementById('player-title').textContent = 'Error: ' + err;
  }
};

async function playNextInQueue() {
  const next = await invoke('pop_next_from_queue');
  refreshLists();
  if (next) playFacebookUrl(next.fb_url, 0);
}

function closePlayer() {
  const videoEl = document.getElementById('video-el');
  if (currentVideo) {
    if (currentVideo.playback_mode !== 'embedded') {
      currentVideo.position = Math.floor(videoEl.currentTime || 0);
      currentVideo.duration = Math.floor(videoEl.duration || currentVideo.duration || 0);
    }
    invoke('save_history_item', { item: currentVideo }).then(refreshLists);
  }
  clearInterval(saveTimer);
  clearInterval(subPollTimer);
  clearTimeout(hideBarTimer);
  invoke('stop_active_video');
  videoEl.pause();
  videoEl.removeAttribute('src');
  videoEl.load();
  clearEmbeddedPlayer();
  setMediaControlsForPlayback('direct', 'facebook');
  if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
  document.getElementById('player-overlay').classList.add('hidden');
}

function cycleMode() {
  if (!currentVideo) return;
  const order = ['normal', 'reel', 'cinema'];
  currentVideo.display_mode = order[(order.indexOf(currentVideo.display_mode) + 1) % order.length];
  applyTransform();
  invoke('save_history_item', { item: currentVideo });
}
function cycleRotate() {
  if (!currentVideo) return;
  currentVideo.rotation = (currentVideo.rotation + 90) % 360;
  applyTransform();
  invoke('save_history_item', { item: currentVideo });
}
function toggleMirror() {
  if (!currentVideo) return;
  currentVideo.mirror = !currentVideo.mirror;
  applyTransform();
  invoke('save_history_item', { item: currentVideo });
}

function openAddToListModal(title, url) {
  if (!cachedLists.length) {
    showModal('Sin listas todavía', '<p>Crea primero una lista en la pestaña <b>📚 Listas</b>.</p>');
    return;
  }
  pendingListVideo = { title, url };
  showModal('Añadir a una lista', cachedLists.map((l, i) =>
    `<button style="width:100%;margin:6px 0;" onclick="addPendingToList(${i})">📚 ${escapeHtml(l.name)}</button>`
  ).join(''));
}
window.addPendingToList = async (idx) => {
  const l = cachedLists[idx];
  if (l && pendingListVideo) {
    await invoke('add_to_list', { listId: l.id, fbUrl: pendingListVideo.url, title: pendingListVideo.title, note: null });
    document.getElementById('modal-overlay').classList.add('hidden');
    refreshLists();
  }
};

async function openShareModal(title, url) {
  const tg = `https://t.me/share/url?url=${encodeURIComponent(url)}&text=${encodeURIComponent(title)}`;
  const wa = `https://wa.me/?text=${encodeURIComponent(title + '\n' + url)}`;
  const em = `mailto:?subject=${encodeURIComponent('Video: ' + title)}&body=${encodeURIComponent(url)}`;
  showModal('Compartir enlace', `
    <p>${escapeHtml(title)}</p>
    <div class="share-btns">
      <button class="btn-tg" id="sh-tg" tabindex="0">Telegram</button>
      <button class="btn-wa" id="sh-wa" tabindex="0">WhatsApp</button>
      <button class="btn-em" id="sh-em" tabindex="0">Email</button>
    </div>
    <div id="qr-area"></div>
  `);
  const openOrQr = async (shareUrl, label) => {
    try { await invoke('open_external_url', { url: shareUrl }); }
    catch {
      const svg = await invoke('build_share_qr_svg', { url: shareUrl });
      document.getElementById('qr-area').innerHTML = `<p>Escanea (${label}):</p><div class="qr-wrap">${svg}</div>`;
    }
  };
  document.getElementById('sh-tg').onclick = () => openOrQr(tg, 'Telegram');
  document.getElementById('sh-wa').onclick = () => openOrQr(wa, 'WhatsApp');
  document.getElementById('sh-em').onclick = () => openOrQr(em, 'Email');
}

function openCastModal() {
  if (!currentVideo) return;
  const devs = (appSettings.saved_devices || []).map((d, i) =>
    `<button style="width:100%;margin:4px 0;" onclick="castSaved(${i})">${d.kind === 'roku' ? '🟣 Roku' : '📺'} ${escapeHtml(d.name)} (${escapeHtml(d.ip)})</button>`
  ).join('');
  showModal('Proyectar a otra pantalla en Wi-Fi', `
    ${devs ? `<div style="margin-bottom:12px;">${devs}</div>` : ''}
    <input id="cast-ip" type="text" placeholder="O escribe una IP (ej: 192.168.1.45)" style="width:100%;margin-bottom:8px;" />
    <input id="cast-pin" type="text" inputmode="numeric" maxlength="6" placeholder="PIN de 6 dígitos del SFb2TV destino" style="width:100%;margin-bottom:10px;" />
    <div style="display:flex;gap:8px;justify-content:center;"><button id="btn-send-cast" class="primary" tabindex="0">📺 Enviar a SFb2TV</button><button id="btn-send-roku" style="background:#662d91;font-weight:700;" tabindex="0">🟣 Enviar a Roku</button></div>
    <p id="cast-msg"></p>
  `);
  document.getElementById('btn-send-cast').onclick = () => castDirectly(document.getElementById('cast-ip').value, 'sfb2tv', document.getElementById('cast-pin').value.trim());
  document.getElementById('btn-send-roku').onclick = () => castDirectly(document.getElementById('cast-ip').value, 'roku');
}
window.castSaved = (i) => { const d = appSettings.saved_devices[i]; if (d) castDirectly(d.ip, d.kind || 'sfb2tv', d.pin || ''); };
window.castDirectly = async (ip, kind = 'sfb2tv', targetPin = '') => {
  const pos = currentVideo && currentVideo.playback_mode === 'embedded'
    ? (currentVideo.position || 0)
    : Math.floor(document.getElementById('video-el').currentTime || 0);
  try {
    if (currentVideo && currentVideo.playback_mode === 'embedded') {
      throw new Error('La proyección entre dispositivos está disponible para enlaces Facebook con flujo MP4 directo. Envía el enlace original al otro dispositivo para usar su reproductor integrado.');
    }
    if (kind === 'roku') {
      if (currentVideo && (currentVideo.platform !== 'facebook' || currentVideo.playback_mode === 'embedded')) {
        throw new Error('Roku requiere un flujo MP4 directo. El contenido actual utiliza un reproductor web integrado.');
      }
      await invoke('cast_to_roku', { rokuIp: ip, id: currentVideo.id, fbUrl: currentVideo.fb_url, title: currentVideo.title, position: pos });
      document.getElementById('video-el').pause();
      document.getElementById('cast-msg').textContent = '🟣 ¡Enviado a Roku (' + ip + ')!';
    } else {
      if (!/^\d{6}$/.test(targetPin)) throw new Error('Falta el PIN de 6 dígitos del SFb2TV destino. Registra nuevamente el dispositivo con su PIN de Control QR.');
      await invoke('cast_to_ip', { targetIp: ip, targetPin, fbUrl: currentVideo.fb_url, position: pos });
      document.getElementById('video-el').pause();
      document.getElementById('cast-msg').textContent = '📺 ¡Enviado a ' + ip + '!';
    }
  } catch (e) { document.getElementById('cast-msg').textContent = String(e); }
};

function renderSavedDevices() {
  const devs = appSettings.saved_devices || [];
  document.getElementById('saved-devices-list').innerHTML = devs.map((d, i) => `
    <div class="qrow" style="margin-top:6px;">
      <span>${d.kind === 'roku' ? '🟣' : '📺'} <b>${escapeHtml(d.name)}</b> — ${escapeHtml(d.ip)}</span>
      <button onclick="removeSavedDevice(${i})">✕</button>
    </div>`).join('');
}
window.removeSavedDevice = (i) => { appSettings.saved_devices.splice(i, 1); renderSavedDevices(); };

function showModal(title, html) {
  document.getElementById('modal-title').textContent = title;
  document.getElementById('modal-body').innerHTML = html;
  document.getElementById('modal-overlay').classList.remove('hidden');
}

function escapeHtml(s) {
  return String(s || '').replace(/[&<>"']/g, m => ({ '&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;' }[m]));
}

document.querySelectorAll('.nav-btn').forEach(btn => {
  btn.onclick = () => {
    document.querySelectorAll('.nav-btn').forEach(b => b.classList.remove('active'));
    document.querySelectorAll('.tab').forEach(t => t.classList.remove('active'));
    btn.classList.add('active');
    document.getElementById('tab-' + btn.dataset.tab).classList.add('active');
  };
});

document.getElementById('btn-play').onclick = () => { const u = document.getElementById('fb-url').value.trim(); if (u) playFacebookUrl(u, 0); };
document.getElementById('btn-enqueue').onclick = async () => {
  const u = document.getElementById('fb-url').value.trim();
  if (u) { await invoke('add_to_queue', { fbUrl: u, title: null }); document.getElementById('fb-url').value = ''; refreshLists(); }
};
document.getElementById('btn-create-list').onclick = async () => {
  const name = document.getElementById('new-list-input').value.trim();
  if (name) { await invoke('create_list', { name }); document.getElementById('new-list-input').value = ''; refreshLists(); }
};
document.getElementById('btn-play-queue').onclick = playNextInQueue;
document.getElementById('btn-clear-history').onclick = async () => { await invoke('clear_history'); refreshLists(); };
document.getElementById('btn-back').onclick = closePlayer;
document.getElementById('btn-mode').onclick = cycleMode;
document.getElementById('btn-rotate').onclick = cycleRotate;
document.getElementById('btn-mirror').onclick = toggleMirror;
document.getElementById('btn-next').onclick = playNextInQueue;
document.getElementById('btn-add-to-list').onclick = () => currentVideo && openAddToListModal(currentVideo.title, currentVideo.fb_url);
document.getElementById('btn-share').onclick = () => currentVideo && openShareModal(currentVideo.title, currentVideo.fb_url);
document.getElementById('btn-cast').onclick = openCastModal;
document.getElementById('modal-close').onclick = () => document.getElementById('modal-overlay').classList.add('hidden');

document.getElementById('btn-download-pc').onclick = () => {
  if (!currentVideo) return;
  invoke('download_video_to_pc', { fbUrl: currentVideo.fb_url });
  clearInterval(dlPollTimer);
  dlPollTimer = setInterval(async () => {
    const st = await invoke('get_download_status');
    document.getElementById('dl-badge').textContent = st;
    if (st.startsWith('✅') || st.startsWith('Error')) clearInterval(dlPollTimer);
  }, 1200);
};

document.getElementById('speed-sel').onchange = (e) => {
  document.getElementById('video-el').playbackRate = parseFloat(e.target.value) || 1;
};

document.getElementById('sub-lang').onchange = async (e) => {
  if (!currentVideo) return;
  const lang = e.target.value;
  if (lang === 'off') {
    clearInterval(subPollTimer); setSubtitleSrc(null);
    document.getElementById('sub-badge').textContent = 'Subs apagados';
    await invoke('restart_subtitles', { id: currentVideo.id, lang: 'off' });
  } else {
    await invoke('restart_subtitles', { id: currentVideo.id, lang });
    startSubPolling(currentVideo.id, 'http://127.0.0.1:9876/subs/' + currentVideo.id + '.vtt');
  }
};

document.getElementById('btn-add-device').onclick = () => {
  const n = document.getElementById('dev-name').value.trim();
  const ip = document.getElementById('dev-ip').value.trim();
  const kind = document.getElementById('dev-kind').value;
  const pin = document.getElementById('dev-pin').value.trim();
  if (n && ip) {
    if (kind !== 'roku' && !/^\d{6}$/.test(pin)) {
      alert('Introduce el PIN de 6 dígitos que aparece en Control QR del dispositivo destino.');
      return;
    }
    appSettings.saved_devices = appSettings.saved_devices || [];
    appSettings.saved_devices.push({ name: n, ip, kind, pin: kind === 'roku' ? '' : pin });
    document.getElementById('dev-name').value = '';
    document.getElementById('dev-ip').value = '';
    document.getElementById('dev-pin').value = '';
    renderSavedDevices();
  }
};

document.getElementById('btn-save-settings').onclick = async () => {
  appSettings = {
    ...appSettings,
    auto_subs: document.getElementById('set-auto-subs').checked,
    sub_lang: document.getElementById('set-sub-lang').value,
    whisper_model: document.getElementById('set-whisper-model').value,
    sub_size: document.getElementById('set-sub-size').value,
    download_dir: document.getElementById('set-download-dir').value.trim(),
    download_mode: document.getElementById('set-download-mode').value
  };
  applySubSize();
  await invoke('save_settings', { settings: appSettings });
  alert('Ajustes guardados.');
};
document.getElementById('btn-clear-cache').onclick = async () => { await invoke('clear_temp_cache'); alert('Caché limpiada.'); };

document.getElementById('video-el').addEventListener('ended', playNextInQueue);
document.getElementById('video-el').addEventListener('error', async () => {
  if (await fallbackToOfficialEmbed()) return;
  const code = document.getElementById('video-el').error?.code || 0;
  const reasons = {
    1: 'Reproducción interrumpida.',
    2: 'Fallo de red al cargar el recurso (revisa el diagnóstico CDN).',
    3: 'El decodificador no pudo procesar el audio/vídeo.',
    4: 'Formato, códec o fuente no compatible.'
  };
  document.getElementById('player-title').textContent =
    reasons[code] || 'Error de reproducción multimedia no identificado.';
});
document.getElementById('player-overlay').addEventListener('mousemove', wakePlayerBar);
document.getElementById('video-el').addEventListener('pause', wakePlayerBar);
document.getElementById('video-el').addEventListener('play', wakePlayerBar);
window.addEventListener('resize', applyTransform);

function moveDirectionalFocus(direction, scopeSelector) {
  const selector = [
    `${scopeSelector} button`,
    `${scopeSelector} input`,
    `${scopeSelector} select`,
    `${scopeSelector} textarea`,
    `${scopeSelector} a[href]`,
    `${scopeSelector} [tabindex]`
  ].join(', ');
  const focusables = Array.from(document.querySelectorAll(selector))
    .filter(el => el.tabIndex >= 0 && !el.disabled && el.offsetParent !== null);
  const current = document.activeElement;

  if (!current || !focusables.includes(current)) {
    if (focusables[0]) focusables[0].focus();
    return;
  }

  const r0 = current.getBoundingClientRect();
  const cx0 = r0.left + r0.width / 2;
  const cy0 = r0.top + r0.height / 2;
  let best = null;
  let bestScore = Infinity;

  for (const el of focusables) {
    if (el === current) continue;
    const r = el.getBoundingClientRect();
    const dx = r.left + r.width / 2 - cx0;
    const dy = r.top + r.height / 2 - cy0;
    const inDirection =
      (direction === 'ArrowRight' && dx > 10) ||
      (direction === 'ArrowLeft' && dx < -10) ||
      (direction === 'ArrowDown' && dy > 10) ||
      (direction === 'ArrowUp' && dy < -10);
    if (!inDirection) continue;

    const score = (direction === 'ArrowLeft' || direction === 'ArrowRight')
      ? Math.abs(dx) + Math.abs(dy) * 2.5
      : Math.abs(dy) + Math.abs(dx) * 2.5;
    if (score < bestScore) { bestScore = score; best = el; }
  }

  if (best) best.focus();
}

document.addEventListener('keydown', (e) => {
  const active = document.activeElement;
  const inInput = ['INPUT', 'TEXTAREA', 'SELECT'].includes(active?.tagName);
  const modalOpen = !document.getElementById('modal-overlay').classList.contains('hidden');
  const playerOpen = !document.getElementById('player-overlay').classList.contains('hidden');
  const directions = ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'];
  const activateKeys = ['Enter', 'NumpadEnter', 'Select', 'DPAD_CENTER'];

  if (e.key === 'Escape' || e.key === 'GoBack' || e.key === 'BrowserBack') {
    if (modalOpen) document.getElementById('modal-overlay').classList.add('hidden');
    else if (playerOpen) closePlayer();
    return;
  }

  if (playerOpen && !modalOpen && !inInput) {
    wakePlayerBar();
    const video = document.getElementById('video-el');
    const focusInBar = document.getElementById('player-bar').contains(active);

    if (directions.includes(e.key)) {
      if (e.key === 'ArrowUp' || e.key === 'ArrowDown' || focusInBar) {
        e.preventDefault();
        moveDirectionalFocus(e.key, '#player-bar');
      } else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
        e.preventDefault();
        if (currentVideo && currentVideo.playback_mode === 'embedded' && currentVideo.platform === 'tiktok') {
          const delta = e.key === 'ArrowLeft' ? -5 : 5;
          sendTikTokCommand('seekTo', Math.max(0, (currentVideo.position || 0) + delta));
        } else if (currentVideo && currentVideo.playback_mode === 'embedded') {
          document.getElementById('sub-badge').textContent = 'Usa los controles del reproductor integrado';
        } else {
          video.currentTime = Math.max(0, (video.currentTime || 0) + (e.key === 'ArrowLeft' ? -5 : 5));
        }
      }
      return;
    }

    if (activateKeys.includes(e.key) && active?.matches('button,[tabindex="0"]')) {
      e.preventDefault();
      active.click();
      return;
    }

    if (e.key === ' ' || e.key === 'MediaPlayPause') {
      e.preventDefault();
      if (currentVideo && currentVideo.playback_mode === 'embedded' && currentVideo.platform === 'tiktok') {
        sendTikTokCommand(embeddedPlaying ? 'pause' : 'play');
      } else if (currentVideo && currentVideo.playback_mode === 'embedded') {
        document.getElementById('sub-badge').textContent = 'Usa los controles del reproductor integrado';
      } else {
        video.paused ? video.play() : video.pause();
      }
    } else if (e.key === 'MediaPlay') {
      if (currentVideo && currentVideo.playback_mode === 'embedded' && currentVideo.platform === 'tiktok') sendTikTokCommand('play');
      else if (!currentVideo || currentVideo.playback_mode !== 'embedded') video.play();
    } else if (e.key === 'MediaPause') {
      if (currentVideo && currentVideo.playback_mode === 'embedded' && currentVideo.platform === 'tiktok') sendTikTokCommand('pause');
      else if (!currentVideo || currentVideo.playback_mode !== 'embedded') video.pause();
    } else if (e.key.toLowerCase() === 'f') {
      if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
      else document.documentElement.requestFullscreen().catch(() => {});
    } else if (e.key.toLowerCase() === 'r') cycleRotate();
    else if (e.key.toLowerCase() === 'm') video.muted = !video.muted;
    else if (e.key.toLowerCase() === 's') {
      const sel = document.getElementById('sub-lang');
      sel.value = sel.value === 'off' ? (appSettings.sub_lang || 'es') : 'off';
      sel.dispatchEvent(new Event('change'));
    }
    return;
  }

  if (!inInput && directions.includes(e.key)) {
    e.preventDefault();
    if (modalOpen) moveDirectionalFocus(e.key, '#modal-overlay');
    else moveDirectionalFocus(e.key, '#app');
    return;
  }

  if (!inInput && activateKeys.includes(e.key) && active?.matches('[tabindex="0"]')) {
    e.preventDefault();
    active.click();
  }
});

(async () => {
  appSettings = await invoke('get_settings');
  document.getElementById('set-auto-subs').checked = appSettings.auto_subs;
  document.getElementById('set-sub-lang').value = appSettings.sub_lang || 'es';
  document.getElementById('set-whisper-model').value = appSettings.whisper_model || 'base';
  document.getElementById('set-sub-size').value = appSettings.sub_size || 'medium';
  document.getElementById('set-download-dir').value = appSettings.download_dir || '';
  document.getElementById('set-download-mode').value = appSettings.download_mode || 'mp4_vtt';
  applySubSize();
  renderSavedDevices();
  await refreshLists();

  const pair = await invoke('get_remote_pairing');
  document.getElementById('local-ip-label').textContent = pair.url;
  document.getElementById('pin-label').textContent = `PIN de seguridad: ${pair.pin}`;
  document.getElementById('remote-qr').innerHTML = `<div class="qr-wrap">${pair.svg}</div>`;

  listen('state-updated', refreshLists);
  listen('remote-cmd', (ev) => {
    const c = ev.payload;
    const v = document.getElementById('video-el');
    wakePlayerBar();
    if (c.action === 'play_now' && c.fb_url) playFacebookUrl(c.fb_url, c.position || 0);
    else if (c.action === 'play_pause') {
      if (currentVideo && currentVideo.playback_mode === 'embedded' && currentVideo.platform === 'tiktok') {
        sendTikTokCommand(embeddedPlaying ? 'pause' : 'play');
      } else if (currentVideo && currentVideo.playback_mode === 'embedded') {
        document.getElementById('sub-badge').textContent = 'Usa los controles del reproductor de Instagram';
      } else {
        v.paused ? v.play() : v.pause();
      }
    }
    else if (c.action === 'seek') {
      if (currentVideo && currentVideo.playback_mode === 'embedded' && currentVideo.platform === 'tiktok') {
        sendTikTokCommand('seekTo', Math.max(0, (currentVideo.position || 0) + (c.delta || 0)));
      } else if (!currentVideo || currentVideo.playback_mode !== 'embedded') {
        v.currentTime = Math.max(0, (v.currentTime || 0) + (c.delta || 0));
      }
    }
    else if (c.action === 'seek_to') {
      if (currentVideo && currentVideo.playback_mode === 'embedded' && currentVideo.platform === 'tiktok') sendTikTokCommand('seekTo', Math.max(0, c.time || 0));
      else if (!currentVideo || currentVideo.playback_mode !== 'embedded') v.currentTime = Math.max(0, c.time || 0);
    }
    else if (c.action === 'speed' && (!currentVideo || currentVideo.playback_mode !== 'embedded')) {
      v.playbackRate = c.speed || 1;
      document.getElementById('speed-sel').value = String(v.playbackRate);
    }
    else if (c.action === 'sub_lang' && c.lang) {
      const sel = document.getElementById('sub-lang');
      sel.value = c.lang;
      sel.dispatchEvent(new Event('change'));
    }
    else if (c.action === 'next') playNextInQueue();
    else if (c.action === 'rotate') cycleRotate();
    else if (c.action === 'mirror') toggleMirror();
    else if (c.action === 'mode') cycleMode();
  });
})();

document.getElementById('btn-about-toggle').onclick = () => {
  document.getElementById('about-drawer').classList.toggle('hidden');
};
document.getElementById('link-grener-mail').onclick = () => {
  invoke('open_external_url', { url: 'mailto:contacto@grenerchile.com?subject=Contacto%20GRENER%20-%20SFb2TV' }).catch(() => {});
};
document.getElementById('link-grener-repo').onclick = () => {
  invoke('open_external_url', { url: 'https://github.com/GRENERchile/smartfb2tv' }).catch(() => {});
};

// Soporte Android: botón Atrás del control remoto TV y recepción desde "Compartir -> SFb2TV"
window.onAndroidBackPressed = () => {
  if (!document.getElementById('modal-overlay').classList.contains('hidden')) {
    document.getElementById('modal-overlay').classList.add('hidden');
    return 'false';
  }
  if (!document.getElementById('player-overlay').classList.contains('hidden')) {
    closePlayer();
    return 'false';
  }
  return 'true';
};

window.onAndroidShared = (rawText) => {
  const match = String(rawText || '').match(/https?:\/\/\S+/i);
  const url = match ? match[0].replace(/[),.;]+$/, '') : String(rawText || '').trim();
  if (!url) return;
  document.getElementById('fb-url').value = url;

  showModal('Enlace recibido en SFb2TV', `
    <p id="shared-url" style="font-size:13px;word-break:break-all;color:#ccc;"></p>
    <button id="shared-play" class="primary" style="width:100%;margin:6px 0;">▶ Reproducir aquí</button>
    <button id="shared-queue" style="width:100%;margin:4px 0;">➕ Añadir a la cola</button>
    <div id="shared-device-actions"></div>
  `);

  document.getElementById('shared-url').textContent = url;
  document.getElementById('shared-play').addEventListener('click', () => {
    document.getElementById('modal-overlay').classList.add('hidden');
    playFacebookUrl(url, 0);
  });
  document.getElementById('shared-queue').addEventListener('click', async () => {
    await invoke('add_to_queue', { fbUrl: url, title: 'Enviado desde Android' });
    document.getElementById('modal-overlay').classList.add('hidden');
    refreshLists();
  });

  const actions = document.getElementById('shared-device-actions');
  const devices = appSettings.saved_devices || [];
  devices.forEach(device => {
    const button = document.createElement('button');
    button.style.width = '100%';
    button.style.margin = '4px 0';
    if (device.kind === 'roku') {
      button.style.background = '#662d91';
      button.style.fontWeight = '700';
      button.textContent = `🟣 Ver directo en ${device.name} (${device.ip})`;
      button.addEventListener('click', () => sendSharedToRoku(device.ip, url));
    } else {
      button.textContent = `📺 Enviar a ${device.name} (${device.ip})`;
      button.addEventListener('click', () => sendSharedToSfb(device.ip, url, device.pin || ''));
    }
    actions.appendChild(button);
  });
  if (!devices.length) {
    const note = document.createElement('p');
    note.textContent = 'No hay otras pantallas guardadas.';
    actions.appendChild(note);
  }
};

window.sendSharedToRoku = async (ip, url) => {
  try {
    await invoke('cast_to_roku', { rokuIp: ip, id: '', fbUrl: url, title: 'Enviado desde Móvil', position: 0 });
    document.getElementById('modal-overlay').classList.add('hidden');
    alert('🟣 ¡Enviado a Roku!');
  } catch (e) { alert(e); }
};
window.sendSharedToSfb = async (ip, url, targetPin = '') => {
  try {
    if (!/^\d{6}$/.test(targetPin)) throw new Error('Falta el PIN de 6 dígitos del SFb2TV destino.');
    await invoke('cast_to_ip', { targetIp: ip, targetPin, fbUrl: url, position: 0 });
    document.getElementById('modal-overlay').classList.add('hidden');
    alert('📺 ¡Enviado!');
  } catch (e) { alert(e); }
};
