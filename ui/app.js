'use strict';

/* ============================================================
   KINDRED — UI controller
   Local-only League companion. No remote data, no telemetry.
   ============================================================ */

const APP_VERSION = '0.3.0';
const DD_VERSION = '16.23.1';
const DD_PATCH = '16.23';
const AUTOMATION_KEY = 'kindred.automation.v1';
const AUTOMATION_VERSION = 2;
const RANK_VISUAL_KEY = 'kindred.rankVisual.v1';
const RARITY_FILTERS = [
  { key: 'all', label: 'Todos' },
  { key: 'common', label: 'Comum' },
  { key: 'rare', label: 'Raro' },
  { key: 'epic', label: 'Épico' },
  { key: 'legendary', label: 'Lendário' }
];
const ROLE_ORDER = ['top', 'jungle', 'mid', 'bottom', 'support'];
const ROLE_LABEL = { top: 'Topo', jungle: 'Jungle', mid: 'Mid', bottom: 'Bot', support: 'Suporte' };
const TIER_LABEL = {
  IRON: 'Ferro', BRONZE: 'Bronze', SILVER: 'Prata', GOLD: 'Ouro', PLATINUM: 'Platina',
  EMERALD: 'Esmeralda', DIAMOND: 'Diamante', MASTER: 'Mestre', GRANDMASTER: 'Grão-Mestre',
  CHALLENGER: 'Desafiante', UNRANKED: 'Sem elo', NA: 'Sem elo'
};
const TIER_FILE = {
  IRON: 'iron', BRONZE: 'bronze', SILVER: 'silver', GOLD: 'gold', PLATINUM: 'platinum',
  EMERALD: 'emerald', DIAMOND: 'diamond', MASTER: 'master', GRANDMASTER: 'grandmaster',
  CHALLENGER: 'challenger'
};
const VIEW_META = {
  dashboard: { title: 'Visão geral', search: 'Buscar partidas e campeões…', enabled: true },
  champions: { title: 'Campeões', search: 'Buscar campeão…', enabled: true },
  matches: { title: 'Partidas', search: 'Buscar por campeão ou fila…', enabled: true },
  accounts: { title: 'Contas', search: 'Buscar conta, usuário ou servidor…', enabled: true },
  profile: { title: 'Perfil', search: 'Busca não disponível nesta página', enabled: false },
  friends: { title: 'Amigos', search: 'Buscar amigo…', enabled: true },
  automation: { title: 'Automação', search: 'Busca não disponível nesta página', enabled: false },
  tools: { title: 'Ferramentas', search: 'Busca não disponível nesta página', enabled: false },
  about: { title: 'Sobre', search: 'Busca não disponível nesta página', enabled: false },
  settings: { title: 'Ajustes', search: 'Busca não disponível nesta página', enabled: false }
};
const CHAMPION_CATALOG = Array.isArray(window.__CHAMPION_CATALOG__) ? window.__CHAMPION_CATALOG__ : [];

const CATALOG = CHAMPION_CATALOG.map(function (row) {
  return { id: row[0], key: row[1], name: row[2], title: row[3] };
});
const CATALOG_BY_ID = new Map(CATALOG.map(function (c) { return [c.id, c]; }));
const CATALOG_BY_KEY = new Map(CATALOG.map(function (c) { return [c.key, c]; }));

const tauri = window.__TAURI__ || null;
const invoke = tauri && tauri.core && typeof tauri.core.invoke === 'function' ? tauri.core.invoke : null;

/* ---------- small utilities ---------- */

function $(selector, root) { return (root || document).querySelector(selector); }
function $$(selector, root) { return Array.prototype.slice.call((root || document).querySelectorAll(selector)); }
function setText(el, value) { if (el) el.textContent = value == null ? '' : String(value); }
function on(el, event, handler) { if (el) el.addEventListener(event, handler); }
function setHidden(el, hidden) { if (el) el.classList.toggle('hidden', Boolean(hidden)); }
function norm(value) {
  return String(value == null ? '' : value).normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().trim();
}
function esc(value) {
  return String(value == null ? '' : value).replace(/[&<>"']/g, function (c) {
    return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c];
  });
}
function icon(name, extra) {
  return '<span class="icon ' + name + (extra ? ' ' + extra : '') + '" aria-hidden="true"></span>';
}
function plural(n, one, many) { return n === 1 ? one : many; }
function fmtInt(n) {
  const value = Number(n);
  return Number.isFinite(value) ? value.toLocaleString('pt-BR') : '—';
}
function fmtCompact(n) {
  const value = Number(n);
  if (!Number.isFinite(value)) return '—';
  if (value >= 1000000) return (value / 1000000).toFixed(1).replace('.', ',') + ' mi';
  if (value >= 1000) return (value / 1000).toFixed(1).replace('.', ',') + ' mil';
  return String(value);
}
function pct(part, total) {
  if (!total) return 0;
  return Math.round((part / total) * 100);
}
function pad2(n) { return n < 10 ? '0' + n : String(n); }
function fmtDuration(seconds) {
  const s = Math.max(0, Number(seconds) || 0);
  if (s >= 3600) return Math.floor(s / 3600) + ':' + pad2(Math.floor((s % 3600) / 60)) + ':' + pad2(Math.floor(s % 60));
  return Math.floor(s / 60) + ':' + pad2(Math.floor(s % 60));
}
function fmtDate(iso) {
  if (!iso) return '—';
  const d = new Date(iso);
  if (isNaN(d.getTime())) return '—';
  return d.toLocaleString('pt-BR', { day: '2-digit', month: '2-digit', year: 'numeric', hour: '2-digit', minute: '2-digit' });
}
function fmtDateShort(iso) {
  if (!iso) return '—';
  const d = new Date(iso);
  if (isNaN(d.getTime())) return '—';
  return d.toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit' });
}
function fmtTime(iso) {
  if (!iso) return '';
  const d = new Date(iso);
  if (isNaN(d.getTime())) return '';
  return d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
}
function ageLabel(iso) {
  if (!iso) return '—';
  const d = new Date(iso);
  if (isNaN(d.getTime())) return '—';
  const diff = Date.now() - d.getTime();
  if (diff < 0) return 'agora';
  if (diff < 60000) return 'agora';
  if (diff < 3600000) return 'há ' + Math.floor(diff / 60000) + ' min';
  if (diff < 86400000) return 'há ' + Math.floor(diff / 3600000) + ' h';
  if (diff < 604800000) return 'há ' + Math.floor(diff / 86400000) + ' d';
  return d.toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit' });
}
function initials(name) {
  const parts = String(name || '?').trim().replace(/[^A-Za-z0-9À-ÿ ]/g, ' ').split(/\s+/).filter(Boolean);
  if (!parts.length) return '?';
  return (parts[0].charAt(0) + (parts[1] ? parts[1].charAt(0) : '')).toUpperCase();
}
function errText(error) {
  if (!error) return 'Falha inesperada.';
  if (typeof error === 'string') return error;
  if (error.message) return String(error.message);
  return String(error);
}
function hasText(value) { return String(value == null ? '' : value).trim().length > 0; }
function contains(haystack, needle) { return norm(haystack).indexOf(norm(needle)) >= 0; }
function isConnectionError(message) {
  const m = norm(message);
  return m.indexOf('lockfile') >= 0 || m.indexOf('lcu') >= 0 || m.indexOf('conexao') >= 0 ||
    m.indexOf('conexão') >= 0 || m.indexOf('cliente') >= 0 || m.indexOf('timeout') >= 0;
}
function isMissingCommand(message) {
  const m = norm(message);
  return m.indexOf('not found') >= 0 || m.indexOf('nao encontrado') >= 0 ||
    m.indexOf('não encontrado') >= 0 || m.indexOf('unknown command') >= 0 ||
    m.indexOf('comando') >= 0;
}

/* ---------- formatting domain ---------- */

function championById(id) { return CATALOG_BY_ID.get(Number(id)) || null; }
function championByName(name) {
  if (!name) return null;
  const direct = CATALOG_BY_KEY.get(String(name));
  if (direct) return direct;
  const n = norm(name);
  return CATALOG.find(function (c) { return norm(c.name) === n || norm(c.key) === n; }) || null;
}
function championFor(id, name) { return championById(id) || championByName(name); }
function championIconSrc(id, name) {
  const visual = S.visuals[Number(id)];
  if (visual && String(visual).indexOf('data:') === 0) return visual;
  const c = championFor(id, name);
  if (c) return 'assets/riot/champions/' + c.id + '.png';
  return 'assets/branding/champion-silhouette.svg';
}
function champImg(id, name, cls, alt) {
  return '<img class="' + (cls || '') + '" src="' + esc(championIconSrc(id, name)) + '" alt="' + esc(alt || '') + '" loading="lazy" />';
}
function tierKey(tier) {
  const key = norm(tier).toUpperCase().replace(/[^A-Z]/g, '');
  if (key === 'PLATINA') return 'PLATINUM';
  if (key === 'ESMERALDA') return 'EMERALD';
  if (key === 'DIAMANTE') return 'DIAMOND';
  if (key === 'MESTRE') return 'MASTER';
  if (key === 'GRAOMESTRE' || key === 'GRAO-MESTRE') return 'GRANDMASTER';
  if (key === 'DESAFIANTE') return 'CHALLENGER';
  if (key === 'UNRANKED' || key === 'NA' || key === '') return 'UNRANKED';
  return key;
}
function tierLabel(tier) { return TIER_LABEL[tierKey(tier)] || (tier || 'Sem elo'); }
function rankEmblem(tier) {
  const file = TIER_FILE[tierKey(tier)] || 'unranked';
  return 'assets/riot/ranks/' + file + '.png';
}
function rankText(rank) {
  if (!rank || !rank.tier || tierKey(rank.tier) === 'UNRANKED') return 'Sem elo';
  const tier = tierLabel(rank.tier);
  const div = rank.division && String(rank.division).toUpperCase() !== 'NA' ? ' ' + rank.division : '';
  return tier + div;
}
function rankLp(rank) {
  if (!rank) return '—';
  return fmtInt(rank.lp) + ' LP';
}
function loadRankVisual() {
  try {
    const raw = window.localStorage.getItem(RANK_VISUAL_KEY);
    if (!raw) return null;
    const value = JSON.parse(raw);
    if (!value || !TIER_FILE[String(value.tier || '').toUpperCase()]) return null;
    if (value.mode === 'timed' && (!value.expiresAt || Number(value.expiresAt) <= Date.now())) {
      window.localStorage.removeItem(RANK_VISUAL_KEY);
      return null;
    }
    return {
      tier: String(value.tier).toUpperCase(),
      division: String(value.division || 'IV').toUpperCase(),
      lp: Math.max(0, Math.min(9999, Number(value.lp) || 0)),
      mode: value.mode === 'permanent' ? 'permanent' : 'timed',
      expiresAt: Number(value.expiresAt) || 0
    };
  } catch (_) { return null; }
}

function rankOverrideRank() {
  const visual = S.rankVisual;
  if (!visual) return null;
  const base = (S.dash && S.dash.solo) || (S.profileVisual && S.profileVisual.solo) || {};
  return {
    queue: 'RANKED_SOLO_5x5',
    tier: visual.tier,
    division: visual.division,
    lp: visual.lp,
    wins: Number(base.wins) || 0,
    losses: Number(base.losses) || 0,
    provisional: false
  };
}

function effectiveSoloRank() {
  return rankOverrideRank() || (S.dash && S.dash.solo) || (S.profileVisual && S.profileVisual.solo) || null;
}

function expireRankVisual() {
  if (!S.rankVisual || S.rankVisual.mode !== 'timed' || Number(S.rankVisual.expiresAt) > Date.now()) return;
  saveRankVisual(null);
  S.rankMode = 'session';
  if (S.view === 'profile') renderRankCustomizer();
  if (S.view === 'dashboard' && S.dash) renderDashboard();
  toast('O visual de elo temporário expirou. Rank original restaurado.', 'success');
}

function rankVisualLabel(visual) {
  if (!visual) return 'original';
  if (visual.mode === 'permanent') return 'visual permanente';
  if (visual.mode === 'timed') {
    return 'visual até ' + new Date(visual.expiresAt).toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
  }
  return 'visual até fechar';
}

function saveRankVisual(visual) {
  S.rankVisual = visual;
  try {
    if (!visual) window.localStorage.removeItem(RANK_VISUAL_KEY);
    else if (visual.mode === 'permanent' || visual.mode === 'timed') {
      window.localStorage.setItem(RANK_VISUAL_KEY, JSON.stringify(visual));
    } else {
      window.localStorage.removeItem(RANK_VISUAL_KEY);
    }
  } catch (_) { toast('Não foi possível salvar o visual neste computador.', 'error'); }
}

function rarityKey(value) {
  const raw = norm(value).toUpperCase();
  if (!raw) return 'common';
  if (raw.indexOf('LEGEND') >= 0 || raw.indexOf('MYTH') >= 0 || raw.indexOf('MITIC') >= 0 ||
    raw.indexOf('MASTER') >= 0 || raw.indexOf('GRANDMASTER') >= 0 || raw.indexOf('CHALLENGER') >= 0 ||
    raw.indexOf('LENDAR') >= 0) return 'legendary';
  if (raw.indexOf('EPIC') >= 0 || raw.indexOf('EPICO') >= 0 || raw.indexOf('PLATINUM') >= 0 ||
    raw.indexOf('EMERALD') >= 0 || raw.indexOf('DIAMOND') >= 0) return 'epic';
  if (raw.indexOf('RARE') >= 0 || raw.indexOf('RARO') >= 0 || raw.indexOf('SILVER') >= 0 ||
    raw.indexOf('GOLD') >= 0) return 'rare';
  return 'common';
}

function rarityFromLevel(level) { return rarityKey(level); }
function rarityLabel(key) {
  const found = RARITY_FILTERS.find(function (item) { return item.key === key; });
  return found ? found.label : 'Comum';
}
function rarityTag(key) {
  const safe = rarityKey(key);
  return '<span class="rarity-tag" data-rarity="' + safe + '">' + esc(rarityLabel(safe)) + '</span>';
}


function avatarData(data) {
  return typeof data === 'string' && data.indexOf('data:image/') === 0 ? data : '';
}
function avatarHtml(name, data, extraClass) {
  const url = avatarData(data);
  return '<span class="account-avatar ' + (extraClass || '') + '">' +
    '<span class="account-avatar-initials">' + esc(initials(name || '?')) + '</span>' +
    (url ? '<img src="' + esc(url) + '" alt="" data-avatar-image />' : '') + '</span>';
}
function detailAvatarHtml(name, data) {
  const url = avatarData(data);
  return '<div class="detail-icon"><span class="detail-icon-initials">' + esc(initials(name || '?')) + '</span>' +
    (url ? '<img src="' + esc(url) + '" alt="" data-avatar-image />' : '') + '</div>';
}
function bindAvatarFallbacks(root) {
  if (!root) return;
  $$('img[data-avatar-image]', root).forEach(function (img) {
    img.addEventListener('error', function () { img.remove(); }, { once: true });
  });
}
function rankWinrate(rank) {
  if (!rank) return 0;
  const total = Number(rank.wins || 0) + Number(rank.losses || 0);
  return pct(Number(rank.wins || 0), total);
}
function queueLabel(queue) {
  const raw = String(queue || '').trim();
  if (!raw) return 'Partida';
  const key = raw.toUpperCase();
  const map = {
    '420': 'Solo/Duo', '440': 'Flex', '450': 'ARAM', '400': 'Normal', '430': 'Normal',
    '490': 'Normal rápido', '1700': 'Arena', '1710': 'Arena', '900': 'URF', '1020': 'Um por Todos',
    'RANKED_SOLO_5X5': 'Solo/Duo', 'RANKED_FLEX_SR': 'Flex', 'ARAM': 'ARAM',
    'NORMAL': 'Normal', 'NORMAL_DRAFT': 'Normal', 'NORMAL_BLIND': 'Normal',
    'URF': 'URF', 'ARENA': 'Arena', 'CHERRY': 'Arena', 'ONE_FOR_ALL': 'Um por Todos'
  };
  return map[key] || raw;
}
function phaseLabel(phase) {
  const key = String(phase || '').toLowerCase();
  const map = {
    none: 'Conectado', lobby: 'No lobby', matchmaking: 'Procurando partida',
    readycheck: 'Partida encontrada', champselect: 'Seleção de campeões',
    gameStart: 'Iniciando partida', inprogress: 'Em partida', waitingforstats: 'Fim de partida',
    endofgame: 'Fim de partida', terminatedInError: 'Partida encerrada', dodge: 'Seleção cancelada'
  };
  return map[key] || (phase ? String(phase) : 'Conectado');
}
function normalizeRole(role) {
  const key = norm(role).toUpperCase().replace(/[^A-Z]/g, '');
  if (!key) return '';
  if (key === 'TOP') return 'top';
  if (key === 'JUNGLE') return 'jungle';
  if (key === 'MIDDLE' || key === 'MID') return 'mid';
  if (key === 'BOTTOM' || key === 'BOT' || key === 'ADC' || key === 'CARRY') return 'bottom';
  if (key === 'UTILITY' || key === 'SUPPORT' || key === 'SUP') return 'support';
  return '';
}
function roleLabel(role) { return ROLE_LABEL[normalizeRole(role)] || (role || '—'); }
function availabilityInfo(value) {
  const key = norm(value);
  if (key === 'online' || key === 'chat' || key === 'mobile') return { label: 'Online', cls: 'online' };
  if (key === 'dnd' || key === 'busy') return { label: 'Não perturbe', cls: 'dnd' };
  if (key === 'away' || key === 'idle') return { label: 'Ausente', cls: 'away' };
  return { label: 'Offline', cls: 'offline' };
}
function kdaText(m) {
  return (m.kills || 0) + ' / ' + (m.deaths || 0) + ' / ' + (m.assists || 0);
}
function kdaRatio(m) {
  const d = Number(m.deaths || 0);
  const value = (Number(m.kills || 0) + Number(m.assists || 0)) / (d === 0 ? 1 : d);
  return value.toFixed(1).replace('.', ',');
}
function provText(prov) {
  if (!prov) return '';
  const source = norm(prov.source) === 'lcu' ? 'LCU' : (norm(prov.source) === 'manual' ? 'manual' : 'local');
  const when = prov.captured_at ? fmtDateShort(prov.captured_at) : '';
  const confidence = prov.confidence ? String(prov.confidence).toLowerCase() : '';
  return source + (when ? ' · ' + when : '') + (confidence && confidence !== 'high' ? ' · ' + confidence : '');
}
function provStale(prov) {
  if (!prov || !prov.captured_at) return false;
  const t = new Date(prov.captured_at).getTime();
  return Number.isFinite(t) && Date.now() - t > 7 * 86400000;
}

/* ---------- automation storage ---------- */

function blankPriorities() {
  return { top: [], jungle: [], mid: [], bottom: [], support: [] };
}
function defaultAutomation() {
  return {
    version: AUTOMATION_VERSION,
    master: false,
    pick: { enabled: true, mode: 'lock', priorities: blankPriorities(), fallback: [], fillAutofill: true },
    ban: { enabled: false, priorities: blankPriorities(), fallback: [] }
  };
}
function cleanIds(list) {
  const seen = new Set();
  const out = [];
  (Array.isArray(list) ? list : []).forEach(function (id) {
    const n = Number(id);
    if (!Number.isFinite(n) || n <= 0 || seen.has(n)) return;
    seen.add(n);
    out.push(n);
  });
  return out;
}
function normalizeAutomation(raw) {
  const base = defaultAutomation();
  if (!raw || typeof raw !== 'object') return base;
  const out = base;
  const legacy = Number(raw.version) < AUTOMATION_VERSION;
  out.master = Boolean(raw.master);
  ['pick', 'ban'].forEach(function (kind) {
    const src = raw[kind] && typeof raw[kind] === 'object' ? raw[kind] : {};
    out[kind].enabled = src.enabled === undefined ? out[kind].enabled : Boolean(src.enabled);
    if (kind === 'pick') {
      out.pick.mode = legacy ? 'lock' : (src.mode === 'lock' ? 'lock' : 'hover');
      out.pick.fillAutofill = src.fillAutofill === undefined ? true : Boolean(src.fillAutofill);
    }
    ROLE_ORDER.forEach(function (role) {
      const srcPriorities = src.priorities && typeof src.priorities === 'object' ? src.priorities : {};
      out[kind].priorities[role] = cleanIds(srcPriorities[role]);
    });
    out[kind].fallback = cleanIds(src.fallback);
  });
  return out;
}
function loadAutomationConfig() {
  try {
    const raw = window.localStorage.getItem(AUTOMATION_KEY);
    return raw ? normalizeAutomation(JSON.parse(raw)) : defaultAutomation();
  } catch (_) {
    return defaultAutomation();
  }
}
function saveAutomationConfig() {
  try {
    window.localStorage.setItem(AUTOMATION_KEY, JSON.stringify(S.auto));
  } catch (_) {
    toast('Não foi possível salvar a configuração local.', 'error');
    return;
  }
  const saved = $('#auto-saved');
  if (saved) {
    setText(saved, 'Salvo agora');
    window.clearTimeout(S.savedTimer);
    S.savedTimer = window.setTimeout(function () { setText(saved, 'Salvo localmente'); }, 1600);
  }
  S.auto.master = Boolean(S.auto.master);
  updateAutoNav();
}

/* ---------- state ---------- */

const S = {
  unlocked: false,
  view: 'dashboard',
  query: '',
  status: null,
  settings: null,
  accounts: [],
  accountsLoaded: false,
  selectedId: null,
  detail: null,
  detailBusy: false,
  dash: null,
  dashAt: 0,
  dashBusy: false,
  dashError: '',
  matches: [],
  matchesAt: 0,
  matchesBusy: false,
  matchesError: '',
  mastery: null,
  masteryAt: 0,
  masteryBusy: false,
  masteryError: '',
  champFilter: 'mastery',
  friends: [],
  friendsAt: 0,
  friendsBusy: false,
  friendsError: '',
  friendsSelected: new Set(),
  profileVisual: null,
  profileAt: 0,
  profileBusy: false,
  profileError: '',
  rankVisual: loadRankVisual(),
  rankMode: (loadRankVisual() || {}).mode || 'session',
  rankBusy: false,
  titles: null,
  titlesBusy: false,
  banners: null,
  tokens: null,
  tokenSlots: [0, 0, 0],
  tokenCatalog: [],
  tokensBusy: false,
  tokensError: '',
  visuals: {},
  visualsAt: 0,
  visualsBusy: false,
  lcu: { riot: false, league: false },
  lcuAt: 0,
  lcuBusy: false,
  auto: loadAutomationConfig(),
  autoState: null,
  autoStateAt: 0,
  autoBusy: false,
  autoError: '',
  autoLog: [],
  autoSessionPaused: false,
  autoActedSig: '',
  autoLastErrorAt: 0,
  autoBusyUntil: 0,
  savedTimer: null,
  lockMode: 'setup',
  lockBusy: false,
  acceptBusy: false,
  lastAutoAcceptAt: 0,
  lastTouchAt: 0,
  update: null,
  updateBusy: false,
  timers: {},
  eventsBound: false
};

/* ---------- invoke ---------- */

function call(name, args) {
  if (!invoke) {
    return Promise.reject(new Error('Backend Tauri indisponível. Abra o KINDRED pelo aplicativo.'));
  }
  return invoke(name, args || {}).catch(function (error) {
    return Promise.reject(new Error(errText(error)));
  });
}

/* ---------- toast / modal ---------- */

function toast(message, tone) {
  const root = $('#toasts');
  if (!root) return;
  const kind = tone === 'error' ? 'error' : (tone === 'success' ? 'success' : '');
  const el = document.createElement('div');
  el.className = 'toast ' + kind;
  el.setAttribute('role', 'status');
  el.innerHTML = icon(kind === 'error' ? 'alert' : 'check') + '<span>' + esc(message) + '</span>';
  root.appendChild(el);
  while (root.children.length > 4) root.removeChild(root.firstElementChild);
  window.setTimeout(function () {
    el.classList.add('leaving');
    window.setTimeout(function () { if (el.parentNode) el.parentNode.removeChild(el); }, 180);
  }, kind === 'error' ? 6000 : 4200);
}

let modalClose = null;
function closeModal() {
  if (modalClose) {
    const fn = modalClose;
    modalClose = null;
    fn(false);
  }
}
function openModal(html, setup, onClose) {
  closeModal();
  const root = $('#modal-root');
  if (!root) return null;
  const overlay = document.createElement('div');
  overlay.className = 'modal-backdrop';
  overlay.innerHTML = html;
  root.appendChild(overlay);
  const previous = document.activeElement;
  let closed = false;
  const focusables = function () {
    return $$('button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])', overlay).filter(function (el) {
      return !el.disabled && el.getClientRects().length > 0;
    });
  };
  function close(notify) {
    if (closed) return;
    closed = true;
    if (modalClose === close) modalClose = null;
    overlay.remove();
    document.removeEventListener('keydown', onKey);
    if (previous && previous.focus) { try { previous.focus(); } catch (_) {} }
    if (notify !== false && onClose) {
      const fn = onClose;
      onClose = null;
      fn();
    }
  }
  modalClose = close;
  overlay.addEventListener('mousedown', function (event) {
    if (event.target === overlay) close(true);
  });
  $$('[data-close]', overlay).forEach(function (button) {
    button.addEventListener('click', function () { close(true); });
  });
  function onKey(event) {
    if (event.key === 'Escape') { event.preventDefault(); close(true); return; }
    if (event.key !== 'Tab') return;
    const list = focusables();
    if (!list.length) return;
    const first = list[0];
    const last = list[list.length - 1];
    if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last.focus(); }
    else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first.focus(); }
  }
  document.addEventListener('keydown', onKey);
  if (setup) setup(overlay, close);
  window.setTimeout(function () {
    const target = overlay.querySelector('[data-autofocus]') || focusables()[0];
    if (target && target.focus) target.focus();
  }, 20);
  return close;
}
function modalError(root, message) {
  const el = root ? root.querySelector('.modal-error') : null;
  if (el) el.textContent = message || '';
}
function setBusy(button, busy) {
  if (!button) return;
  button.disabled = Boolean(busy);
  button.classList.toggle('is-busy', Boolean(busy));
  if (busy) button.setAttribute('aria-busy', 'true');
  else button.removeAttribute('aria-busy');
}
function formModal(title, description, body, submitLabel, danger, wide) {
  return '<div class="modal' + (wide ? ' wide' : '') + '" role="dialog" aria-modal="true" aria-labelledby="modal-title">' +
    '<form novalidate>' +
      '<div class="modal-head"><div><h2 id="modal-title">' + esc(title) + '</h2><p>' + esc(description || '') + '</p></div>' +
        '<button type="button" class="icon-btn close-x" data-close aria-label="Fechar">×</button></div>' +
      '<div class="modal-body">' + body + '<div class="modal-error error-text" role="alert"></div></div>' +
      '<div class="modal-foot"><button type="button" class="btn ghost" data-close>Cancelar</button>' +
        '<button type="submit" class="btn ' + (danger ? 'danger primary' : 'primary') + '">' + esc(submitLabel) + '</button></div>' +
    '</form></div>';
}
function confirmDialog(title, message, confirmLabel, danger) {
  return new Promise(function (resolve) {
    let done = false;
    const html = '<div class="modal" role="dialog" aria-modal="true" aria-labelledby="modal-title">' +
      '<div class="modal-head"><div><h2 id="modal-title">' + esc(title) + '</h2><p>' + esc(message) + '</p></div>' +
        '<button type="button" class="icon-btn close-x" data-close aria-label="Fechar">×</button></div>' +
      '<div class="modal-foot"><button type="button" class="btn ghost" data-close>Cancelar</button>' +
        '<button type="button" class="btn ' + (danger ? 'danger primary' : 'primary') + '" id="confirm-yes">' + esc(confirmLabel || 'Confirmar') + '</button></div></div>';
    openModal(html, function (root, close) {
      root.querySelector('#confirm-yes').addEventListener('click', function () {
        done = true;
        close(false);
        resolve(true);
      });
    }, function () {
      if (!done) resolve(false);
    });
  });
}

/* ---------- catalog / visuals ---------- */

function registerVisuals(list) {
  (Array.isArray(list) ? list : []).forEach(function (v) {
    if (v && v.id) S.visuals[Number(v.id)] = v.icon || '';
  });
  S.visualsAt = Date.now();
}
async function loadVisuals() {
  if (S.visualsBusy || Date.now() - S.visualsAt < 60000) return;
  S.visualsBusy = true;
  try {
    registerVisuals(await call('live_champion_visuals'));
    if (S.view === 'dashboard') renderDashboard();
    if (S.view === 'champions') renderChampionGrid();
  } catch (_) {
    /* Local Data Dragon art remains the source of truth. */
  } finally {
    S.visualsBusy = false;
  }
}
function masteryById() {
  const map = new Map();
  (S.mastery || []).forEach(function (m) { if (m && m.id) map.set(Number(m.id), m); });
  return map;
}
function masteryCount() {
  return (S.mastery || []).filter(function (m) { return Number(m.mastery_level || 0) > 0 || Number(m.mastery_points || 0) > 0; }).length;
}

/* ---------- lock / boot ---------- */

function applyStatus(status) {
  if (!status) return;
  S.status = status;
  if (status.settings) S.settings = status.settings;
  setText($('#patch-pill'), 'PATCH ' + DD_PATCH);
  setText($('#app-version'), status.version || APP_VERSION);
  setText($('#side-version'), 'v' + (status.version || APP_VERSION));
  setText($('#menu-version'), 'v' + (status.version || APP_VERSION));
  setText($('#lock-version'), 'v' + (status.version || APP_VERSION));
  setText($('#vault-path'), status.data_dir || '—');
  setText($('#tool-data-path'), status.data_dir || '—');
  const has = Boolean(status.has_master_password);
  setText($('#vault-pill'), has ? 'Senha mestra ativa' : 'Chave do Windows');
  setText($('#side-vault'), has ? 'Protegido' : 'Dados locais');
  setText($('#side-vault-sub'), has ? 'senha mestra ativa' : 'protegidos neste PC');
  const desc = has
    ? 'O KINDRED pede a senha mestra a cada abertura. Ela não é armazenada no arquivo.'
    : 'O KINDRED está sem senha mestra, selado pelo DPAPI deste usuário Windows.';
  setText($('#master-desc'), desc);
  setText($('#change-master'), has ? 'Trocar senha mestra' : 'Adicionar senha mestra');
  setHidden($('#remove-master'), !has);
  const remembered = Boolean(status.remember_device);
  setText($('#remember-desc'), has
    ? (remembered
      ? 'A senha mestra está lembrada neste dispositivo, selada pelo DPAPI. Qualquer pessoa com acesso à sua conta do Windows pode abrir o KINDRED.'
      : 'A senha mestra não está lembrada neste dispositivo.')
    : 'Sem senha mestra, a chave é selada pelo DPAPI deste usuário Windows.');
  setHidden($('#forget-remember'), !has || !remembered);
  if ($('#auto-accept')) $('#auto-accept').checked = Boolean(status.settings && status.settings.auto_accept_ready_check);
  if ($('#settings-form')) renderSettings();
}

function bootFail(message) {
  const boot = $('#boot');
  if (!boot) return;
  boot.classList.remove('hidden');
  $('#lock').classList.add('hidden');
  $('#shell').classList.add('hidden');
  boot.innerHTML = '<img class="boot-mark" src="assets/branding/kindred-mark.svg" alt="" />' +
    '<div class="boot-word">KINDRED</div>' +
    '<p class="boot-error">' + esc(message) + '</p>' +
    '<button type="button" class="btn primary" id="boot-retry">Tentar de novo</button>' +
    '<p class="fan-note">Ferramenta de fã não oficial. Nenhum dado de demonstração foi carregado.</p>';
  const retry = $('#boot-retry');
  if (retry) retry.addEventListener('click', function () { window.location.reload(); });
}

function showLock(mode, status, notice) {
  if (status) S.status = status;
  if (status && status.settings) S.settings = status.settings;
  S.lockMode = mode;
  S.lockBusy = false;
  $('#boot').classList.add('hidden');
  $('#shell').classList.add('hidden');
  $('#lock').classList.remove('hidden');
  const create = mode === 'setup';
  const has = Boolean(S.status && S.status.has_master_password);
  setText($('#lock-title'), create ? 'Começar no KINDRED' : 'Abrir o KINDRED');
  setText($('#lock-subtitle'), create ? 'Dados locais · só neste PC' : 'Dados locais · neste PC');
  setText($('#lock-desc'), notice || (create
    ? 'Reúna suas contas em um arquivo protegido neste computador. Nada é enviado para a internet.'
    : (has ? 'Digite a senha mestra para abrir o KINDRED. Ela nunca sai deste computador.' : 'O KINDRED usa a chave DPAPI deste usuário Windows. Clique para abrir.')));
  setHidden($('#master-toggle-row'), !create);
  setHidden($('#master-fields'), !create && !has);
  setHidden($('#lock-confirm-field'), !create);
  setHidden($('#remember-row'), create ? !($('#use-master') && $('#use-master').checked) : !has);
  setText($('#lock-submit'), create ? 'Começar' : 'Abrir');
  $('#lock-submit').classList.toggle('danger', false);
  setHidden($('#lock-alt'), true);
  setText($('#lock-error'), '');
  $('#lock-password').value = '';
  $('#lock-confirm').value = '';
  const useMaster = $('#use-master');
  if (useMaster) useMaster.checked = false;
  const remember = $('#remember-device');
  if (remember) remember.checked = Boolean(S.status && S.status.remember_device);
  if (!create) {
    $('#lock-password').setAttribute('autocomplete', 'current-password');
    setHidden($('#master-toggle-row'), true);
    if (has) {
      setHidden($('#master-fields'), false);
      if (remember) remember.checked = Boolean(S.status.remember_device);
    } else {
      setHidden($('#master-fields'), true);
      setHidden($('#remember-row'), true);
    }
  } else {
    $('#lock-password').setAttribute('autocomplete', 'new-password');
    setHidden($('#master-fields'), true);
  }
  window.setTimeout(function () {
    if (!create && has) $('#lock-password').focus();
    else if (create) $('#use-master').focus();
    else $('#lock-submit').focus();
  }, 40);
}

async function lockSubmit(event) {
  event.preventDefault();
  if (S.lockBusy) return;
  const create = S.lockMode === 'setup';
  const useMaster = create ? Boolean($('#use-master') && $('#use-master').checked) : Boolean(S.status && S.status.has_master_password);
  const password = $('#lock-password').value;
  const confirmation = $('#lock-confirm').value;
  const remember = Boolean($('#remember-device') && $('#remember-device').checked);
  setText($('#lock-error'), '');
  if (create && useMaster) {
    if (password.length < 12) { setText($('#lock-error'), 'A senha mestra deve ter pelo menos 12 caracteres.'); return; }
    if (password !== confirmation) { setText($('#lock-error'), 'A confirmação da senha não confere.'); return; }
  }
  if (!create && useMaster && !password) { setText($('#lock-error'), 'Digite a senha mestra.'); return; }
  S.lockBusy = true;
  const submit = $('#lock-submit');
  setBusy(submit, true);
  setText($('#boot-note'), 'Abrindo o KINDRED…');
  try {
    let opened;
    if (create) {
      const created = await call('create_vault', { master: useMaster ? password : null, remember: useMaster ? remember : false });
      S.status = created;
      applyStatus(created);
      if (created.unlocked) {
        opened = created;
      } else {
        opened = await call('unlock_vault', { master: useMaster ? password : null, remember: useMaster ? remember : false });
      }
    } else {
      opened = await call('unlock_vault', { master: useMaster ? password : null, remember: useMaster ? remember : false });
    }
    S.status = opened;
    applyStatus(opened);
    enterApp();
  } catch (error) {
    setText($('#lock-error'), errText(error));
    setText($('#boot-note'), 'Abrindo o KINDRED…');
  } finally {
    S.lockBusy = false;
    setBusy(submit, false);
  }
}

function enterApp() {
  S.unlocked = true;
  S.view = 'dashboard';
  S.query = '';
  $('#boot').classList.add('hidden');
  $('#lock').classList.add('hidden');
  $('#shell').classList.remove('hidden');
  setText($('#patch-pill'), 'PATCH ' + DD_PATCH);
  renderChrome();
  renderSettings();
  renderAutomation();
  setView('dashboard');
  loadAccounts();
  refreshLcuStatus({ silent: true });
  startTimers();
  markActivity(true);
}

async function boot() {
  setText($('#patch-pill'), 'PATCH ' + DD_PATCH);
  if (!invoke) {
    bootFail('Esta interface precisa ser executada dentro do aplicativo KINDRED (Tauri).');
    return;
  }
  try {
    let status = await call('vault_status');
    S.status = status;
    applyStatus(status);
    if (status.unlocked) { enterApp(); return; }
    if (status.exists && !status.has_master_password) {
      try {
        const opened = await call('unlock_vault', { master: null });
        S.status = opened;
        applyStatus(opened);
        enterApp();
        return;
      } catch (_) {
        /* showLock explains the state below */
      }
    }
    showLock(status.exists ? 'unlock' : 'setup', status);
  } catch (error) {
    bootFail(errText(error));
  }
}

function resetSensitiveView() {
  S.accounts = [];
  S.accountsLoaded = false;
  S.selectedId = null;
  S.detail = null;
  S.dash = null;
  S.dashAt = 0;
  S.matches = [];
  S.matchesAt = 0;
  S.mastery = null;
  S.masteryAt = 0;
  S.friends = [];
  S.profileVisual = null;
  S.banners = null;
  S.tokens = null;
  S.tokenSlots = [0, 0, 0];
  S.tokenCatalog = [];
  S.visuals = {};
  S.visualsAt = 0;
  S.autoState = null;
  $('#top-avatar').innerHTML = '<img src="assets/branding/kindred-mark.svg" alt="" />';
  setText($('#top-name'), 'Sem conta');
  setText($('#top-level'), 'LCU desconectada');
  $('#detail').innerHTML = '';
  $('#list-rows').innerHTML = '';
  $('#dash-matches').innerHTML = '';
  $('#dash-champs').innerHTML = '';
  $('#champ-grid').innerHTML = '';
  $('#matches-list').innerHTML = '';
  $('#friends-list').innerHTML = '';
  $('#token-slots').innerHTML = '';
  $('#auto-live').textContent = 'Abra o League e entre na seleção de campeões.';
  $('#auto-log').innerHTML = '';
  const search = $('#global-search');
  if (search) search.value = '';
}

async function lockApp(notice) {
  if (S.lockBusy) return;
  S.lockBusy = true;
  stopTimers();
  closeModal();
  try {
    const status = await call('lock_vault');
    resetSensitiveView();
    S.unlocked = false;
    showLock('unlock', status, notice || 'Sessão encerrada. Abra o KINDRED para continuar.');
  } catch (error) {
    resetSensitiveView();
    S.unlocked = false;
    showLock('unlock', S.status, notice || 'Sessão encerrada nesta interface.');
    toast(errText(error), 'error');
  } finally {
    S.lockBusy = false;
  }
}

async function checkAutoLock() {
  if (!S.unlocked || S.lockBusy) return;
  try {
    const expired = await call('check_auto_lock');
    if (expired) {
      stopTimers();
      resetSensitiveView();
      S.unlocked = false;
      showLock('unlock', S.status, 'Sessão encerrada por inatividade. Abra o KINDRED para continuar.');
      toast('Sessão encerrada por inatividade.', 'error');
    }
  } catch (_) { /* backend unavailable */ }
}

function markActivity(force) {
  if (!S.unlocked) return;
  const now = Date.now();
  if (!force && now - S.lastTouchAt < 20000) return;
  S.lastTouchAt = now;
  call('touch_vault').catch(function () {});
}

/* ---------- navigation / chrome ---------- */

function setPatch() {
  setText($('#patch-pill'), 'PATCH ' + DD_PATCH);
}

function updateAutoNav() {
  const dot = $('#nav-auto');
  if (!dot) return;
  dot.classList.toggle('on', Boolean(S.auto.master));
  dot.setAttribute('aria-label', S.auto.master ? 'Automação ativa' : 'Automação pausada');
}

function renderChrome() {
  const count = S.accounts.length;
  setText($('#nav-accounts'), String(count));
  setText($('#nav-friends'), String(S.friends.length));
  setText($('#nav-champs'), String(masteryCount()));
  setText($('#accounts-sub'), count === 0
    ? 'Nenhuma conta cadastrada ainda. Adicione a primeira.'
    : count + ' ' + plural(count, 'conta', 'contas') + ' neste computador.');
  updateAutoNav();
  const has = Boolean(S.status && S.status.has_master_password);
  setText($('#vault-pill'), has ? 'Senha mestra ativa' : 'Chave do Windows');
  const sum = S.dash && S.dash.summoner;
  if (sum) {
    setText($('#top-name'), sum.name || 'Invocador');
    setText($('#top-level'), 'Nível ' + fmtInt(sum.level || 0));
    const profileIcon = S.profileVisual && S.profileVisual.profile_icon_data;
    $('#top-avatar').innerHTML = profileIcon
      ? '<img src="' + esc(profileIcon) + '" alt="" />'
      : '<span>' + esc(initials(sum.name)) + '</span>';
  } else {
    setText($('#top-name'), S.lcu.league ? 'Cliente aberto' : 'Sem conta');
    setText($('#top-level'), S.lcu.league ? 'LCU conectada' : 'LCU desconectada');
    $('#top-avatar').innerHTML = '<img src="assets/branding/kindred-mark.svg" alt="" />';
  }
}

function updateSearchForView() {
  const input = $('#global-search');
  const meta = VIEW_META[S.view] || VIEW_META.dashboard;
  if (!input) return;
  input.disabled = !meta.enabled;
  input.placeholder = meta.search;
  input.value = meta.enabled ? S.query : '';
  input.setAttribute('aria-label', meta.enabled ? meta.search : 'Busca indisponível nesta página');
}

function setView(view) {
  if (!VIEW_META[view]) view = 'dashboard';
  if (S.view !== view) S.query = '';
  S.view = view;
  $$('.view').forEach(function (el) { el.classList.toggle('hidden', el.id !== 'view-' + view); });
  $$('.nav-btn').forEach(function (button) {
    const active = button.getAttribute('data-view') === view;
    button.classList.toggle('active', active);
    if (active) button.setAttribute('aria-current', 'page');
    else button.removeAttribute('aria-current');
  });
  setText($('#page-title'), VIEW_META[view].title);
  updateSearchForView();
  const main = $('#main');
  if (main) main.scrollTop = 0;
  closeDropdown();
  if (view === 'dashboard') ensureDashboard();
  else if (view === 'champions') ensureChampions();
  else if (view === 'matches') ensureMatches();
  else if (view === 'accounts') ensureAccounts();
  else if (view === 'profile') ensureProfile();
  else if (view === 'friends') ensureFriends();
  else if (view === 'automation') { renderAutomation(); refreshAutoState(true); }
  else if (view === 'tools') refreshTools(true);
  else if (view === 'about') ensureAbout();
  else if (view === 'settings') renderSettings();
}

function applyQuery() {
  if (S.view === 'dashboard') renderDashboard();
  else if (S.view === 'champions') renderChampionGrid();
  else if (S.view === 'matches') renderMatchesPage();
  else if (S.view === 'accounts') { renderAccountList(); renderChrome(); }
  else if (S.view === 'friends') renderFriends();
}

function closeDropdown() {
  const menu = $('#overflow-menu');
  const button = $('#overflow-btn');
  if (menu) menu.classList.add('hidden');
  if (button) button.setAttribute('aria-expanded', 'false');
}
function toggleDropdown() {
  const menu = $('#overflow-menu');
  const button = $('#overflow-btn');
  if (!menu || !button) return;
  const open = menu.classList.toggle('hidden');
  button.setAttribute('aria-expanded', open ? 'true' : 'false');
}

/* ---------- dashboard ---------- */

function emptyHtml(iconName, title, text, action) {
  return '<div class="empty">' + icon(iconName) + '<b>' + esc(title) + '</b><span>' + text + '</span>' + (action || '') + '</div>';
}

function renderDashboardSkeleton() {
  const avatar = $('#dash-avatar');
  if (avatar) avatar.innerHTML = '<span class="skeleton-avatar"></span>';
  const matches = $('#dash-matches');
  if (matches) {
    let html = '';
    for (let i = 0; i < 6; i += 1) {
      html += '<div class="match-row skeleton-row"><div class="match-icon skeleton"></div><div class="match-champ"><div class="skeleton-line wide"></div><div class="skeleton-line tiny"></div></div><div class="skeleton-line"></div><div class="skeleton-line"></div><div class="skeleton-line"></div><div class="skeleton-line"></div></div>';
    }
    matches.innerHTML = html;
  }
  const champs = $('#dash-champs');
  if (champs) {
    let html = '';
    for (let i = 0; i < 5; i += 1) html += '<div class="skeleton-tile"></div>';
    champs.innerHTML = html;
  }
  $('#dash-live-body').innerHTML = '<div class="live-empty"><span class="skeleton" style="width:100%;height:60px"></span><span class="skeleton-line wide"></span><span class="skeleton-line short"></span></div>';
}

async function ensureDashboard() {
  if (!S.dash && !S.dashBusy) {
    renderDashboardSkeleton();
    await refreshDashboard({ initial: true });
  } else {
    renderDashboard();
    if (Date.now() - S.dashAt > 30000) refreshDashboard({ silent: true });
  }
}

async function refreshDashboard(options) {
  const opts = options || {};
  if (S.dashBusy) return;
  S.dashBusy = true;
  const button = $('#dash-refresh');
  setBusy(button, true);
  if (!S.dash) renderDashboardSkeleton();
  const results = await Promise.allSettled([
    call('live_overview'),
    call('live_matches', { limit: 20 }),
    call('live_champions'),
    call('live_profile_visual')
  ]);
  let connected = false;
  const overview = results[0];
  if (overview.status === 'fulfilled') {
    S.dash = overview.value;
    connected = Boolean(overview.value && overview.value.connected);
    S.dashError = '';
  } else {
    S.dash = { connected: false, phase: 'Desconectado', summoner: null, solo: null, flex: null, lobby: null, champ_select: null, degraded: [], updated_at: null };
    S.dashError = errText(overview.reason);
  }
  if (results[1].status === 'fulfilled') {
    S.matches = Array.isArray(results[1].value) ? results[1].value : [];
    S.matchesAt = Date.now();
    S.matchesError = '';
  } else {
    S.matchesError = errText(results[1].reason);
    if (!connected) S.matches = [];
  }
  if (results[2].status === 'fulfilled') {
    S.mastery = Array.isArray(results[2].value) ? results[2].value : [];
    S.masteryAt = Date.now();
    S.masteryError = '';
  } else {
    S.masteryError = errText(results[2].reason);
    if (!connected) S.mastery = null;
  }
  if (results[3].status === 'fulfilled') S.profileVisual = results[3].value;
  S.dashAt = Date.now();
  S.dashBusy = false;
  setBusy(button, false);
  renderDashboard();
  renderChrome();
  if (connected) loadVisuals();
  if (opts.toast && S.dashError) toast(S.dashError, 'error');
}

function accountForSummoner(name) {
  if (!name) return null;
  const n = norm(name);
  return S.accounts.find(function (account) {
    if (!account.riot_id) return false;
    return norm(String(account.riot_id).split('#')[0]) === n;
  }) || null;
}

function renderRankCard(prefix, rank) {
  const emblem = $('#dash-' + prefix + '-emblem');
  const tier = $('#dash-' + prefix + '-tier');
  const lp = $('#dash-' + prefix + '-lp');
  const wl = $('#dash-' + prefix + '-wl');
  const wr = $('#dash-' + prefix + '-wr');
  const bar = $('#dash-' + prefix + '-bar');
  const games = $('#dash-' + prefix + '-games');
  const next = $('#dash-' + prefix + '-next');
  const prov = $('#dash-' + prefix + '-prov');
  if (prov) setText(prov, S.dash && S.dash.connected ? 'LCU local' : '—');
  if (!rank) {
    if (emblem) emblem.src = 'assets/riot/ranks/unranked.png';
    setText(tier, 'Sem elo');
    setText(lp, '—');
    setText(wl, '—');
    setText(wr, '—');
    setText(games, 'Nenhuma partida ranqueada');
    setText(next, 'LP —');
    if (bar) bar.style.width = '0%';
    return;
  }
  if (emblem) emblem.src = rankEmblem(rank.tier);
  setText(tier, rankText(rank));
  setText(lp, rankLp(rank));
  setText(wl, fmtInt(rank.wins) + ' / ' + fmtInt(rank.losses));
  setText(wr, rankWinrate(rank) + '%');
  const total = Number(rank.wins || 0) + Number(rank.losses || 0);
  setText(games, fmtInt(total) + ' ' + plural(total, 'jogo', 'jogos'));
  setText(next, rank.provisional ? 'Provisório' : 'LP ' + Math.min(100, Number(rank.lp || 0)) + ' / 100');
  if (bar) bar.style.width = Math.max(0, Math.min(100, Number(rank.lp || 0))) + '%';
  const holder = bar ? bar.parentElement : null;
  if (holder) holder.setAttribute('aria-valuenow', String(Math.max(0, Math.min(100, Number(rank.lp || 0)))));
}

function renderDashboard() {
  const connected = Boolean(S.dash && S.dash.connected);
  const sum = S.dash && S.dash.summoner;
  const profile = S.profileVisual || {};
  const account = accountForSummoner(sum && sum.name);
  const rank = effectiveSoloRank() || (S.dash ? S.dash.flex : null);
  const phase = S.dash ? String(S.dash.phase || '') : '';
  const phaseKey = phase.toLowerCase();
  const ready = phaseKey === 'readycheck';
  const select = S.dash && S.dash.champ_select;
  const degraded = S.dash && Array.isArray(S.dash.degraded) ? S.dash.degraded : [];

  setText($('#dash-sub'), connected
    ? 'Dados lidos da LCU local. Nada é enviado para servidores externos.'
    : (S.dashError && !isConnectionError(S.dashError) ? S.dashError : 'Abra o League of Legends para carregar seu perfil. O catálogo de campeões continua disponível.'));
  setText($('#dash-updated'), S.dashAt ? 'Atualizado ' + ageLabel(new Date(S.dashAt).toISOString()) : 'LCU não consultada');

  if (sum) {
    setText($('#dash-name'), sum.name || 'Invocador');
    $('#dash-avatar').innerHTML = profile.profile_icon_data
      ? '<img src="' + esc(profile.profile_icon_data) + '" alt="Ícone de invocador" />'
      : '<img src="assets/branding/kindred-mark.svg" alt="" />';
    setText($('#dash-level'), 'Nível ' + fmtInt(sum.level || 0));
    setText($('#dash-region'), account && account.server ? String(account.server).toUpperCase() : 'LCU local');
    setText($('#dash-solo-line'), rank ? rankText(rank) + ' · ' + rankLp(rank) : 'Sem elo ranqueado');
  } else {
    setText($('#dash-name'), 'Sem conta conectada');
    $('#dash-avatar').innerHTML = '<img src="assets/branding/kindred-mark.svg" alt="" />';
    setText($('#dash-level'), 'Nível —');
    setText($('#dash-region'), 'LCU local');
    setText($('#dash-solo-line'), 'Solo/Duo —');
  }

  const statusLine = $('#dash-status-line');
  if (statusLine) {
    if (connected && degraded.length) {
      statusLine.innerHTML = '<span class="status-dot busy"></span><span>Dados parciais: ' + esc(degraded.join(', ')) + '</span>';
    } else if (connected) {
      statusLine.innerHTML = '<span class="status-dot on"></span><span>Cliente conectado · ' + esc(phaseLabel(phase)) + '</span>';
    } else {
      statusLine.innerHTML = '<span class="status-dot off"></span><span>' + esc(S.lcu.league ? 'LCU responde, mas o perfil não carregou' : 'Abra o cliente para começar') + '</span>';
    }
  }

  const identityEmblem = $('#dash-rank-emblem');
  if (identityEmblem) identityEmblem.src = rank ? rankEmblem(rank.tier) : 'assets/riot/ranks/unranked.png';
  setText($('#dash-rank-tier'), rank ? rankText(rank) : 'Sem elo');
  setText($('#dash-rank-lp'), rank ? rankLp(rank) + ' · ' + rankWinrate(rank) + '% WR' : 'ranqueada não carregada');

  const art = $('#dash-art');
  if (art) {
    const splash = profile.background_splash;
    if (splash && String(splash).indexOf('data:') === 0) {
      art.style.backgroundImage = 'url("' + String(splash).replace(/"/g, '%22') + '")';
    } else {
      art.style.backgroundImage = '';
    }
  }

  renderRankCard('solo', effectiveSoloRank());
  renderRankCard('flex', S.dash ? S.dash.flex : null);

  const accept = $('#dash-accept');
  setHidden(accept, !ready);
  if (ready) accept.disabled = false;

  renderDashboardMatches(connected);
  renderTopChampions();
  renderLiveCard(connected, phase, select, account);
}

function renderDashboardMatches(connected) {
  const host = $('#dash-matches');
  if (!host) return;
  const q = norm(S.query);
  let list = (S.matches || []).slice();
  if (q) list = list.filter(function (m) { return contains(m.champion, q) || contains(queueLabel(m.queue), q); });
  list = list.slice(0, 20);
  setText($('#dash-match-count'), String(S.matches ? S.matches.length : 0));
  if (!S.matches || !S.matches.length) {
    host.innerHTML = emptyHtml('history', connected ? 'Nenhuma partida recente' : 'Histórico indisponível',
      connected ? 'A LCU não retornou partidas para esta conta.' : 'Abra o League of Legends e atualize para ler o histórico local.',
      '<button type="button" class="btn small" data-view="matches">Abrir partidas</button>');
    return;
  }
  if (!list.length) {
    host.innerHTML = emptyHtml('search', 'Nenhuma partida encontrada', 'Tente outro campeão ou fila.');
    return;
  }
  host.innerHTML = list.map(function (m) { return matchRow(m, true); }).join('');
}

function renderTopChampions() {
  const host = $('#dash-champs');
  if (!host) return;
  const list = (S.mastery || []).slice().sort(function (a, b) {
    return Number(b.mastery_points || 0) - Number(a.mastery_points || 0);
  });
  const q = norm(S.query);
  const filtered = q ? list.filter(function (m) { return contains(m.name, q); }) : list;
  setText($('#dash-champ-count'), String(list.length));
  if (!list.length) {
    host.innerHTML = emptyHtml('trophy', 'Sem dados de maestria', 'Abra o League para ler a maestria dos campeões desta conta.');
    return;
  }
  if (!filtered.length) {
    host.innerHTML = emptyHtml('search', 'Nenhum campeão encontrado', 'Tente outro nome.');
    return;
  }
  host.innerHTML = filtered.slice(0, 5).map(function (m) {
    const c = championById(m.id);
    const name = m.name || (c && c.name) || 'Campeão';
    const points = Number(m.mastery_points || 0);
    return '<article class="top-champ">' +
      '<div class="top-champ-icon">' + champImg(m.id, name, '', name) +
        '<span class="mastery">M' + fmtInt(m.mastery_level || 0) + '</span></div>' +
      '<b title="' + esc(name) + '">' + esc(name) + '</b>' +
      '<span>' + (points ? fmtInt(points) + ' pts' : 'sem pontos') + '</span></article>';
  }).join('');
}

function renderLiveCard(connected, phase, select, account) {
  const dot = $('#dash-live-dot');
  const title = $('#dash-live-phase');
  const body = $('#dash-live-body');
  if (!dot || !title || !body) return;
  dot.className = 'status-dot ' + (connected ? ((phase || '').toLowerCase() === 'readycheck' ? 'busy' : 'on') : 'off');
  if (!connected) {
    setText(title, 'Desconectado');
    body.innerHTML = '<div class="live-empty">' + icon('wifi-off') +
      '<b>Sem sessão local</b><span>Abra o League of Legends para ver lobby, ready check e seleção.</span>' +
      '<button type="button" class="btn small" data-action="launch-league">Abrir League</button></div>';
    return;
  }
  const phaseKey = phase.toLowerCase();
  if (phaseKey === 'readycheck') {
    setText(title, 'Partida encontrada');
    body.innerHTML = '<div class="live-next">' + icon('alert') + '<span>O ready check está aberto. Aceite para entrar na seleção.</span></div>' +
      '<div class="live-actions"><button type="button" class="btn primary" data-action="accept-ready">Aceitar partida</button>' +
      '<button type="button" class="btn ghost" data-view="automation">Abrir automação</button></div>';
    return;
  }
  if (select && select.active) {
    setText(title, 'Seleção de campeões');
    const champion = select.my_champion || select.my_pick || 'Nenhum';
    const queue = S.dash && S.dash.lobby ? S.dash.lobby.queue : '';
    body.innerHTML = '<div class="live-session"><div class="live-champ-icon">' + champImg(0, champion, '', champion) + '</div>' +
      '<div class="live-session-text"><b>' + esc(champion) + '</b><span>' + esc(queue || 'Seleção local') + '</span></div>' +
      '<div class="live-timer"><b>' + (select.my_turn ? 'Sua vez' : 'Aguardando') + '</b><span>turno</span></div></div>' +
      '<div class="live-grid"><div class="live-stat"><span>Pick</span><b>' + esc(select.my_pick || '—') + '</b></div>' +
      '<div class="live-stat"><span>Ban</span><b>' + esc(select.my_ban || '—') + '</b></div></div>' +
      '<div class="live-actions"><button type="button" class="btn primary" data-view="automation">Abrir automação</button></div>';
    return;
  }
  if (phaseKey === 'inprogress' || phaseKey === 'gamestart' || phaseKey === 'waitingforstats') {
    setText(title, phaseLabel(phase));
    body.innerHTML = '<div class="live-empty">' + icon('monitor') + '<b>' + esc(phaseLabel(phase)) + '</b><span>O KINDRED acompanha a sessão, mas não lê eventos da partida em andamento.</span></div>';
    return;
  }
  const lobby = S.dash && S.dash.lobby;
  setText(title, phaseLabel(phase));
  body.innerHTML = '<div class="live-session"><div class="live-session-text"><b>' + esc(account ? account.label : 'Cliente conectado') + '</b>' +
    '<span>' + esc(lobby && lobby.queue ? queueLabel(lobby.queue) : 'Sem fila ativa') + '</span></div>' +
    '<div class="live-timer"><b>' + (lobby && lobby.members ? lobby.members : '—') + '</b><span>na fila</span></div></div>' +
    '<div class="live-grid"><div class="live-stat"><span>Fase</span><b>' + esc(phaseLabel(phase)) + '</b></div>' +
    '<div class="live-stat"><span>Sessão</span><b>LCU local</b></div></div>' +
    '<div class="live-actions"><button type="button" class="btn ghost" data-view="tools">Ver ferramentas</button></div>';
}

/* ---------- matches ---------- */

function matchRow(match, compact) {
  const c = championFor(match.champion_id, match.champion);
  const name = match.champion || (c && c.name) || 'Campeão';
  const win = Boolean(match.win);
  const q = queueLabel(match.queue);
  const when = ageLabel(match.played_at);
  const exact = match.played_at ? fmtDate(match.played_at) : '';
  return '<article class="match-row ' + (win ? 'win' : 'loss') + '" title="' + esc(exact || name) + '">' +
    '<div class="match-icon">' + champImg(match.champion_id, name, '', name) + '</div>' +
    '<div class="match-champ"><div class="match-champ-text"><b>' + esc(name) + '</b>' +
      '<span class="match-result ' + (win ? 'win' : 'loss') + '">' + (win ? 'Vitória' : 'Derrota') + '</span></div></div>' +
    '<div class="match-kda"><b>' + kdaText(match) + '</b><span>' + kdaRatio(match) + ' KDA</span></div>' +
    '<div class="match-meta match-cs" title="CS não é exposto pela LCU">—</div>' +
    '<div class="match-meta"><span class="match-queue" title="' + esc(q) + '">' + esc(q) + '</span></div>' +
    '<div class="match-meta">' + fmtDuration(match.duration_seconds) + '</div>' +
    '<div class="match-time">' + esc(when) + '</div>' +
  '</article>';
}

function matchHeader() {
  return '<div class="match-head"><span>Campeão</span><span>KDA</span><span>CS</span><span>Fila</span><span>Duração</span><span>Quando</span></div>';
}

function renderMatchesPage() {
  const host = $('#matches-list');
  if (!host) return;
  const q = norm(S.query);
  let list = (S.matches || []).slice();
  if (q) list = list.filter(function (m) { return contains(m.champion, q) || contains(queueLabel(m.queue), q); });
  const wins = list.filter(function (m) { return m.win; }).length;
  setText($('#matches-summary'), list.length
    ? list.length + ' ' + plural(list.length, 'partida', 'partidas') + ' · ' + pct(wins, list.length) + '% de vitórias'
    : '0 partidas');
  if (!S.matches) {
    host.innerHTML = emptyHtml('history', 'Histórico indisponível', esc(S.matchesError && !isConnectionError(S.matchesError) ? S.matchesError : 'Abra o League e atualize para ler suas partidas.'));
    return;
  }
  if (!S.matches.length) {
    host.innerHTML = emptyHtml('history', 'Nenhuma partida recente', 'A LCU não retornou partidas para esta conta.', '<button type="button" class="btn small" id="matches-empty-refresh">Atualizar</button>');
    const button = $('#matches-empty-refresh');
    if (button) button.addEventListener('click', function () { loadMatches(true); });
    return;
  }
  if (!list.length) {
    host.innerHTML = emptyHtml('search', 'Nenhuma partida encontrada', 'Tente outro campeão ou fila.');
    return;
  }
  host.innerHTML = matchHeader() + list.map(function (m) { return matchRow(m, false); }).join('');
}

async function ensureMatches() {
  renderMatchesPage();
  if (!S.matchesAt || Date.now() - S.matchesAt > 60000) await loadMatches(false);
}
async function loadMatches(notify) {
  if (S.matchesBusy) return;
  S.matchesBusy = true;
  const button = $('#matches-refresh');
  setBusy(button, true);
  try {
    const list = await call('live_matches', { limit: 50 });
    S.matches = Array.isArray(list) ? list : [];
    S.matchesAt = Date.now();
    S.matchesError = '';
    renderMatchesPage();
    if (S.view === 'dashboard') renderDashboardMatches(Boolean(S.dash && S.dash.connected));
  } catch (error) {
    S.matchesError = errText(error);
    if (!S.matchesAt) S.matches = [];
    renderMatchesPage();
    if (notify) toast(S.matchesError, 'error');
  } finally {
    S.matchesBusy = false;
    setBusy(button, false);
  }
}

/* ---------- champions ---------- */

function championSkeleton() {
  let html = '';
  for (let i = 0; i < 18; i += 1) html += '<div class="champion-card champion-skeleton"><span class="skeleton" style="width:100%;aspect-ratio:1"></span><span class="skeleton skeleton-line wide"></span><span class="skeleton skeleton-line short"></span></div>';
  const host = $('#champ-grid');
  if (host) host.innerHTML = html;
}

function renderChampionGrid() {
  const host = $('#champ-grid');
  if (!host) return;
  const mastery = masteryById();
  const q = norm(S.query);
  let list = CATALOG.slice();
  if (S.champFilter === 'mastery' && !q) {
    list = list.filter(function (c) {
      const m = mastery.get(c.id);
      return m && (Number(m.mastery_level || 0) > 0 || Number(m.mastery_points || 0) > 0);
    });
  }
  if (q) list = list.filter(function (c) { return contains(c.name, q) || contains(c.title, q); });
  list.sort(function (a, b) {
    if (S.champFilter === 'mastery' && !q) {
      const ma = mastery.get(a.id);
      const mb = mastery.get(b.id);
      return Number((mb && mb.mastery_points) || 0) - Number((ma && ma.mastery_points) || 0);
    }
    return a.name.localeCompare(b.name, 'pt-BR');
  });
  setText($('#champ-count'), fmtInt(list.length));
  setText($('#champ-summary'), fmtInt(list.length) + ' exibidos · ' + fmtInt(masteryCount()) + ' com maestria');
  if (!list.length) {
    const noMastery = S.champFilter === 'mastery' && !q;
    host.innerHTML = emptyHtml(noMastery ? 'trophy' : 'search',
      noMastery ? 'Nenhum campeão com maestria' : 'Nenhum campeão encontrado',
      noMastery ? 'Abra o League para ler a maestria ou veja o catálogo completo.' : 'Tente outro nome ou título.',
      noMastery ? '<button type="button" class="btn small" data-champ-filter="all">Ver todos os campeões</button>' : '');
    const button = host.querySelector('[data-champ-filter="all"]');
    if (button) button.addEventListener('click', function () { setChampionFilter('all'); });
    return;
  }
  host.innerHTML = list.map(function (c) {
    const m = mastery.get(c.id);
    const level = m ? Number(m.mastery_level || 0) : 0;
    const points = m ? Number(m.mastery_points || 0) : 0;
    const has = level > 0 || points > 0;
    return '<article class="champion-card" title="' + esc(c.name + ', ' + c.title) + '">' +
      '<div class="champion-card-icon">' + champImg(c.id, c.name, '', c.name) + '</div>' +
      '<b class="champion-card-name">' + esc(c.name) + '</b>' +
      '<div class="champion-card-meta">' + (has
        ? '<span class="mastery-tag">M' + fmtInt(level) + '</span><span>' + fmtCompact(points) + ' pts</span>'
        : '<span>Sem maestria</span><span>—</span>') + '</div></article>';
  }).join('');
}

function setChampionFilter(filter) {
  S.champFilter = filter === 'all' ? 'all' : 'mastery';
  $$('[data-champ-filter]').forEach(function (button) {
    const active = button.getAttribute('data-champ-filter') === S.champFilter;
    button.classList.toggle('active', active);
    button.setAttribute('aria-pressed', active ? 'true' : 'false');
  });
  renderChampionGrid();
}

async function ensureChampions() {
  renderChampionGrid();
  if (!S.masteryAt || Date.now() - S.masteryAt > 60000) await loadChampions(false);
}
async function loadChampions(notify) {
  if (S.masteryBusy) return;
  S.masteryBusy = true;
  const button = $('#champ-refresh');
  setBusy(button, true);
  if (!S.mastery) championSkeleton();
  try {
    const list = await call('live_champions');
    S.mastery = Array.isArray(list) ? list : [];
    S.masteryAt = Date.now();
    S.masteryError = '';
    renderChampionGrid();
    renderChrome();
    if (S.view === 'dashboard') renderTopChampions();
  } catch (error) {
    S.masteryError = errText(error);
    if (!S.mastery) S.mastery = [];
    renderChampionGrid();
    renderChrome();
    if (notify) toast(S.masteryError, 'error');
  } finally {
    S.masteryBusy = false;
    setBusy(button, false);
  }
}

/* ---------- accounts ---------- */

async function ensureAccounts() {
  if (!S.accountsLoaded) await loadAccounts();
  else { renderAccountList(); if (S.selectedId) loadDetail(S.selectedId); else renderDetailEmpty(); }
}

async function loadAccounts() {
  try {
    const list = await call('list_accounts');
    S.accounts = Array.isArray(list) ? list : [];
    S.accountsLoaded = true;
    if (!S.accounts.some(function (a) { return a.id === S.selectedId; })) {
      S.selectedId = S.accounts.length ? S.accounts[0].id : null;
    }
    renderAccountList();
    renderChrome();
    if (S.selectedId) loadDetail(S.selectedId);
    else renderDetailEmpty();
  } catch (error) {
    S.accountsLoaded = true;
    renderAccountList();
    const detail = $('#detail');
    if (detail) detail.innerHTML = emptyHtml('alert', 'Não foi possível ler as contas', esc(errText(error)));
    toast(errText(error), 'error');
  }
}

function renderAccountList() {
  const host = $('#list-rows');
  if (!host) return;
  const q = norm(S.query);
  const list = (S.accounts || []).filter(function (a) {
    if (!q) return true;
    return contains(a.label, q) || contains(a.riot_id, q) || contains(a.server, q) || contains(a.masked_email, q) ||
      (a.tags || []).some(function (tag) { return contains(tag, q); });
  });
  setText($('#list-count'), String(S.accounts.length));
  setText($('#nav-accounts'), String(S.accounts.length));
  if (!S.accounts.length) {
    host.innerHTML = '<div class="list-empty">' + icon('accounts') + '<b>Nenhuma conta</b><div>Adicione uma conta Riot para guardar usuário, senha e dados de elo neste computador.</div><button type="button" class="btn small primary" id="list-empty-add">Adicionar conta</button></div>';
    const button = $('#list-empty-add');
    if (button) button.addEventListener('click', function () { openAccountForm('add'); });
    return;
  }
  if (!list.length) {
    host.innerHTML = '<div class="list-empty">' + icon('search') + '<b>Nenhuma conta encontrada</b><div>Tente outro rótulo, Riot ID ou servidor.</div></div>';
    return;
  }
  host.innerHTML = list.map(function (account) {
    const selected = account.id === S.selectedId;
    return '<button type="button" role="option" aria-selected="' + (selected ? 'true' : 'false') + '" class="account-row' + (selected ? ' selected' : '') + '" data-account-id="' + esc(account.id) + '">' +
      avatarHtml(account.riot_id || account.label, account.profile_icon_data) +
      '<span class="row-main"><b>' + esc(account.label) + '</b><span>' + esc(account.riot_id || ('login ' + account.masked_email)) + '</span></span>' +
      '<span class="row-side"><b>' + esc(account.server || '—') + '</b><span>' + (account.level ? 'Nv. ' + fmtInt(account.level) : 'sem nível') + '</span></span></button>';
  }).join('');
  bindAvatarFallbacks(host);
}

function renderDetailEmpty() {
  const host = $('#detail');
  if (!host) return;
  host.innerHTML = '<div class="detail-empty"><img src="assets/branding/kindred-mark.svg" alt="" />' +
    '<h3>Selecione uma conta</h3><p>Escolha uma conta à esquerda para ver elos, Riot ID e ações de login. Nenhum dado é enviado para fora deste computador.</p>' +
    '<button type="button" class="btn primary" id="detail-add">Adicionar conta</button></div>';
  const button = $('#detail-add');
  if (button) button.addEventListener('click', function () { openAccountForm('add'); });
}

function metaCard(label, value, prov) {
  return '<div class="meta-card"><span>' + esc(label) + '</span><b title="' + esc(value) + '">' + esc(value) + '</b>' +
    (prov ? '<div class="prov' + (provStale(prov) ? ' stale' : '') + '">' + esc(provText(prov)) + '</div>' : '') + '</div>';
}
function rankMini(label, rank) {
  return '<div class="rank-mini"><img src="' + esc(rank ? rankEmblem(rank.tier) : 'assets/riot/ranks/unranked.png') + '" alt="" />' +
    '<div><span>' + esc(label) + '</span><b>' + esc(rank ? rankText(rank) + ' · ' + rankLp(rank) : 'Sem elo') + '</b></div></div>';
}
function accountDetailHtml(account) {
  const tags = (account.tags || []).map(function (tag) { return '<span class="pill quiet">' + esc(tag) + '</span>'; }).join('');
  const riotId = account.riot_id ? (typeof account.riot_id === 'string' ? account.riot_id : account.riot_id.value) : '';
  const badges = (account.has_password ? '<span class="pill quiet">senha salva</span>' : '<span class="pill quiet">sem senha</span>') +
    (account.identity_bound ? '<span class="pill quiet">identidade vinculada</span>' : '') + tags;
  return '<div class="detail-card">' +
    '<div class="detail-top">' + detailAvatarHtml(riotId || account.label, account.profile_icon_data) +
      '<div class="detail-title"><h2>' + esc(account.label) + '</h2><p>' + esc(riotId || 'Riot ID não vinculado') + ' · login ' + esc(account.masked_email) + '</p></div>' +
      '<div class="detail-badges">' + badges + '</div></div>' +
    '<div class="detail-body">' +
      '<div class="meta-grid">' +
        metaCard('Usuário', account.masked_email || 'não salvo') +
        metaCard('Servidor', account.server ? account.server.value : 'desconhecido', account.server) +
        metaCard('Nível', account.level ? fmtInt(account.level.value) : 'desconhecido', account.level) +
        metaCard('Riot ID', account.riot_id ? account.riot_id.value : 'não vinculado', account.riot_id) +
      '</div>' +
      '<div class="rank-line">' + rankMini('Solo/Duo', account.solo ? account.solo.value : null) + rankMini('Flex', account.flex ? account.flex.value : null) + '</div>' +
      '<div class="detail-section-title">Ações</div>' +
      '<div class="detail-actions">' +
        '<button type="button" class="btn small" data-action="copy-login">' + icon('copy') + 'Copiar usuário</button>' +
          '<button type="button" class="btn small" data-action="copy">' + icon('key') + 'Copiar senha</button>' +
        '<button type="button" class="btn small primary" data-action="login">' + icon('login') + 'Entrar</button>' +
        '<button type="button" class="btn small" data-action="sync">' + icon('sync') + 'Sincronizar</button>' +
        '<button type="button" class="btn small ghost" data-action="edit">' + icon('edit') + 'Editar</button>' +
        '<button type="button" class="btn small danger ghost" data-action="remove">' + icon('trash') + 'Remover</button>' +
      '</div>' +
      '<div class="detail-section-title">Notas</div>' +
      '<p class="hint">' + (account.notes ? esc(account.notes).replace(/\n/g, '<br />') : 'Sem notas.') + '</p>' +
      '<p class="hint detail-note">Criada ' + esc(fmtDate(account.created_at)) + ' · atualizada ' + esc(fmtDate(account.updated_at)) +
        ' · último login ' + (account.last_login_at ? esc(fmtDate(account.last_login_at)) : 'não registrado') +
        ' · último sync ' + (account.last_sync_at ? esc(fmtDate(account.last_sync_at)) : 'nunca') + '.</p>' +
    '</div></div>';
}

async function loadDetail(id) {
  if (!id) { S.detail = null; renderDetailEmpty(); return; }
  const token = String(id);
  S.detailBusy = true;
  const host = $('#detail');
  if (host) host.innerHTML = '<div class="detail-card"><div class="detail-body"><div class="skeleton skeleton-line wide"></div><div class="skeleton skeleton-line"></div><div class="skeleton skeleton-line short"></div></div></div>';
  try {
    const account = await call('account_detail', { accountId: id });
    if (S.selectedId !== id) return;
    S.detail = account;
    if (host) { host.innerHTML = accountDetailHtml(account); bindAvatarFallbacks(host); }
  } catch (error) {
    if (host) host.innerHTML = emptyHtml('alert', 'Não foi possível abrir a conta', esc(errText(error)));
  } finally {
    if (S.selectedId === id) S.detailBusy = false;
  }
}

function selectAccount(id) {
  S.selectedId = id;
  renderAccountList();
  loadDetail(id);
}

function openAccountForm(mode, account) {
  const editing = mode === 'edit';
  const data = account || {};
  const server = data.server ? data.server.value : '';
  const tags = (data.tags || []).join(', ');
  const body = '<div class="form-grid">' +
    '<div class="field full"><label for="account-label">Rótulo</label><input id="account-label" class="input" data-autofocus maxlength="80" placeholder="Ex.: Conta principal" value="' + esc(data.label || '') + '" /></div>' +
    '<div class="field full"><label for="account-email">Usuário Riot</label><input id="account-email" class="input" type="text" autocomplete="username" spellcheck="false" placeholder="seu usuário Riot" value="' + esc(data.email || '') + '" /><div class="hint">O mesmo usuário que você digita no Riot Client. Não é o email.</div></div>' +
    '<div class="field full"><label for="account-password">' + (editing ? 'Nova senha (opcional)' : 'Senha da conta') + '</label><input id="account-password" class="input" type="password" autocomplete="new-password" spellcheck="false" placeholder="' + (editing ? 'Deixe em branco para manter' : 'Senha usada no login') + '" /></div>' +
    '<div class="field"><label for="account-server">Servidor</label><input id="account-server" class="input" maxlength="8" placeholder="BR, NA, EUW…" value="' + esc(server) + '" /><div class="hint">Opcional. Alterar marca o campo como manual.</div></div>' +
    '<div class="field"><label for="account-tags">Tags</label><input id="account-tags" class="input" maxlength="200" placeholder="principal, smurf" value="' + esc(tags) + '" /><div class="hint">Separe por vírgula.</div></div>' +
    '<div class="field full"><label for="account-notes">Notas</label><textarea id="account-notes" class="textarea" maxlength="4000" placeholder="Anotações privadas sobre esta conta">' + esc(data.notes || '') + '</textarea></div>' +
  '</div>' +
  '<div class="callout">' + icon('shield') + '<span>Usuário e senha vão diretamente ao backend Rust. A senha é gravada cifrada, não volta para esta interface e não aparece na lista.</span></div>';
  openModal(formModal(editing ? 'Editar conta' : 'Adicionar conta', editing ? 'Atualize os dados desta conta.' : 'Guarde o login que você usa no Riot Client.', body, editing ? 'Salvar alterações' : 'Adicionar conta', false), function (root) {
    const form = root.querySelector('form');
    form.addEventListener('submit', async function (event) {
      event.preventDefault();
      const submit = root.querySelector('button[type=submit]');
      const label = $('#account-label', root).value.trim();
      const login = $('#account-email', root).value.trim();
      const password = $('#account-password', root).value;
      const serverValue = $('#account-server', root).value.trim();
      const tagList = $('#account-tags', root).value.split(',').map(function (tag) { return tag.trim(); }).filter(Boolean);
      const notes = $('#account-notes', root).value.trim();
      if (editing && !label) { modalError(root, 'O rótulo não pode ficar vazio.'); return; }
      if (!login) { modalError(root, 'Informe o usuário Riot.'); return; }
        if (/\s/.test(login)) { modalError(root, 'O usuário Riot não pode conter espaços.'); return; }
      if (!editing && !password) { modalError(root, 'Informe a senha da conta.'); return; }
      modalError(root, '');
      setBusy(submit, true);
      try {
        if (editing) {
          await call('update_account', { accountId: data.id, label: label, email: login, server: serverValue, notes: notes, tags: tagList });
          if (password) await call('set_account_password', { accountId: data.id, password: password });
          closeModal();
          toast('Conta atualizada.', 'success');
          await loadAccounts();
        } else {
          const fallbackLabel = login;
          const id = await call('add_account', { label: label || fallbackLabel, email: login, password: password });
          if (serverValue || notes || tagList.length) {
            await call('update_account', { accountId: id, label: label || fallbackLabel, email: login, server: serverValue, notes: notes, tags: tagList });
          }
          closeModal();
          toast('Conta adicionada.', 'success');
          S.selectedId = id;
          await loadAccounts();
          selectAccount(id);
        }
      } catch (error) {
        modalError(root, errText(error));
      } finally {
        setBusy(submit, false);
      }
    });
  });
}

function openLogin(account) {
  if (!account) return;
  const requireConfirm = !S.settings || S.settings.confirm_before_login !== false;
  const fallbackDefault = Boolean(S.settings && S.settings.allow_clipboard_fallback);
  const body = '<div class="callout warn">' + icon('alert') + '<span>O RSO é experimental e não tem taxa de sucesso medida. O login por UI age apenas no cliente local.</span></div>' +
    '<div class="field"><label for="login-backend">Backend</label><select id="login-backend" class="select">' +
    '<option value="auto">Automático</option><option value="ui">UI (digitação no cliente)</option><option value="rso">RSO (experimental)</option></select>' +
    '<div class="hint">O modo automático tenta a interface e usa o RSO como alternativa quando disponível.</div></div>' +
    '<div class="check"><input id="login-dry-run" type="checkbox" /><label for="login-dry-run">Simulação: valida o fluxo sem autenticar de verdade</label></div>' +
    '<div class="check"><input id="login-fallback" type="checkbox" ' + (fallbackDefault ? 'checked' : '') + ' /><label for="login-fallback">Permitir fallback por clipboard se a digitação falhar</label></div>' +
    (requireConfirm ? '<div class="check"><input id="login-confirm" type="checkbox" /><label for="login-confirm">Confirmo que quero iniciar o login desta conta agora</label></div>' : '') +
    '<div class="callout">' + icon('info') + '<span>O Riot Client precisa estar instalado. O KINDRED não envia suas credenciais para nenhum servidor próprio.</span></div>';
  openModal(formModal('Entrar com ' + account.label, 'Abrir o cliente e autenticar esta conta.', body, 'Iniciar login', false), function (root) {
    root.querySelector('form').addEventListener('submit', async function (event) {
      event.preventDefault();
      const submit = root.querySelector('button[type=submit]');
      const backend = $('#login-backend', root).value;
      const dryRun = $('#login-dry-run', root).checked;
      const fallback = $('#login-fallback', root).checked;
      const confirm = $('#login-confirm', root);
      if (requireConfirm && confirm && !confirm.checked) { modalError(root, 'Marque a confirmação para iniciar o login.'); return; }
      modalError(root, '');
      setBusy(submit, true);
      try {
        const report = await call('login_account', { accountId: account.id, backend: backend, dryRun: dryRun, allowClipboardFallback: fallback });
        closeModal();
        showLoginResult(report);
        if (!report.dry_run) await loadAccounts();
      } catch (error) {
        modalError(root, errText(error));
      } finally {
        setBusy(submit, false);
      }
    });
  });
}

function showLoginResult(report) {
  const ok = Boolean(report && report.authenticated);
  const title = report.dry_run ? 'Simulação concluída' : ok ? 'Login concluído' : 'Login precisa de atenção';
  const body = '<div class="callout ' + (ok ? '' : 'warn') + '">' + icon(ok ? 'check' : 'alert') +
    '<span>' + esc(report.note || (ok ? 'O cliente foi autenticado.' : 'A automação não confirmou a autenticação.')) + '</span></div>' +
    '<div class="meta-grid"><div class="meta-card"><span>Backend</span><b>' + esc(report.backend || '—') + '</b></div>' +
    '<div class="meta-card"><span>Interação manual</span><b>' + (report.needs_interaction ? 'necessária' : 'não necessária') + '</b></div></div>';
  openModal('<div class="modal" role="dialog" aria-modal="true" aria-labelledby="modal-title"><div class="modal-head"><div><h2 id="modal-title">' + esc(title) + '</h2><p>Relatório desta tentativa.</p></div></div>' +
    '<div class="modal-body">' + body + '</div><div class="modal-foot"><button type="button" class="btn primary" data-close>Fechar</button></div></div>');
}

async function syncSelected(account, bind) {
  if (!account) return;
  try {
    const report = await call('sync_account', { accountId: account.id, bind: Boolean(bind) });
    const fields = [];
    if (report.riot_id) fields.push('Riot ID');
    if (report.server) fields.push('servidor');
    if (report.level) fields.push('nível');
    if (report.solo) fields.push('elo solo');
    if (report.flex) fields.push('elo flex');
    if (report.identity_bound) fields.push('identidade vinculada');
    toast(fields.length ? 'Sincronizado: ' + fields.join(', ') + '.' : 'A LCU respondeu, mas não retornou campos novos.', 'success');
    await loadAccounts();
  } catch (error) {
    const message = errText(error);
    if (!bind && norm(message).indexOf('confirma') >= 0) {
      const proceed = await confirmDialog('Vincular identidade', 'A LCU ainda não tem uma identidade vinculada a esta conta. Confirmar o vínculo com a conta atualmente logada no cliente?', 'Vincular e sincronizar', false);
      if (proceed) await syncSelected(account, true);
      return;
    }
    toast(message, 'error');
  }
}

async function copyAccount(account) {
  if (!account) return;
  try {
    const result = await call('copy_password', { accountId: account.id });
    toast(result.seconds > 0 ? 'Senha copiada. O clipboard será limpo em ' + result.seconds + 's.' : 'Senha copiada. A limpeza automática está desativada.', 'success');
  } catch (error) {
    toast(errText(error), 'error');
  }
}

async function copyLogin(account) {
  if (!account) return;
  try {
    const result = await call('copy_username', { accountId: account.id });
    toast(result.seconds > 0 ? 'Usuário copiado. O clipboard será limpo em ' + result.seconds + 's.' : 'Usuário copiado. A limpeza automática está desativada.', 'success');
  } catch (error) {
    toast(errText(error), 'error');
  }
}

async function removeAccount(account) {
  if (!account) return;
  const proceed = await confirmDialog('Remover conta', 'Remover “' + account.label + '” deste computador? Esta ação não apaga a conta na Riot.', 'Remover conta', true);
  if (!proceed) return;
  try {
    await call('remove_account', { accountId: account.id, confirmed: true });
    toast('Conta removida.', 'success');
    S.selectedId = null;
    S.detail = null;
    await loadAccounts();
  } catch (error) {
    toast(errText(error), 'error');
  }
}


/* ============================================================
   KINDRED — profile, friends, automation, tools, settings
   ============================================================ */

/* ---------- shared pickers ---------- */

function openChampionPicker(title, description, onPick) {
  const body = '<div class="picker-toolbar"><div class="input-wrap"><span class="icon search"></span>' +
    '<input id="picker-search" class="input" type="search" placeholder="Buscar campeão…" autocomplete="off" data-autofocus /></div></div>' +
    '<div id="picker-grid" class="picker-grid"></div>';
  const html = '<div class="modal wide" role="dialog" aria-modal="true" aria-labelledby="modal-title">' +
    '<div class="modal-head"><div><h2 id="modal-title">' + esc(title) + '</h2><p>' + esc(description || '') + '</p></div>' +
    '<button type="button" class="icon-btn close-x" data-close aria-label="Fechar">×</button></div>' +
    '<div class="modal-body">' + body + '</div></div>';
  openModal(html, function (root, close) {
    const grid = root.querySelector('#picker-grid');
    const search = root.querySelector('#picker-search');
    function draw() {
      const q = norm(search.value);
      const list = CATALOG.filter(function (c) {
        return !q || contains(c.name, q) || contains(c.key, q) || contains(c.title, q);
      }).slice(0, 120);
      if (!list.length) {
        grid.innerHTML = '<div class="picker-empty">Nenhum campeão encontrado.</div>';
        return;
      }
      grid.innerHTML = list.map(function (c) {
        return '<button type="button" class="picker-item" data-pick-champ="' + c.id + '">' +
          champImg(c.id, c.name, '', c.name) + '<span>' + esc(c.name) + '</span>' + icon('plus') + '</button>';
      }).join('');
    }
    search.addEventListener('input', draw);
    grid.addEventListener('click', function (event) {
      const button = event.target.closest('[data-pick-champ]');
      if (!button) return;
      const id = Number(button.getAttribute('data-pick-champ'));
      close(false);
      onPick(id);
    });
    draw();
  });
}

function openChoiceModal(title, description, choices, onPick) {
  const html = '<div class="modal wide" role="dialog" aria-modal="true" aria-labelledby="modal-title">' +
    '<div class="modal-head"><div><h2 id="modal-title">' + esc(title) + '</h2><p>' + esc(description || '') + '</p></div>' +
    '<button type="button" class="icon-btn close-x" data-close aria-label="Fechar">×</button></div>' +
    '<div class="modal-body"><div class="picker-grid">' + choices.map(function (choice) {
      return '<button type="button" class="picker-item" data-choice="' + esc(choice.value) + '">' +
        (choice.image ? '<img src="' + esc(choice.image) + '" alt="" loading="lazy" />' : icon(choice.icon || 'spark')) +
        '<span>' + esc(choice.label) + '</span>' + (choice.meta ? '<small class="text-dim">' + esc(choice.meta) + '</small>' : '') + '</button>';
    }).join('') + '</div></div></div>';
  openModal(html, function (root, close) {
    root.addEventListener('click', function (event) {
      const button = event.target.closest('[data-choice]');
      if (!button) return;
      close(false);
      onPick(button.getAttribute('data-choice'));
    });
  });
}

/* ---------- profile ---------- */

async function ensureProfile() {
  renderProfile();
  renderRankCustomizer();
  renderProfileTitles();
  if (!S.titles && !S.titlesBusy) loadTitles(false);
  if ((!S.profileVisual || !S.tokens) && !S.profileBusy) await loadProfile();
}

async function loadProfile() {
  if (S.profileBusy) return;
  S.profileBusy = true;
  S.profileError = '';
  const results = await Promise.allSettled([call('live_profile_visual'), call('live_challenge_tokens')]);
  if (results[0].status === 'fulfilled') {
    S.profileVisual = results[0].value;
    S.profileAt = Date.now();
  } else {
    S.profileError = errText(results[0].reason);
  }
  if (results[1].status === 'fulfilled') {
    S.tokens = results[1].value;
    S.tokenSlots = Array.isArray(S.tokens.slots) ? S.tokens.slots.slice(0, 3) : [0, 0, 0];
    while (S.tokenSlots.length < 3) S.tokenSlots.push(0);
    S.tokenCatalog = Array.isArray(S.tokens.tokens) ? S.tokens.tokens : [];
  } else if (!S.profileError) {
    S.profileError = errText(results[1].reason);
  }
  S.profileBusy = false;
  renderProfile();
  renderRankCustomizer();
  renderTokens();
  renderChrome();
}

function renderProfile() {
  const visual = S.profileVisual || {};
  const iconHost = $('#profile-icon');
  if (iconHost) {
    iconHost.innerHTML = visual.profile_icon_data
      ? '<img src="' + esc(visual.profile_icon_data) + '" alt="Ícone de invocador" />'
      : '<span class="skeleton-avatar"></span>';
  }
  const preview = $('#profile-preview');
  if (preview && visual.background_splash) preview.style.backgroundImage = 'url("' + String(visual.background_splash).replace(/"/g, '') + '")';
  setText($('#profile-champion'), visual.background_champion || 'Sem fundo carregado');
  setText($('#profile-skin'), visual.background_skin_name || (S.profileError ? 'LCU indisponível' : 'Fundo padrão'));
  setText($('#profile-banner-name'), visual.background_skin_id ? 'Skin ' + visual.background_skin_id : '');
  const pill = $('#profile-status-pill');
  if (pill) {
    pill.textContent = S.profileError ? 'LCU offline' : 'LCU conectada';
    pill.className = 'pill ' + (S.profileError ? 'warn' : 'quiet');
  }
  setText($('#profile-note'), S.profileError || 'Ícones, fundos e banners vêm da LCU local. Itens não possuídos aparecem marcados, mas a LCU decide se aceita.');
}

function realSoloRank() {
  return (S.profileVisual && S.profileVisual.solo) || (S.dash && S.dash.solo) || null;
}

function rankDraft() {
  const tier = $('#rank-custom-tier-input') ? $('#rank-custom-tier-input').value : 'IRON';
  const division = $('#rank-custom-division-input') ? $('#rank-custom-division-input').value : 'IV';
  const lp = Number($('#rank-custom-lp-input') ? $('#rank-custom-lp-input').value : 0);
  return { tier: tier, division: division, lp: Math.max(0, Math.min(9999, Number.isFinite(lp) ? lp : 0)) };
}

function renderRankPreview() {
  if (!$('#rank-custom-emblem')) return;
  const draft = rankDraft();
  const real = realSoloRank();
  $('#rank-custom-emblem').src = rankEmblem(draft.tier);
  setText($('#rank-custom-tier'), tierLabel(draft.tier) + (draft.division ? ' ' + draft.division : ''));
  setText($('#rank-custom-lp'), fmtInt(draft.lp) + ' PDL');
  setText($('#rank-custom-original'), 'Rank real: ' + (real ? rankText(real) + ' · ' + fmtInt(real.lp) + ' PDL' : 'sem elo'));
  setText($('#rank-custom-badge'), rankVisualLabel(S.rankVisual));
}

function renderRankCustomizer() {
  const host = $('#rank-custom-tier-input');
  if (!host) return;
  const visual = S.rankVisual;
  const source = visual || realSoloRank();
  host.value = source ? String(source.tier || 'IRON').toUpperCase() : 'IRON';
  $('#rank-custom-division-input').value = source && source.division ? String(source.division).toUpperCase() : 'IV';
  $('#rank-custom-lp-input').value = source ? Number(source.lp) || 0 : 0;
  S.rankMode = visual ? visual.mode : (S.rankMode || 'session');
  $$('[data-rank-mode]').forEach(function (button) {
    const active = button.getAttribute('data-rank-mode') === S.rankMode;
    button.classList.toggle('active', active);
    button.setAttribute('aria-pressed', active ? 'true' : 'false');
  });
  const duration = $('#rank-custom-duration-field');
  if (duration) duration.classList.toggle('hidden', S.rankMode !== 'timed');
  const status = $('#rank-custom-status');
  if (status) {
    if (visual && visual.mode === 'timed') status.textContent = 'Volta ao normal em ' + new Date(visual.expiresAt).toLocaleString('pt-BR');
    else if (visual) status.textContent = 'Visual ativo. O elo real continua o mesmo.';
    else status.textContent = 'Sem alteração visual.';
  }
  renderRankPreview();
}

function refreshRankSurfaces() {
  if (S.view === 'dashboard' && S.dash) renderDashboard();
  if (S.view === 'profile') renderRankCustomizer();
}

async function applyRankVisual(button) {
  const draft = rankDraft();
  if (!TIER_FILE[draft.tier]) { toast('Escolha um elo válido.', 'error'); return; }
  let expiresAt = 0;
  if (S.rankMode === 'timed') {
    const minutes = Number($('#rank-custom-duration') ? $('#rank-custom-duration').value : 0);
    if (!Number.isFinite(minutes) || minutes <= 0) { toast('Escolha uma duração válida.', 'error'); return; }
    expiresAt = Date.now() + minutes * 60000;
  }
  const visual = {
    tier: draft.tier,
    division: draft.division,
    lp: draft.lp,
    mode: S.rankMode,
    expiresAt: expiresAt
  };
  setBusy(button, true);
  try {
    saveRankVisual(visual);
    renderRankCustomizer();
    refreshRankSurfaces();
    toast(S.rankMode === 'permanent' ? 'Visual permanente aplicado.' :
      S.rankMode === 'timed' ? 'Visual aplicado pelo tempo escolhido.' : 'Visual aplicado até fechar o app.', 'success');
  } finally { setBusy(button, false); }
}

function restoreRankVisual() {
  saveRankVisual(null);
  S.rankMode = 'session';
  renderRankCustomizer();
  refreshRankSurfaces();
  toast('Visual restaurado para o rank real.', 'success');
}

function loadTitles(notify) {
  if (S.titlesBusy) return;
  S.titlesBusy = true;
  renderProfileTitles();
  call('live_challenge_titles').then(function (titles) {
    S.titles = titles && typeof titles === 'object' ? titles : { selected: '', titles: [] };
    if (!Array.isArray(S.titles.titles)) S.titles.titles = [];
  }).catch(function (error) {
    S.titlesError = errText(error);
    if (notify) toast(S.titlesError, 'error');
  }).finally(function () {
    S.titlesBusy = false;
    renderProfileTitles();
  });
}

function titleSelectedName() {
  if (!S.titles) return 'Nenhum título selecionado';
  const id = String(S.titles.selected || '');
  const found = S.titles.titles.find(function (title) { return String(title.id) === id; });
  return found ? found.name : (id ? 'Título ' + id : 'Nenhum título selecionado');
}

function renderProfileTitles() {
  setText($('#profile-title-selected'), S.titles ? titleSelectedName() : '');
  setText($('#profile-title-current'), S.titles ? titleSelectedName() : (S.titlesBusy ? 'Carregando títulos…' : 'Nenhum título selecionado'));
  const owned = S.titles && Array.isArray(S.titles.titles) ? S.titles.titles.filter(function (title) { return title.owned; }).length : 0;
  setText($('#profile-title-count'), S.titles ? owned + ' ' + plural(owned, 'título', 'títulos') : (S.titlesBusy ? '…' : '—'));
}

function openTitlePicker() {
  if (!S.titles || !S.titles.titles.length) {
    toast(S.titlesError || 'Nenhum título carregado. Abra o League e atualize o perfil.', 'error');
    return;
  }
  let filter = '';
  let rarity = 'all';
  const list = S.titles.titles.slice().sort(function (a, b) {
    if (Boolean(b.owned) !== Boolean(a.owned)) return a.owned ? -1 : 1;
    return String(a.name).localeCompare(String(b.name), 'pt-BR');
  });
  const html = '<div class="modal wide" role="dialog" aria-modal="true" aria-labelledby="modal-title">' +
    '<div class="modal-head"><div><h2 id="modal-title">Escolher título</h2><p>Os títulos vêm da LCU. Títulos não possuídos aparecem, mas não podem ser aplicados.</p></div>' +
    '<button type="button" class="icon-btn close-x" data-close aria-label="Fechar">×</button></div>' +
    '<div class="modal-body"><div class="picker-toolbar"><div class="input-wrap"><span class="icon search"></span>' +
    '<input id="title-search" class="input" type="search" placeholder="Buscar título…" autocomplete="off" data-autofocus /></div>' +
    '<button type="button" class="btn small ghost" id="title-clear">Remover título</button></div>' +
    '<div id="title-rarity" class="rarity-filters">' + RARITY_FILTERS.map(function (item) {
      return '<button type="button" class="rarity-pill' + (item.key === 'all' ? ' active' : '') + '" data-title-rarity="' + item.key + '">' + item.label + '</button>';
    }).join('') + '</div>' +
    '<div id="title-picker" class="title-picker-list"></div></div></div>';
  openModal(html, function (root, close) {
    const grid = root.querySelector('#title-picker');
    const search = root.querySelector('#title-search');
    function draw() {
      filter = norm(search.value);
      const visible = list.filter(function (title) {
        if (rarity !== 'all' && rarityKey(title.rarity) !== rarity) return false;
        return !filter || contains(title.name, filter) || contains(title.rarity, filter);
      });
      grid.innerHTML = visible.length ? visible.map(function (title) {
        const active = String(title.id) === String(S.titles.selected);
        return '<button type="button" class="title-picker-item' + (active ? ' is-active' : '') + '" data-title-id="' + esc(String(title.id)) + '"' + (title.owned ? '' : ' disabled') + '>' +
          '<span class="title-picker-copy"><b>' + esc(title.name) + '</b><small>' + (title.owned ? 'disponível' : 'não possuído') + '</small></span>' +
          rarityTag(title.rarity) + (active ? '<span class="pill quiet">selecionado</span>' : '') + '</button>';
      }).join('') : '<div class="picker-empty">Nenhum título encontrado.</div>';
    }
    search.addEventListener('input', draw);
    root.querySelector('#title-rarity').addEventListener('click', function (event) {
      const button = event.target.closest('[data-title-rarity]');
      if (!button) return;
      rarity = button.getAttribute('data-title-rarity');
      $$('[data-title-rarity]', root).forEach(function (item) { item.classList.toggle('active', item.getAttribute('data-title-rarity') === rarity); });
      draw();
    });
    root.querySelector('#title-clear').addEventListener('click', function () {
      applyTitle('', root, close);
    });
    grid.addEventListener('click', function (event) {
      const button = event.target.closest('[data-title-id]');
      if (!button) return;
      applyTitle(button.getAttribute('data-title-id'), root, close);
    });
    draw();
  });
}

async function applyTitle(titleId, root, close) {
  const buttons = root ? $$('button', root) : [];
  buttons.forEach(function (button) { button.disabled = true; });
  try {
    const result = await call('live_set_challenge_title', { titleId: titleId });
    S.titles = result && typeof result === 'object' ? result : S.titles;
    if (S.titles && !Array.isArray(S.titles.titles)) S.titles.titles = [];
    renderProfileTitles();
    if (close) close(false);
    toast(titleId ? 'Título aplicado no cliente.' : 'Título removido.', 'success');
  } catch (error) {
    buttons.forEach(function (button) { button.disabled = false; });
    toast(errText(error), 'error');
  }
}

function tokenById(id) {
  return (S.tokenCatalog || []).find(function (t) { return Number(t.id) === Number(id); }) || null;
}

function renderTokens() {
  const host = $('#token-slots');
  if (!host) return;
  if (!S.tokens) {
    host.innerHTML = '<button type="button" class="token-slot empty" disabled><span class="skeleton" style="width:44px;height:44px"></span></button>'.repeat(3);
    return;
  }
  host.innerHTML = S.tokenSlots.map(function (id, index) {
    const token = id ? tokenById(id) : null;
    if (!token) {
      return '<button type="button" class="token-slot empty" data-token-slot="' + index + '">' + icon('plus') +
        '<b>Escolher emblema</b><span>espaço ' + (index + 1) + '</span></button>';
    }
    const tier = String(token.level || 'NONE').toUpperCase();
    const img = TIER_FILE[tier] ? 'assets/riot/tokens/' + TIER_FILE[tier] + '.png' : '';
    return '<button type="button" class="token-slot has" data-token-slot="' + index + '" title="Trocar emblema">' +
      '<div class="token-art">' + (img ? '<img src="' + esc(img) + '" alt="" />' : icon('trophy')) + '</div>' +
      '<b>' + esc(token.name) + '</b><span>' + esc(tier === 'NONE' ? 'sem nível' : tier) + '</span></button>';
  }).join('');
}

function openTokenPicker(index) {
  const tokens = S.tokenCatalog || [];
  if (!tokens.length) { toast('Nenhum emblema disponível. Atualize o perfil com a LCU aberta.', 'error'); return; }
  let filter = '';
  let rarity = 'all';
  const html = '<div class="modal wide" role="dialog" aria-modal="true" aria-labelledby="modal-title">' +
    '<div class="modal-head"><div><h2 id="modal-title">Emblema ' + (index + 1) + '</h2><p>O mesmo emblema pode ser usado em mais de um espaço.</p></div>' +
    '<button type="button" class="icon-btn close-x" data-close aria-label="Fechar">×</button></div>' +
    '<div class="modal-body"><div class="picker-toolbar"><div class="input-wrap"><span class="icon search"></span>' +
    '<input id="token-search" class="input" type="search" placeholder="Buscar emblema…" autocomplete="off" data-autofocus /></div>' +
    '<button type="button" class="btn small ghost" id="token-clear">Limpar espaço</button></div>' +
    '<div id="token-rarity" class="rarity-filters">' + RARITY_FILTERS.map(function (item) {
      return '<button type="button" class="rarity-pill' + (item.key === 'all' ? ' active' : '') + '" data-token-rarity="' + item.key + '">' + item.label + '</button>';
    }).join('') + '</div>' +
    '<div id="token-picker" class="token-picker-grid"></div></div></div>';
  openModal(html, function (root, close) {
    const grid = root.querySelector('#token-picker');
    const search = root.querySelector('#token-search');
    function draw() {
      filter = norm(search.value);
      const list = tokens.filter(function (t) {
        if (rarity !== 'all' && rarityFromLevel(t.level) !== rarity) return false;
        return !filter || contains(t.name, filter) || contains(t.level, filter);
      });
      grid.innerHTML = list.length ? list.map(function (t) {
        const tier = String(t.level || 'NONE').toUpperCase();
        const img = TIER_FILE[tier] ? 'assets/riot/tokens/' + TIER_FILE[tier] + '.png' : '';
        return '<button type="button" class="token-picker-item" data-token-id="' + t.id + '">' +
          (img ? '<img src="' + esc(img) + '" alt="" loading="lazy" />' : icon('trophy')) +
          '<b>' + esc(t.name) + '</b><span class="token-picker-meta">' + esc(tier === 'NONE' ? 'sem nível' : tier) + rarityTag(rarityFromLevel(t.level)) + '</span></button>';
      }).join('') : '<div class="picker-empty">Nenhum emblema encontrado.</div>';
    }
    search.addEventListener('input', draw);
    root.querySelector('#token-rarity').addEventListener('click', function (event) {
      const button = event.target.closest('[data-token-rarity]');
      if (!button) return;
      rarity = button.getAttribute('data-token-rarity');
      $$('[data-token-rarity]', root).forEach(function (item) { item.classList.toggle('active', item.getAttribute('data-token-rarity') === rarity); });
      draw();
    });
    grid.addEventListener('click', function (event) {
      const button = event.target.closest('[data-token-id]');
      if (!button) return;
      S.tokenSlots[index] = Number(button.getAttribute('data-token-id'));
      renderTokens();
      close(false);
    });
    root.querySelector('#token-clear').addEventListener('click', function () {
      S.tokenSlots[index] = 0;
      renderTokens();
      close(false);
    });
    draw();
  });
}

async function applyTokens(button) {
  const ids = S.tokenSlots.filter(function (id) { return Number(id) > 0; });
  setBusy(button, true);
  setText($('#token-status'), 'Aplicando…');
  try {
    const result = await call('live_set_challenge_tokens', { ids: ids });
    S.tokens = result;
    S.tokenSlots = Array.isArray(result.slots) ? result.slots.slice(0, 3) : S.tokenSlots;
    while (S.tokenSlots.length < 3) S.tokenSlots.push(0);
    renderTokens();
    setText($('#token-status'), 'Aplicado pela LCU.');
    toast('Emblemas aplicados.', 'success');
  } catch (error) {
    setText($('#token-status'), errText(error));
    toast(errText(error), 'error');
  } finally {
    setBusy(button, false);
  }
}

async function applyChallengeLevel(button) {
  const level = $('#token-level') ? $('#token-level').value : '';
  const points = Number($('#token-points') ? $('#token-points').value : 0);
  if (!level) { toast('Escolha um nível de desafio.', 'error'); return; }
  if (!Number.isFinite(points) || points < 0) { toast('Pontos inválidos.', 'error'); return; }
  setBusy(button, true);
  setText($('#token-level-status'), 'Aplicando…');
  try {
    await call('live_set_challenge_level', { level: level, points: points });
    setText($('#token-level-status'), 'Aplicado no cliente.');
    toast('Nível de desafio atualizado.', 'success');
  } catch (error) {
    setText($('#token-level-status'), errText(error));
    toast(errText(error), 'error');
  } finally {
    setBusy(button, false);
  }
}

async function pickProfileIcon() {
  try {
    const data = await call('live_profile_icons');
    const choices = (data.icons || []).map(function (iconItem) {
      return { value: String(iconItem.id), label: 'Ícone ' + iconItem.id, image: iconItem.data };
    });
    const current = String(data.current || '');
    choices.sort(function (a, b) { return (b.value === current) - (a.value === current); });
    openChoiceModal('Escolher ícone', 'A LCU aplica o ícone na sua conta. Itens não possuídos podem ser recusados.', choices, async function (value) {
      try {
        await call('live_set_icon', { iconId: Number(value) });
        await loadProfile();
        toast('Ícone atualizado.', 'success');
      } catch (error) { toast(errText(error), 'error'); }
    });
  } catch (error) { toast(errText(error), 'error'); }
}

function pickProfileBackground() {
  openChampionPicker('Fundo do perfil', 'Escolha o campeão e depois a skin do fundo.', async function (championId) {
    try {
      const data = await call('live_champion_skins', { championId: championId });
      const choices = (data.skins || data || []).map(function (skin) {
        return {
          value: String(skin.id),
          label: skin.name || ('Skin ' + skin.id),
          meta: skin.owned === false ? 'não possuída' : (skin.is_base ? 'padrão' : ''),
          image: skin.tile || ''
        };
      });
      openChoiceModal('Escolher fundo', 'O fundo é aplicado pela LCU local.', choices, async function (value) {
        try {
          await call('live_set_background', { skinId: Number(value) });
          await loadProfile();
          toast('Fundo atualizado.', 'success');
        } catch (error) { toast(errText(error), 'error'); }
      });
    } catch (error) { toast(errText(error), 'error'); }
  });
}

async function pickProfileBanner() {
  try {
    const data = await call('live_profile_banners');
    const choices = (data.banners || []).map(function (banner) {
      return { value: String(banner.id), label: banner.name || banner.id, meta: banner.owned === false ? 'não possuído' : (String(banner.id) === String(data.current_banner) ? 'atual' : '') };
    });
    openChoiceModal('Escolher banner', 'Banners e cristas são aplicados pela LCU. O emblema de desafio fica separado.', choices, async function (value) {
      try {
        await call('live_set_regalia_banner', { bannerType: value });
        await loadProfile();
        toast('Banner atualizado.', 'success');
      } catch (error) { toast(errText(error), 'error'); }
    });
  } catch (error) { toast(errText(error), 'error'); }
}

async function applyProfileStatus(event) {
  event.preventDefault();
  const message = $('#profile-status') ? $('#profile-status').value.trim() : '';
  const availability = $('#profile-presence') ? $('#profile-presence').value : '';
  const button = event.target.querySelector('button[type="submit"]');
  setBusy(button, true);
  try {
    if (message) await call('live_set_status', { message: message });
    if (availability) await call('live_set_presence', { availability: availability });
    toast('Status aplicado no cliente.', 'success');
  } catch (error) { toast(errText(error), 'error'); }
  finally { setBusy(button, false); }
}

/* ---------- friends ---------- */

async function ensureFriends() {
  renderFriends();
  if (!S.friendsAt && !S.friendsBusy) await loadFriends();
}

async function loadFriends(notify) {
  if (S.friendsBusy) return;
  S.friendsBusy = true;
  try {
    const list = await call('live_friends');
    S.friends = Array.isArray(list) ? list : [];
    S.friendsAt = Date.now();
    S.friendsError = '';
    renderFriends();
    renderChrome();
  } catch (error) {
    S.friendsError = errText(error);
    renderFriends();
    if (notify) toast(S.friendsError, 'error');
  } finally { S.friendsBusy = false; }
}

function visibleFriends() {
  const q = norm(S.query);
  return S.friends.filter(function (friend) {
    return !q || contains(friend.name, q) || contains(friend.game_name, q) || contains(friend.note, q);
  });
}

function syncFriendsSelection() {
  const ids = new Set(S.friends.map(function (friend) { return friend.id; }));
  S.friendsSelected.forEach(function (id) { if (!ids.has(id)) S.friendsSelected.delete(id); });
  const selected = S.friendsSelected.size;
  setText($('#friends-selected'), selected + ' ' + plural(selected, 'selecionado', 'selecionados'));
  const button = $('#friends-remove-selected');
  if (button) button.disabled = selected === 0;
  const selectAll = $('#friends-select-all');
  if (selectAll) {
    const visible = visibleFriends();
    selectAll.checked = visible.length > 0 && visible.every(function (friend) { return S.friendsSelected.has(friend.id); });
    selectAll.indeterminate = selected > 0 && !selectAll.checked;
  }
}

function renderFriends() {
  const host = $('#friends-list');
  if (!host) return;
  setText($('#friends-count'), String(S.friends.length));
  setText($('#nav-friends'), String(S.friends.length));
  if (!S.friends.length) {
    S.friendsSelected.clear();
    syncFriendsSelection();
    host.innerHTML = emptyHtml('users', S.friendsError ? 'Não foi possível ler os amigos' : 'Nenhum amigo carregado',
      esc(S.friendsError || 'Abra o League e sincronize a lista. Nada é enviado para fora deste computador.'),
      '<button type="button" class="btn small" id="friends-empty-refresh">Sincronizar</button>');
    const button = $('#friends-empty-refresh');
    if (button) button.addEventListener('click', function () { loadFriends(true); });
    return;
  }
  const list = visibleFriends();
  if (!list.length) {
    host.innerHTML = emptyHtml('search', 'Nenhum amigo encontrado', 'Tente outro nome ou Riot ID.');
    syncFriendsSelection();
    return;
  }
  host.innerHTML = list.map(function (friend) {
    const state = availabilityInfo(friend.availability);
    const selected = S.friendsSelected.has(friend.id);
    return '<article class="friend-row' + (selected ? ' is-selected' : '') + '" data-friend-row="' + esc(friend.id) + '">' +
      '<input type="checkbox" class="friend-check" data-friend-select="' + esc(friend.id) + '" aria-label="Selecionar ' + esc(friend.name) + '"' + (selected ? ' checked' : '') + ' />' +
      '<div class="friend-avatar"><span class="friend-initials">' + esc(initials(friend.name)) + '</span><span class="friend-dot ' + state.cls + '"></span></div>' +
      '<div class="friend-copy"><b>' + esc(friend.name) + '</b><span>' + esc(friend.note || friend.game_name || state.label) + '</span></div>' +
      '<div class="friend-side"><span class="pill quiet">' + esc(state.label) + '</span>' +
      '<button type="button" class="icon-btn" data-friend-remove="' + esc(friend.id) + '" aria-label="Remover ' + esc(friend.name) + '">' + icon('trash') + '</button></div></article>';
  }).join('');
  syncFriendsSelection();
}

async function removeFriend(id, name) {
  const ok = await confirmDialog('Remover amigo', 'Remover “' + name + '” da sua lista? A conta da outra pessoa não é afetada.', 'Remover', true);
  if (!ok) return;
  try {
    await call('live_remove_friend', { friendId: id });
    S.friends = S.friends.filter(function (friend) { return friend.id !== id; });
    S.friendsSelected.delete(id);
    renderFriends();
    toast('Amigo removido.', 'success');
  } catch (error) { toast(errText(error), 'error'); }
}

async function removeAllFriends() {
  if (!S.friends.length) return;
  const ok = await confirmDialog('Remover todos os amigos', 'Serão removidos ' + S.friends.length + ' amigos da lista desta conta. Esta ação é aplicada pela LCU e não pode ser desfeita pelo KINDRED.', 'Remover todos', true);
  if (!ok) return;
  const button = $('#friends-remove-all');
  setBusy(button, true);
  try {
    const removed = await call('live_remove_all_friends');
    toast(String(removed) + ' amigos removidos.', 'success');
    await loadFriends();
  } catch (error) { toast(errText(error), 'error'); }
  finally { setBusy(button, false); }
}


async function removeSelectedFriends() {
  const ids = Array.from(S.friendsSelected);
  if (!ids.length) return;
  const ok = await confirmDialog('Remover selecionados', 'Remover ' + ids.length + ' ' + plural(ids.length, 'amigo', 'amigos') + ' da lista desta conta? A ação é aplicada pela LCU e não pode ser desfeita pelo KINDRED.', 'Remover selecionados', true);
  if (!ok) return;
  const button = $('#friends-remove-selected');
  setBusy(button, true);
  try {
    const result = await call('live_remove_friends', { friendIds: ids });
    const removed = Number(result && result.removed) || 0;
    const failed = Array.isArray(result && result.failed) ? result.failed : [];
    ids.forEach(function (id) { S.friendsSelected.delete(id); });
    S.friends = S.friends.filter(function (friend) { return ids.indexOf(friend.id) < 0 || failed.indexOf(friend.id) >= 0; });
    renderFriends();
    if (failed.length) toast(removed + ' removidos; ' + failed.length + ' não puderam ser removidos.', 'warn');
    else toast(removed + ' ' + plural(removed, 'amigo removido', 'amigos removidos') + '.', 'success');
  } catch (error) { toast(errText(error), 'error'); }
  finally { setBusy(button, false); syncFriendsSelection(); }
}

function toggleFriendSelection(id, checked) {
  if (checked) S.friendsSelected.add(id);
  else S.friendsSelected.delete(id);
  const row = $('[data-friend-row="' + String(id).replace(/"/g, '\\"') + '"]');
  if (row) row.classList.toggle('is-selected', checked);
  syncFriendsSelection();
}

function toggleAllVisibleFriends(checked) {
  visibleFriends().forEach(function (friend) {
    if (checked) S.friendsSelected.add(friend.id);
    else S.friendsSelected.delete(friend.id);
  });
  renderFriends();
}

/* ---------- automation ---------- */

function roleForState(raw) {
  const role = norm(raw);
  if (role === 'middle' || role === 'mid') return 'mid';
  if (role === 'utility' || role === 'support') return 'support';
  if (role === 'bottom' || role === 'adc' || role === 'bot') return 'bottom';
  if (role === 'jungle') return 'jungle';
  if (role === 'top') return 'top';
  return '';
}

function autoConfigFor(kind) {
  return S.auto[kind];
}

function priorityFor(kind, role) {
  const config = autoConfigFor(kind);
  return (config.priorities && config.priorities[role]) ? config.priorities[role].slice() : [];
}

function priorityExcluded(kind, state) {
  const excluded = new Set();
  (state.banned_ids || []).forEach(function (id) { excluded.add(Number(id)); });
  (state.ally_hover_ids || []).forEach(function (id) { excluded.add(Number(id)); });
  // No pick, campeões já escolhidos pelo time inimigo também saem da lista.
  // No ban eles continuam válidos: banir o hover inimigo é intencional.
  if (kind === 'pick') {
    (state.enemy_hover_ids || []).forEach(function (id) { excluded.add(Number(id)); });
  }
  if (state.my_champion_id) excluded.add(Number(state.my_champion_id));
  return excluded;
}

function choosePriority(kind, role, state) {
  const excluded = priorityExcluded(kind, state);
  const perRole = priorityFor(kind, role);
  const fallback = (autoConfigFor(kind).fallback || []).slice();
  const list = perRole.concat(fallback.filter(function (id) { return perRole.indexOf(id) < 0; }));
  for (let i = 0; i < list.length; i += 1) {
    const id = Number(list[i]);
    if (id > 0 && !excluded.has(id) && championById(id)) return id;
  }
  return 0;
}

function roleButtons(host, kind) {
  if (!host) return;
  const active = kind === 'pick' ? S.autoPickRole : S.autoBanRole;
  host.innerHTML = ROLE_ORDER.map(function (role) {
    return '<button type="button" class="role-tab' + (role === active ? ' active' : '') + '" data-auto-role="' + role + '" data-auto-kind="' + kind + '" role="tab" aria-selected="' + (role === active ? 'true' : 'false') + '">' + ROLE_LABEL[role] + '</button>';
  }).join('');
}

function priorityRow(kind, id, index, fallback) {
  const champ = championById(id);
  if (!champ) return '';
  return '<div class="priority-row" data-priority-kind="' + kind + '" data-priority-id="' + id + '" data-priority-fallback="' + (fallback ? '1' : '0') + '">' +
    '<span class="priority-index">' + (index + 1) + '</span>' +
    '<span class="priority-icon">' + champImg(id, champ.name, '', champ.name) + '</span>' +
    '<span class="priority-name"><b>' + esc(champ.name) + '</b><span>' + esc(champ.title || '') + '</span></span>' +
    '<span class="priority-buttons">' +
      '<button type="button" class="icon-btn up" data-priority-up="' + id + '" aria-label="Subir ' + esc(champ.name) + '">' + icon('chevron') + '</button>' +
      '<button type="button" class="icon-btn down" data-priority-down="' + id + '" aria-label="Descer ' + esc(champ.name) + '">' + icon('chevron') + '</button>' +
      '<button type="button" class="icon-btn" data-priority-remove="' + id + '" aria-label="Remover ' + esc(champ.name) + '">' + icon('x') + '</button>' +
    '</span></div>';
}

function renderPriorityList(host, kind, ids, fallback) {
  if (!host) return;
  if (!ids.length) {
    host.innerHTML = '<div class="priority-empty">' + (fallback ? 'Sem reserva. A automação não escolhe sozinha.' : 'Nenhum campeão nesta rota. Adicione na ordem de preferência.') + '</div>';
    return;
  }
  host.innerHTML = ids.map(function (id, index) {
    const champ = championById(id);
    if (!champ) return '';
    return '<div class="priority-row" data-priority-kind="' + kind + '" data-priority-id="' + id + '" data-priority-fallback="' + (fallback ? '1' : '0') + '">' +
      '<span class="priority-index">' + (index + 1) + '</span>' +
      '<span class="priority-icon">' + champImg(id, champ.name, '', champ.name) + '</span>' +
      '<span class="priority-name"><b>' + esc(champ.name) + '</b><span>' + esc(champ.title || '') + '</span></span>' +
      '<span class="priority-buttons">' +
        '<button type="button" class="icon-btn up" data-priority-up="' + id + '" aria-label="Subir ' + esc(champ.name) + '">' + icon('chevron') + '</button>' +
        '<button type="button" class="icon-btn down" data-priority-down="' + id + '" aria-label="Descer ' + esc(champ.name) + '">' + icon('chevron') + '</button>' +
        '<button type="button" class="icon-btn" data-priority-remove="' + id + '" aria-label="Remover ' + esc(champ.name) + '">' + icon('x') + '</button>' +
      '</span></div>';
  }).join('');
}

function renderAutomation() {
  if (!$('#view-automation')) return;
  if (!S.autoPickRole) S.autoPickRole = 'top';
  if (!S.autoBanRole) S.autoBanRole = 'top';
  const master = $('#auto-master');
  if (master) master.checked = Boolean(S.auto.master);
  setText($('#auto-master-state'), S.auto.master
    ? 'Ativa. O KINDRED age quando a LCU permite; você pode pausar só nesta seleção.'
    : 'Pausada. Nada será pickado ou banido automaticamente.');
  const pickEnabled = $('#pick-enabled');
  if (pickEnabled) pickEnabled.checked = Boolean(S.auto.pick.enabled);
  const banEnabled = $('#ban-enabled');
  if (banEnabled) banEnabled.checked = Boolean(S.auto.ban.enabled);
  const fill = $('#fill-autofill');
  if (fill) fill.checked = Boolean(S.auto.pick.fillAutofill);
  $$('[data-pick-mode]').forEach(function (button) {
    const active = button.getAttribute('data-pick-mode') === S.auto.pick.mode;
    button.classList.toggle('active', active);
    button.setAttribute('aria-pressed', active ? 'true' : 'false');
  });
  roleButtons($('#pick-roles'), 'pick');
  roleButtons($('#ban-roles'), 'ban');
  const pickRole = S.autoPickRole;
  const banRole = S.autoBanRole;
  renderPriorityList($('#pick-list'), 'pick', priorityFor('pick', pickRole), false);
  renderPriorityList($('#pick-fallback-list'), 'pick', S.auto.pick.fallback || [], true);
  renderPriorityList($('#ban-list'), 'ban', priorityFor('ban', banRole), false);
  renderPriorityList($('#ban-fallback-list'), 'ban', S.auto.ban.fallback || [], true);
  const accept = $('#auto-accept');
  if (accept && S.settings) accept.checked = Boolean(S.settings.auto_accept_ready_check);
  setText($('#auto-accept-state'), S.settings && S.settings.auto_accept_ready_check ? 'Ligado' : 'Desligado');
  setText($('#pick-status'), S.auto.pick.enabled
    ? (S.auto.pick.mode === 'lock' ? 'Na minha vez, confirma o primeiro campeão válido da lista.' : 'Faz o prepick do primeiro campeão válido quando a LCU permite.')
    : 'Pick automático desligado.');
  setText($('#ban-status'), S.auto.ban.enabled ? 'Bane o primeiro campeão válido que não esteja hoverado por você ou por aliados.' : 'Ban automático desligado.');
  renderAutoLive(S.autoState);
  renderAutoLog();
}

function renderAutoLog() {
  const host = $('#auto-log');
  if (!host) return;
  if (!S.autoLog.length) {
    host.innerHTML = '<div class="auto-log-empty">Nenhuma ação registrada nesta sessão.</div>';
    return;
  }
  host.innerHTML = S.autoLog.slice(0, 8).map(function (entry) {
    return '<div class="auto-log-row"><span>' + esc(entry.time) + '</span><b>' + esc(entry.text) + '</b></div>';
  }).join('');
}

function logAuto(text) {
  const now = new Date();
  S.autoLog.unshift({ time: now.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit', second: '2-digit' }), text: text });
  S.autoLog = S.autoLog.slice(0, 30);
  renderAutoLog();
}

function renderAutoLive(state) {
  const host = $('#auto-live');
  if (!host) return;
  if (!state) {
    host.innerHTML = 'Abra o League e entre na seleção de campeões.';
    setText($('#auto-next'), 'Nada a fazer agora');
    setText($('#auto-next-detail'), 'A automação decide quando a seleção começar.');
    const run = $('#auto-run-now');
    if (run) run.disabled = true;
    return;
  }
  if (!state.active) {
    host.innerHTML = '<div class="auto-live-idle"><b>Fora da seleção</b><span>Aguardando o champ select abrir.</span></div>';
    setText($('#auto-session-badge'), 'Sessão livre');
    setText($('#auto-next'), 'Nada a fazer agora');
    setText($('#auto-next-detail'), S.auto.master ? 'Assistente ligado, aguardando a fila.' : 'Assistente pausado.');
    const run = $('#auto-run-now');
    if (run) run.disabled = true;
    return;
  }
  const role = roleForState(state.my_role);
  const timer = state.timer_ms > 0 ? Math.ceil(state.timer_ms / 1000) + 's' : '—';
  host.innerHTML = '<div class="auto-live-head"><span class="micro">Seleção ativa</span><span class="pill quiet">' + esc(timer) + '</span></div>' +
    '<div class="auto-live-stats">' +
    '<div><span>Rota</span><b>' + esc(role ? ROLE_LABEL[role] : 'não definida') + '</b></div>' +
    '<div><span>Seu campeão</span><b>' + esc(state.my_champion || 'nenhum') + '</b></div>' +
    '<div><span>Pick</span><b>' + (state.my_pick_action_id ? (state.my_pick || 'ação aberta') : 'fechado') + '</b></div>' +
    '<div><span>Ban</span><b>' + (state.my_ban_action_id ? (state.my_ban || 'ação aberta') : 'fechado') + '</b></div>' +
    '</div>';
  const action = state.my_pick_action_id ? 'pick' : (state.my_ban_action_id ? 'ban' : '');
  setText($('#auto-session-badge'), S.autoSessionPaused ? 'Pausada nesta seleção' : 'Na seleção');
  if (action === 'pick') {
    setText($('#auto-next'), 'Pick disponível');
    setText($('#auto-next-detail'), S.auto.pick.mode === 'lock' ? 'Vai confirmar o campeão na sua vez.' : 'Vai escolher o campeão (hover).');
  } else if (action === 'ban') {
    setText($('#auto-next'), 'Ban disponível');
    setText($('#auto-next-detail'), 'Vai banir o primeiro campeão válido da lista.');
  } else {
    setText($('#auto-next'), 'Aguardando sua ação');
    setText($('#auto-next-detail'), 'O KINDRED observa a seleção sem mexer no que não é seu.');
  }
  const run = $('#auto-run-now');
  if (run) run.disabled = !action || S.autoSessionPaused;
  const pause = $('#auto-session-pause');
  if (pause) setText(pause, S.autoSessionPaused ? 'Retomar nesta seleção' : 'Pausar nesta seleção');
}

async function refreshAutoState(notify) {
  if (S.autoBusy) return;
  S.autoBusy = true;
  try {
    const state = await call('live_champ_select_state');
    S.autoState = state;
    S.autoStateAt = Date.now();
    S.autoError = '';
    if (!state.active) {
      S.autoSessionPaused = false;
      // Cada champ select recomeça os IDs de ação; limpar a assinatura
      // evita que o mesmo pick seja considerado já executado na partida seguinte.
      S.autoActedSig = '';
    }
    renderAutoLive(state);
  } catch (error) {
    S.autoError = errText(error);
    S.autoState = null;
    setText($('#auto-error'), S.autoError);
    renderAutoLive(null);
    if (notify) toast(S.autoError, 'error');
  } finally { S.autoBusy = false; }
}

async function executeAutoNow() {
  if (S.autoSessionPaused) { toast('A seleção está pausada nesta sessão.', 'error'); return; }
  const state = await call('live_champ_select_state').catch(function (error) { toast(errText(error), 'error'); return null; });
  if (!state) return;
  S.autoState = state;
  renderAutoLive(state);
  await actOnChampSelect(state, true);
}

async function performChampAction(actionId, championId, complete) {
  let lastError = null;
  for (let attempt = 0; attempt < 2; attempt += 1) {
    try {
      await call('live_champ_select_action', { actionId: actionId, championId: championId, complete: complete });
      return;
    } catch (error) {
      lastError = error;
      if (!complete || attempt === 1) throw error;
      await new Promise(function (resolve) { window.setTimeout(resolve, 450); });
    }
  }
  throw lastError;
}

async function actOnChampSelect(state, force) {
  if (!state || !state.active) return;
  if (S.autoSessionPaused && !force) return;
  const role = roleForState(state.my_role);
  const pickEnabled = force || S.auto.pick.enabled;
  const banEnabled = force || S.auto.ban.enabled;
  if (banEnabled && state.my_ban_action_id) {
    const banId = choosePriority('ban', role, state);
    const sig = 'ban:' + (state.game_id || 0) + ':' + state.my_ban_action_id + ':' + banId;
    if (banId && sig !== S.autoActedSig) {
      try {
        await performChampAction(state.my_ban_action_id, banId, true);
        S.autoActedSig = sig;
        S.autoError = '';
        setText($('#auto-error'), '');
        logAuto('Ban confirmado: ' + championName(banId));
        toast('Ban aplicado: ' + championName(banId), 'success');
      } catch (error) {
        S.autoActedSig = '';
        S.autoError = errText(error);
        setText($('#auto-error'), S.autoError);
      }
      return;
    }
  }
  if (pickEnabled && state.my_pick_action_id) {
    const pickId = choosePriority('pick', role, state);
    const complete = S.auto.pick.mode === 'lock' || force;
    const sig = 'pick:' + (state.game_id || 0) + ':' + state.my_pick_action_id + ':' + pickId + ':' + complete;
    if (pickId && sig !== S.autoActedSig) {
      try {
        await performChampAction(state.my_pick_action_id, pickId, complete);
        S.autoActedSig = sig;
        S.autoError = '';
        setText($('#auto-error'), '');
        logAuto((complete ? 'Pick confirmado: ' : 'Pré-selecionado: ') + championName(pickId));
        toast((complete ? 'Pick confirmado: ' : 'Pré-selecionado: ') + championName(pickId), 'success');
      } catch (error) {
        S.autoActedSig = '';
        S.autoError = errText(error);
        setText($('#auto-error'), S.autoError);
      }
    }
  }
}

function championName(id) {
  const champ = championById(id);
  return champ ? champ.name : String(id);
}

async function autoTick() {
  if (!S.unlocked || !S.auto.master || S.autoBusy || Date.now() < S.autoBusyUntil) return;
  S.autoBusy = true;
  S.autoBusyUntil = Date.now() + 900;
  try {
    const state = await call('live_champ_select_state');
    S.autoState = state;
    S.autoStateAt = Date.now();
    S.autoError = '';
    if (!state.active) {
      S.autoSessionPaused = false;
      // Cada champ select recomeça os IDs de ação; limpar a assinatura
      // evita que o mesmo pick seja considerado já executado na partida seguinte.
      S.autoActedSig = '';
    }
    renderAutoLive(state);
    if (state.active && !S.autoSessionPaused) await actOnChampSelect(state, false);
  } catch (error) {
    if (Date.now() - S.autoLastErrorAt > 12000) {
      S.autoLastErrorAt = Date.now();
      S.autoError = errText(error);
      setText($('#auto-error'), S.autoError);
    }
  } finally { S.autoBusy = false; }
}

async function checkAutoAccept() {
  if (!S.unlocked || !S.settings || !S.settings.auto_accept_ready_check) return;
  if (Date.now() - S.lastAutoAcceptAt < 3000) return;
  S.lastAutoAcceptAt = Date.now();
  try {
    const overview = await call('live_overview');
    S.dash = S.dash || overview;
    const phase = norm(overview.phase);
    if (phase === 'readycheck' || phase === 'ready check' || phase === 'partida encontrada') {
      await call('live_accept_ready');
      logAuto('Ready check aceito.');
      toast('Partida aceita automaticamente.', 'success');
    }
  } catch (_) {
    // Sem ready check aberto a LCU devolve erro; silêncio é intencional.
  }
}

function addPriority(kind, role, id, fallback) {
  const config = autoConfigFor(kind);
  const list = fallback ? config.fallback : config.priorities[role];
  if (!list) return;
  if (list.indexOf(id) >= 0) { toast('Esse campeão já está na lista.', 'error'); return; }
  list.push(id);
  saveAutomationConfig();
  renderAutomation();
}

function removePriority(kind, id, fallback) {
  const config = autoConfigFor(kind);
  if (fallback) config.fallback = config.fallback.filter(function (value) { return Number(value) !== Number(id); });
  else {
    const role = kind === 'pick' ? S.autoPickRole : S.autoBanRole;
    config.priorities[role] = config.priorities[role].filter(function (value) { return Number(value) !== Number(id); });
  }
  saveAutomationConfig();
  renderAutomation();
}

function movePriority(kind, id, direction, fallback) {
  const config = autoConfigFor(kind);
  const role = kind === 'pick' ? S.autoPickRole : S.autoBanRole;
  const list = fallback ? config.fallback : config.priorities[role];
  if (!list) return;
  const index = list.indexOf(Number(id));
  const target = index + direction;
  if (index < 0 || target < 0 || target >= list.length) return;
  const value = list[index];
  list[index] = list[target];
  list[target] = value;
  saveAutomationConfig();
  renderAutomation();
}

async function saveAutoAccept(enabled) {
  if (!S.settings) return;
  const previous = S.settings.auto_accept_ready_check;
  S.settings.auto_accept_ready_check = Boolean(enabled);
  setText($('#auto-accept-state'), enabled ? 'Ligado' : 'Desligado');
  try {
    S.settings = await call('save_settings', { settings: S.settings });
    toast(enabled ? 'Aceite automático ligado.' : 'Aceite automático desligado.', 'success');
  } catch (error) {
    S.settings.auto_accept_ready_check = previous;
    const box = $('#auto-accept');
    if (box) box.checked = previous;
    setText($('#auto-accept-state'), previous ? 'Ligado' : 'Desligado');
    toast(errText(error), 'error');
  }
}

async function dodgeSelect() {
  const ok = await confirmDialog('Sair da seleção', 'Sair agora aplica a penalidade de fila da Riot. Esta ação não pode ser desfeita.', 'Sair da seleção', true);
  if (!ok) return;
  const button = $('#auto-dodge');
  setBusy(button, true);
  try {
    await call('live_dodge_champ_select');
    logAuto('Saiu da seleção.');
    toast('Seleção abandonada.', 'success');
  } catch (error) { toast(errText(error), 'error'); }
  finally { setBusy(button, false); }
}

async function restartClientUx() {
  const ok = await confirmDialog('Reiniciar a interface', 'A interface do League será fechada e reaberta. A partida em andamento não é encerrada.', 'Reiniciar', false);
  if (!ok) return;
  const button = $('#auto-restart');
  setBusy(button, true);
  try {
    await call('live_restart_client_ux');
    toast('Interface reiniciada.', 'success');
  } catch (error) { toast(errText(error), 'error'); }
  finally { setBusy(button, false); }
}


/* ---------- LCU status / tools ---------- */

function renderLcu() {
  const pill = $('#lcu-status');
  if (pill) {
    pill.classList.toggle('on', Boolean(S.lcu.league));
    pill.classList.toggle('off', !S.lcu.league);
  }
  setText($('#lcu-label'), S.lcu.league ? 'LCU conectada' : (S.lcu.riot ? 'Riot aberto' : 'LCU offline'));
  const dot = $('#tool-lcu-dot');
  if (dot) {
    dot.classList.toggle('on', Boolean(S.lcu.league));
    dot.classList.toggle('off', !S.lcu.league);
  }
  setText($('#tool-lcu-riot'), S.lcu.riot ? 'Aberto' : 'Fechado');
  setText($('#tool-lcu-league'), S.lcu.league ? 'Aberto' : 'Fechado');
  const riot = $('#tool-lcu-riot');
  if (riot) { riot.classList.toggle('on', S.lcu.riot); riot.classList.toggle('off', !S.lcu.riot); }
  const league = $('#tool-lcu-league');
  if (league) { league.classList.toggle('on', S.lcu.league); league.classList.toggle('off', !S.lcu.league); }
  const when = S.lcuAt ? new Date(S.lcuAt).toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit', second: '2-digit' }) : '';
  setText($('#lcu-checked'), when ? 'LCU consultada às ' + when : 'LCU não consultada');
  setText($('#tool-checked'), when || '—');
  const accept = $('#tool-accept');
  if (accept) accept.disabled = !S.lcu.league;
  const launch = $('#launch-league');
  if (launch) launch.disabled = false;
}

async function refreshLcuStatus(options) {
  const opts = options || {};
  if (S.lcuBusy) return;
  S.lcuBusy = true;
  try {
    const result = await call('probe_lcu');
    S.lcu = { riot: Boolean(result.riot), league: Boolean(result.league) };
    S.lcuAt = Date.now();
    renderLcu();
    if (S.lcu.league && S.view === 'dashboard' && Date.now() - S.dashAt > 25000) ensureDashboard();
    if (S.view === 'tools') updateToolPhase();
  } catch (error) {
    S.lcu = { riot: false, league: false };
    S.lcuAt = Date.now();
    renderLcu();
    if (opts.notify) toast(errText(error), 'error');
  } finally { S.lcuBusy = false; }
}

function updateToolPhase() {
  if (!S.dash) { setText($('#tool-phase'), S.lcu.league ? '—' : 'Cliente fechado'); return; }
  const phase = S.dash.phase || '—';
  setText($('#tool-phase'), phase);
  const phaseEl = $('#tool-phase');
  if (phaseEl) phaseEl.classList.toggle('busy', norm(phase) === 'readycheck' || norm(phase) === 'champselect' || norm(phase) === 'champ select');
  const accept = $('#tool-accept');
  if (accept) accept.disabled = !S.lcu.league || norm(phase) !== 'readycheck';
}

async function refreshTools(notify) {
  await refreshLcuStatus({ notify: notify });
  if (!S.lcu.league) {
    setText($('#tool-phase'), 'Cliente fechado');
    const accept = $('#tool-accept');
    if (accept) accept.disabled = true;
    if (notify) toast('Abra o League para consultar a LCU.', 'error');
    return;
  }
  try {
    const overview = await call('live_overview');
    S.dash = overview;
    S.dashAt = Date.now();
    updateToolPhase();
  } catch (error) {
    setText($('#tool-phase'), 'Sem leitura');
    if (notify) toast(errText(error), 'error');
  }
}

async function acceptReady(automatic) {
  try {
    await call('live_accept_ready');
    toast(automatic ? 'Ready check aceito automaticamente.' : 'Ready check aceito.', 'success');
    if (S.view === 'dashboard') await refreshDashboard(true);
    if (S.view === 'tools') await refreshTools(false);
  } catch (error) {
    if (!automatic) toast(errText(error), 'error');
  }
}

async function launch(target) {
  try {
    await call(target === 'riot' ? 'launch_riot' : 'launch_league');
    toast(target === 'riot' ? 'Riot Client iniciado.' : 'League of Legends iniciado.', 'success');
    window.setTimeout(function () { refreshLcuStatus({ silent: true }); }, 2500);
  } catch (error) { toast(errText(error), 'error'); }
}

async function logoutRiot() {
  const ok = await confirmDialog('Sair da conta Riot', 'Isso encerra a sessão do Riot Client neste computador. As contas salvas no KINDRED não são apagadas.', 'Sair da conta Riot', true);
  if (!ok) return;
  try {
    const result = await call('logout_riot', { confirmed: true });
    const parts = [];
    if (result.authorization_revoked) parts.push('autorização revogada');
    if (result.session_destroyed) parts.push('sessão encerrada');
    toast(parts.length ? 'Riot: ' + parts.join(', ') + '.' : 'Logout solicitado.', 'success');
    await refreshLcuStatus({ silent: true });
  } catch (error) { toast(errText(error), 'error'); }
}

async function openDataFolder() {
  try { await call('open_data_folder'); }
  catch (error) { toast(errText(error), 'error'); }
}

/* ---------- settings ---------- */

function syncToolState() {
  setText($('#tool-data-path'), (S.status && S.status.data_dir) || '—');
  if ($('#save-settings-status')) setText($('#save-settings-status'), '');
  renderLcu();
}

function renderSettings() {
  if (!S.settings) return;
  const s = S.settings;
  const setValue = function (selector, value) { const el = $(selector); if (el) el.value = String(value); };
  setValue('#set-auto-lock', s.auto_lock_minutes);
  setValue('#set-clipboard', s.clipboard_clear_seconds);
  setValue('#set-lcu-poll', s.lcu_poll_seconds);
  const confirm = $('#set-confirm-login'); if (confirm) confirm.checked = Boolean(s.confirm_before_login);
  const fallback = $('#set-clipboard-fallback'); if (fallback) fallback.checked = Boolean(s.allow_clipboard_fallback);
  const has = Boolean(S.status && S.status.has_master_password);
  const remembered = Boolean(S.status && S.status.remember_device);
  setText($('#master-desc'), has
    ? 'O KINDRED pede a senha mestra a cada abertura. Ela não fica gravada no arquivo.'
    : 'Sem senha mestra, a chave é selada pelo DPAPI deste usuário Windows.');
  setText($('#change-master'), has ? 'Trocar senha mestra' : 'Adicionar senha mestra');
  setHidden($('#remove-master'), !has);
  setText($('#remember-desc'), has
    ? (remembered ? 'A senha mestra está lembrada neste dispositivo pelo DPAPI. Quem usa sua conta do Windows pode abrir o KINDRED.' : 'A senha mestra não está lembrada neste dispositivo.')
    : 'Sem senha mestra, a chave é selada pelo DPAPI deste usuário Windows.');
  setHidden($('#forget-remember'), !has || !remembered);
  setText($('#vault-path'), (S.status && S.status.data_dir) || '—');
  syncToolState();
  const accept = $('#auto-accept');
  if (accept) accept.checked = Boolean(s.auto_accept_ready_check);
  setText($('#auto-accept-state'), s.auto_accept_ready_check ? 'Ligado' : 'Desligado');
}

async function saveSettings(event) {
  event.preventDefault();
  const button = event.target.querySelector('button[type="submit"]');
  const next = Object.assign({}, S.settings, {
    auto_lock_minutes: Number($('#set-auto-lock').value),
    clipboard_clear_seconds: Number($('#set-clipboard').value),
    lcu_poll_seconds: Number($('#set-lcu-poll').value),
    confirm_before_login: Boolean($('#set-confirm-login').checked),
    allow_clipboard_fallback: Boolean($('#set-clipboard-fallback').checked)
  });
  if (!Number.isFinite(next.auto_lock_minutes) || next.auto_lock_minutes < 1 || next.auto_lock_minutes > 1440) { toast('Auto-ocultar deve ficar entre 1 e 1440 minutos.', 'error'); return; }
  if (!Number.isFinite(next.clipboard_clear_seconds) || next.clipboard_clear_seconds < 0 || next.clipboard_clear_seconds > 600) { toast('Limpeza do clipboard deve ficar entre 0 e 600 segundos.', 'error'); return; }
  if (!Number.isFinite(next.lcu_poll_seconds) || next.lcu_poll_seconds < 5 || next.lcu_poll_seconds > 300) { toast('Consulta da LCU deve ficar entre 5 e 300 segundos.', 'error'); return; }
  setBusy(button, true);
  setText($('#settings-status'), 'Salvando…');
  try {
    S.settings = await call('save_settings', { settings: next });
    renderSettings();
    startTimers();
    setText($('#settings-status'), 'Preferências salvas.');
    toast('Preferências salvas.', 'success');
  } catch (error) {
    setText($('#settings-status'), errText(error));
    toast(errText(error), 'error');
  } finally { setBusy(button, false); }
}

/* ---------- about and updates ---------- */

function installedVersion() {
  return (S.status && S.status.version) || APP_VERSION;
}

function renderAbout() {
  setText($('#about-version'), 'v' + installedVersion());
  renderUpdate();
}

function ensureAbout() {
  renderAbout();
  if (!S.update && !S.updateBusy) checkUpdate(false);
}

function plainReleaseNotes(text) {
  return String(text || '')
    .replace(/\r/g, '')
    .replace(/^#{1,6}\s*/gm, '')
    .replace(/\*\*([^*]+)\*\*/g, '$1')
    .replace(/__([^_]+)__/g, '$1')
    .replace(/`([^`]+)`/g, '$1')
    .replace(/^\s*[-*]\s+/gm, '• ')
    .replace(/^\s*>\s?/gm, '')
    .replace(/\[([^\]]+)\]\((https?:\/\/[^)]+)\)/g, '$1 ($2)')
    .trim();
}

function renderUpdate() {
  const pill = $('#update-pill');
  const copy = $('#update-copy');
  const notes = $('#update-notes');
  const download = $('#update-download');
  const release = $('#update-release');
  const info = S.update;
  if (!pill || !copy) return;
  if (S.updateBusy) {
    pill.className = 'pill quiet';
    pill.textContent = 'verificando';
    copy.textContent = 'Consultando a release mais recente no GitHub…';
    if (notes) { notes.classList.add('hidden'); notes.textContent = ''; }
    if (download) download.classList.add('hidden');
    if (release) release.classList.add('hidden');
    return;
  }
  if (!info) {
    pill.className = 'pill quiet';
    pill.textContent = 'não verificada';
    copy.textContent = 'Compare a versão instalada com a release mais recente publicada no GitHub.';
    if (notes) { notes.classList.add('hidden'); notes.textContent = ''; }
    if (download) download.classList.add('hidden');
    if (release) release.classList.add('hidden');
    return;
  }
  if (info.error) {
    pill.className = 'pill warn';
    pill.textContent = 'sem conexão';
    copy.textContent = 'Não foi possível verificar agora: ' + info.error;
    if (notes) { notes.classList.add('hidden'); notes.textContent = ''; }
    if (download) download.classList.add('hidden');
    if (release) release.classList.add('hidden');
    return;
  }
  if (info.available) {
    pill.className = 'pill';
    pill.textContent = 'atualização disponível';
    copy.textContent = 'A versão ' + (info.latest_version || '?') + ' está disponível. Você está na ' + (info.current_version || installedVersion()) + '.';
    if (download) {
      download.classList.toggle('hidden', !info.download_url);
      download.setAttribute('data-update-url', info.download_url || '');
    }
    if (release) {
      release.classList.remove('hidden');
      release.setAttribute('data-update-url', info.release_url || '');
    }
  } else {
    const latest = info.latest_version || info.current_version || installedVersion();
    const current = info.current_version || installedVersion();
    pill.className = 'pill quiet';
    pill.textContent = latest === current ? 'em dia' : 'release anterior';
    copy.textContent = latest === current
      ? 'Você está na versão mais recente (' + current + ').'
      : 'Nenhuma versão mais nova publicada. A release mais recente é ' + latest + '.';
    if (download) download.classList.add('hidden');
    if (release) { release.classList.add('hidden'); release.setAttribute('data-update-url', ''); }
  }
  if (notes) {
    const text = plainReleaseNotes(info.notes);
    notes.textContent = text.length > 900 ? text.slice(0, 900) + '…' : text;
    notes.classList.toggle('hidden', !text);
  }
}

async function checkUpdate(notify) {
  if (S.updateBusy) return;
  S.updateBusy = true;
  renderUpdate();
  const button = $('#update-check');
  setBusy(button, true);
  try {
    const info = await call('check_update');
    S.update = info && typeof info === 'object' ? info : { available: false, current_version: installedVersion(), latest_version: installedVersion(), notes: '' };
  } catch (error) {
    S.update = { error: errText(error), available: false, current_version: installedVersion(), latest_version: '' };
    if (notify) toast('Não foi possível verificar atualizações: ' + errText(error), 'error');
  } finally {
    S.updateBusy = false;
    setBusy(button, false);
    renderUpdate();
  }
}

async function openExternal(url) {
  const clean = String(url || '').trim();
  if (!/^https:\/\//i.test(clean)) { toast('Link inválido.', 'error'); return; }
  try {
    await call('open_external', { url: clean });
  } catch (error) { toast(errText(error), 'error'); }
}

function openMasterModal(remove) {
  const has = Boolean(S.status && S.status.has_master_password);
  const body = (has && !remove ? '<div class="field"><label for="master-current">Senha mestra atual</label><input id="master-current" class="input" type="password" autocomplete="current-password" /></div>' : '') +
    (remove
      ? '<div class="field"><label for="master-current">Senha mestra atual</label><input id="master-current" class="input" type="password" autocomplete="current-password" /></div>' +
        '<div class="callout danger">' + icon('alert') + '<span>Ao remover a senha mestra, a chave passa a ser selada pelo DPAPI deste usuário Windows. Não há como voltar atrás sem criar outra senha.</span></div>'
      : '<div class="field"><label for="master-new">Nova senha mestra</label><input id="master-new" class="input" type="password" minlength="12" autocomplete="new-password" /><span class="field-hint">Mínimo de 12 caracteres. Use uma senha longa e única.</span></div>' +
        '<div class="field"><label for="master-confirm">Confirmar nova senha</label><input id="master-confirm" class="input" type="password" minlength="12" autocomplete="new-password" /></div>');
  const html = formModal(remove ? 'Remover senha mestra' : (has ? 'Trocar senha mestra' : 'Adicionar senha mestra'),
    remove ? 'Confirme a senha atual para desativar a proteção.' : 'A nova senha protege o arquivo local e é pedida ao abrir.', body,
    remove ? 'Remover senha mestra' : 'Salvar senha mestra', remove);
  openModal(html, function (root) {
    root.querySelector('form').addEventListener('submit', async function (event) {
      event.preventDefault();
      const submit = root.querySelector('button[type="submit"]');
      const current = $('#master-current', root) ? $('#master-current', root).value : '';
      const next = $('#master-new', root) ? $('#master-new', root).value : '';
      const confirm = $('#master-confirm', root) ? $('#master-confirm', root).value : '';
      if (!remove) {
        if (next.length < 12) { modalError(root, 'A nova senha precisa de pelo menos 12 caracteres.'); return; }
        if (next !== confirm) { modalError(root, 'As duas senhas novas não coincidem.'); return; }
      }
      if (has && !current) { modalError(root, 'Digite a senha mestra atual.'); return; }
      setBusy(submit, true);
      modalError(root, '');
      try {
        if (remove) await call('remove_master_password', { currentPassword: current });
        else await call('change_master_password_ui', { currentPassword: current, newPassword: next });
        closeModal();
        S.status = await call('vault_status');
        applyStatus(S.status);
        renderSettings();
        toast(remove ? 'Senha mestra removida.' : 'Senha mestra salva.', 'success');
      } catch (error) {
        modalError(root, errText(error));
      } finally { setBusy(submit, false); }
    });
  });
}

async function forgetRemembered() {
  const ok = await confirmDialog('Esquecer senha lembrada', 'A próxima abertura vai pedir a senha mestra. A senha em si não é apagada.', 'Esquecer', true);
  if (!ok) return;
  try {
    await call('forget_remembered_password');
    S.status = await call('vault_status');
    applyStatus(S.status);
    renderSettings();
    toast('Senha lembrada removida deste dispositivo.', 'success');
  } catch (error) { toast(errText(error), 'error'); }
}

function openExport() {
  const body = '<div class="callout">' + icon('info') + '<span>JSON preserva a origem dos dados. CSV é mais simples, mas perde metadados de fonte e data.</span></div>' +
    '<div class="field"><label for="export-format">Formato</label><select id="export-format" class="select"><option value="json">JSON</option><option value="csv">CSV</option></select></div>' +
    '<div class="check"><input id="export-secrets" type="checkbox" /><label for="export-secrets">Incluir usuários e senhas no arquivo</label></div>' +
    '<div id="export-warning" class="hidden"><div class="callout danger">' + icon('alert') + '<span>O arquivo terá credenciais em texto. Guarde só em local confiável, nunca em nuvem pública ou repositório. O KINDRED aplica permissão restrita ao arquivo no Windows.</span></div>' +
    '<div class="check"><input id="export-confirm" type="checkbox" /><label for="export-confirm">Entendo o risco e quero exportar as credenciais</label></div></div>' +
    '<div class="callout">' + icon('shield') + '<span>A exportação padrão inclui o usuário, mas não a senha.</span></div>';
  const html = formModal('Exportar contas', 'Escolha o formato e onde salvar.', body, 'Escolher arquivo e exportar', false);
  openModal(html, function (root) {
    const secrets = $('#export-secrets', root);
    const warning = $('#export-warning', root);
    secrets.addEventListener('change', function () { warning.classList.toggle('hidden', !secrets.checked); });
    root.querySelector('form').addEventListener('submit', async function (event) {
      event.preventDefault();
      const submit = root.querySelector('button[type="submit"]');
      const format = $('#export-format', root).value;
      const include = secrets.checked;
      const confirm = $('#export-confirm', root);
      if (include && (!confirm || !confirm.checked)) { modalError(root, 'Confirme o risco antes de exportar credenciais.'); return; }
      setBusy(submit, true);
      try {
        const path = await call('pick_path', { kind: 'export', format: format });
        if (!path) { setBusy(submit, false); return; }
        await call('export_accounts', { path: path, csv: format === 'csv', includeSecrets: include });
        closeModal();
        toast(include ? 'Exportação com credenciais concluída.' : 'Exportação concluída.', 'success');
      } catch (error) { modalError(root, errText(error)); }
      finally { setBusy(submit, false); }
    });
  });
}

function openImport() {
  const body = '<div class="callout">' + icon('info') + '<span>Contas com o mesmo usuário são atualizadas apenas quando você marca “substituir”.</span></div>' +
    '<div class="field"><label for="import-format">Formato</label><select id="import-format" class="select"><option value="json">JSON</option><option value="csv">CSV</option></select></div>' +
    '<div class="check"><input id="import-replace" type="checkbox" /><label for="import-replace">Substituir os dados das contas já existentes</label></div>' +
    '<div class="callout">' + icon('shield') + '<span>O arquivo é lido localmente. Nada é enviado para a internet.</span></div>';
  const html = formModal('Importar contas', 'Selecione um arquivo exportado pelo KINDRED.', body, 'Escolher arquivo e importar', false);
  openModal(html, function (root) {
    root.querySelector('form').addEventListener('submit', async function (event) {
      event.preventDefault();
      const submit = root.querySelector('button[type="submit"]');
      const format = $('#import-format', root).value;
      const replace = $('#import-replace', root).checked;
      setBusy(submit, true);
      try {
        const path = await call('pick_path', { kind: 'import', format: format });
        if (!path) { setBusy(submit, false); return; }
        const result = await call('import_accounts', { path: path, csv: format === 'csv', replace: replace });
        closeModal();
        toast('Importação: ' + result.added + ' adicionada(s), ' + result.updated + ' atualizada(s), ' + result.skipped + ' ignorada(s).', 'success');
        await loadAccounts();
      } catch (error) { modalError(root, errText(error)); }
      finally { setBusy(submit, false); }
    });
  });
}

/* ---------- timers ---------- */

function stopTimers() {
  Object.keys(S.timers).forEach(function (key) {
    if (S.timers[key]) { window.clearInterval(S.timers[key]); window.clearTimeout(S.timers[key]); S.timers[key] = null; }
  });
}

function startTimers() {
  stopTimers();
  S.timers.lock = window.setInterval(checkAutoLock, 15000);
  S.timers.lcu = window.setInterval(function () {
    if (S.unlocked && document.visibilityState !== 'hidden') refreshLcuStatus({ silent: true });
  }, 10000);
  S.timers.automation = window.setInterval(autoTick, 1200);
  S.timers.accept = window.setInterval(checkAutoAccept, 2500);
  S.timers.dash = window.setInterval(function () {
    if (S.unlocked && S.view === 'dashboard' && Date.now() - S.dashAt > 45000) ensureDashboard();
  }, 15000);
}


/* ---------- lock screen wiring ---------- */

function updateLockChoice() {
  const create = S.lockMode === 'setup';
  const useMaster = create ? Boolean($('#use-master') && $('#use-master').checked) : Boolean(S.status && S.status.has_master_password);
  setHidden($('#master-fields'), !useMaster);
  setHidden($('#lock-confirm-field'), !create || !useMaster);
  setHidden($('#remember-row'), !useMaster);
  const password = $('#lock-password');
  if (password) password.required = useMaster;
  const confirm = $('#lock-confirm');
  if (confirm) confirm.required = create && useMaster;
  setText($('#lock-submit'), create ? (useMaster ? 'Criar com senha' : 'Começar') : 'Abrir KINDRED');
}

function updateLockStrength() {
  const password = $('#lock-password');
  const host = $('#lock-strength');
  if (!password || !host) return;
  const length = password.value.length;
  if (!length) { host.textContent = 'Mínimo de 12 caracteres.'; host.className = 'hint'; return; }
  let score = 0;
  if (length >= 12) score += 1;
  if (length >= 16) score += 1;
  if (/[a-z]/.test(password.value) && /[A-Z]/.test(password.value)) score += 1;
  if (/[0-9]/.test(password.value)) score += 1;
  if (/[^A-Za-z0-9]/.test(password.value)) score += 1;
  host.textContent = score >= 4 ? 'Senha forte.' : score >= 2 ? 'Senha razoável; quanto mais longa, melhor.' : 'Senha fraca. Use pelo menos 12 caracteres.';
  host.className = 'hint ' + (score >= 4 ? 'text-ok' : score >= 2 ? 'text-warn' : 'text-bad');
}

/* ---------- static bindings ---------- */

function bindStatic() {
  if (S.eventsBound) return;
  S.eventsBound = true;

  const lockForm = $('#lock-form');
  on(lockForm, 'submit', lockSubmit);
  on($('#use-master'), 'change', updateLockChoice);
  on($('#lock-password'), 'input', updateLockStrength);
  on($('#toggle-lock-password'), 'click', function () {
    const input = $('#lock-password');
    if (!input) return;
    const show = input.type === 'password';
    input.type = show ? 'text' : 'password';
    this.querySelector('.icon').className = 'icon ' + (show ? 'eye-off' : 'eye');
    this.setAttribute('aria-label', show ? 'Ocultar senha' : 'Mostrar senha');
  });

  on($('#overflow-btn'), 'click', function (event) {
    event.stopPropagation();
    toggleDropdown();
  });
  on($('#menu-lock'), 'click', function () { closeDropdown(); lockApp(); });
  on($('#menu-data'), 'click', function () { closeDropdown(); openDataFolder(); });

  on($('#global-search'), 'input', function () {
    window.clearTimeout(S.searchTimer);
    const value = this.value;
    S.searchTimer = window.setTimeout(function () { S.query = value; applyQuery(); }, 110);
  });

  document.addEventListener('keydown', function (event) {
    const tag = document.activeElement ? document.activeElement.tagName : '';
    if (event.key === '/' && tag !== 'INPUT' && tag !== 'TEXTAREA' && tag !== 'SELECT' && !$('#modal-root').hasChildNodes()) {
      event.preventDefault();
      const search = $('#global-search');
      if (search && !search.disabled) search.focus();
    }
    if (event.key === 'Escape') closeDropdown();
  });

  document.addEventListener('change', function (event) {
    const checkbox = event.target && event.target.closest ? event.target.closest('[data-friend-select]') : null;
    if (checkbox) toggleFriendSelection(checkbox.getAttribute('data-friend-select'), checkbox.checked);
  });

  document.addEventListener('click', function (event) {
    const target = event.target;
    if (!target || !target.closest) return;

    const openUrl = target.closest('[data-open-url]');
    if (openUrl) { openExternal(openUrl.getAttribute('data-open-url')); return; }

    const viewButton = target.closest('[data-view]');
    if (viewButton) {
      event.preventDefault();
      setView(viewButton.getAttribute('data-view'));
      return;
    }

    const friendRemove = target.closest('[data-friend-remove]');
    if (friendRemove) {
      const friend = S.friends.find(function (item) { return item.id === friendRemove.getAttribute('data-friend-remove'); });
      if (friend) removeFriend(friend.id, friend.name);
      return;
    }

    const tokenSlot = target.closest('[data-token-slot]');
    if (tokenSlot) { openTokenPicker(Number(tokenSlot.getAttribute('data-token-slot'))); return; }

    const accountRow = target.closest('[data-account-id]');
    if (accountRow && $('#account-list') && $('#account-list').contains(accountRow)) {
      selectAccount(accountRow.getAttribute('data-account-id'));
      return;
    }

    const action = target.closest('#detail [data-action]');
    if (action && S.detail) {
      const kind = action.getAttribute('data-action');
      if (kind === 'copy') copyAccount(S.detail);
      else if (kind === 'copy-login') copyLogin(S.detail);
      else if (kind === 'login') openLogin(S.detail);
      else if (kind === 'sync') syncSelected(S.detail, false);
      else if (kind === 'edit') openAccountForm('edit', S.detail);
      else if (kind === 'remove') removeAccount(S.detail);
      return;
    }

    const roleButton = target.closest('[data-auto-role]');
    if (roleButton) {
      const kind = roleButton.getAttribute('data-auto-kind');
      if (kind === 'pick') S.autoPickRole = roleButton.getAttribute('data-auto-role');
      else S.autoBanRole = roleButton.getAttribute('data-auto-role');
      renderAutomation();
      return;
    }

    const modeButton = target.closest('[data-pick-mode]');
    if (modeButton) {
      S.auto.pick.mode = modeButton.getAttribute('data-pick-mode') === 'lock' ? 'lock' : 'hover';
      saveAutomationConfig();
      renderAutomation();
      return;
    }

    const up = target.closest('[data-priority-up]');
    const down = target.closest('[data-priority-down]');
    const remove = target.closest('[data-priority-remove]');
    if (up || down || remove) {
      const row = target.closest('[data-priority-kind]');
      if (!row) return;
      const kind = row.getAttribute('data-priority-kind');
      const fallback = row.getAttribute('data-priority-fallback') === '1';
      const id = up ? up.getAttribute('data-priority-up') : (down ? down.getAttribute('data-priority-down') : remove.getAttribute('data-priority-remove'));
      if (up) movePriority(kind, id, -1, fallback);
      else if (down) movePriority(kind, id, 1, fallback);
      else removePriority(kind, id, fallback);
      return;
    }

    if (!target.closest('.menu-wrap')) closeDropdown();
  });

  on($('#dash-refresh'), 'click', function () { refreshDashboard({}); });
  on($('#dash-accept'), 'click', function () { acceptReady(false); });
  on($('#dash-open-league'), 'click', function () { launch('league'); });
  on($('#btn-add'), 'click', function () { openAccountForm('add'); });
  on($('#champ-refresh'), 'click', function () { loadChampions(true); });
  on($('#matches-refresh'), 'click', function () { loadMatches(true); });

  on($('#profile-refresh'), 'click', function () { loadProfile(); loadTitles(true); });
  on($('#pick-icon'), 'click', pickProfileIcon);
  on($('#pick-background'), 'click', pickProfileBackground);
  on($('#pick-banner'), 'click', pickProfileBanner);
  on($('#token-refresh'), 'click', function () { loadProfile(); });
  on($('#token-apply'), 'click', function () { applyTokens(this); });
  on($('#token-level-apply'), 'click', function () { applyChallengeLevel(this); });
  on($('#profile-status-form'), 'submit', applyProfileStatus);

  $$('[data-rank-mode]').forEach(function (button) {
    on(button, 'click', function () {
      S.rankMode = button.getAttribute('data-rank-mode');
      $$('[data-rank-mode]').forEach(function (item) {
        const active = item === button;
        item.classList.toggle('active', active);
        item.setAttribute('aria-pressed', active ? 'true' : 'false');
      });
      const duration = $('#rank-custom-duration-field');
      if (duration) duration.classList.toggle('hidden', S.rankMode !== 'timed');
    });
  });
  ['#rank-custom-tier-input', '#rank-custom-division-input', '#rank-custom-lp-input'].forEach(function (selector) {
    on($(selector), 'input', renderRankPreview);
    on($(selector), 'change', renderRankPreview);
  });
  on($('#rank-custom-apply'), 'click', function () { applyRankVisual(this); });
  on($('#rank-custom-restore'), 'click', restoreRankVisual);
  on($('#profile-title-pick'), 'click', openTitlePicker);

  on($('#friends-refresh'), 'click', function () { loadFriends(true); });
  on($('#friends-remove-all'), 'click', removeAllFriends);
  on($('#friends-clear'), 'click', function () { S.friendsSelected.clear(); renderFriends(); });
  on($('#friends-remove-selected'), 'click', removeSelectedFriends);
  on($('#friends-select-all'), 'change', function () { toggleAllVisibleFriends(this.checked); });

  on($('#update-check'), 'click', function () { checkUpdate(true); });
  on($('#update-download'), 'click', function () { openExternal(this.getAttribute('data-update-url')); });
  on($('#update-release'), 'click', function () { openExternal(this.getAttribute('data-update-url')); });

  on($('#auto-master'), 'change', function () {
    S.auto.master = this.checked;
    saveAutomationConfig();
    renderAutomation();
    if (S.auto.master) { refreshAutoState(false); autoTick(); }
  });
  on($('#pick-enabled'), 'change', function () { S.auto.pick.enabled = this.checked; saveAutomationConfig(); renderAutomation(); });
  on($('#ban-enabled'), 'change', function () { S.auto.ban.enabled = this.checked; saveAutomationConfig(); renderAutomation(); });
  on($('#fill-autofill'), 'change', function () { S.auto.pick.fillAutofill = this.checked; saveAutomationConfig(); });
  on($('#auto-session-pause'), 'click', function () {
    S.autoSessionPaused = !S.autoSessionPaused;
    renderAutoLive(S.autoState);
    toast(S.autoSessionPaused ? 'Automação pausada só nesta seleção.' : 'Automação retomada nesta seleção.', 'success');
  });
  on($('#auto-live-refresh'), 'click', function () { refreshAutoState(true); });
  on($('#auto-run-now'), 'click', function () {
    const button = this;
    setBusy(button, true);
    executeAutoNow().catch(function (error) { toast(errText(error), 'error'); }).finally(function () { setBusy(button, false); });
  });
  on($('#auto-dodge'), 'click', dodgeSelect);
  on($('#auto-restart'), 'click', restartClientUx);
  on($('#auto-accept'), 'change', function () { saveAutoAccept(this.checked); });
  on($('#auto-reset'), 'click', async function () {
    const ok = await confirmDialog('Restaurar padrão', 'As listas de prioridade, o modo de pick e o aceite automático voltam ao padrão. Isso não altera nada no League.', 'Restaurar', true);
    if (!ok) return;
    S.auto = defaultAutomation();
    S.autoPickRole = 'top';
    S.autoBanRole = 'top';
    saveAutomationConfig();
    renderAutomation();
    toast('Configuração restaurada.', 'success');
  });

  on($('#pick-add'), 'click', function () {
    openChampionPicker('Adicionar ao pick', 'Rota: ' + ROLE_LABEL[S.autoPickRole] + '. A ordem define a prioridade.', function (id) {
      addPriority('pick', S.autoPickRole, id, false);
    });
  });
  on($('#pick-fallback-add'), 'click', function () {
    openChampionPicker('Adicionar à reserva', 'Usada quando a rota não tem campeões ou você cai em autofill.', function (id) {
      addPriority('pick', S.autoPickRole, id, true);
    });
  });
  on($('#ban-add'), 'click', function () {
    openChampionPicker('Adicionar ao ban', 'Rota: ' + ROLE_LABEL[S.autoBanRole] + '. O primeiro campeão válido é banido.', function (id) {
      addPriority('ban', S.autoBanRole, id, false);
    });
  });
  on($('#ban-fallback-add'), 'click', function () {
    openChampionPicker('Adicionar à reserva de ban', 'Usada quando a rota não tem ban listado.', function (id) {
      addPriority('ban', S.autoBanRole, id, true);
    });
  });

  on($('#tool-refresh'), 'click', function () { refreshTools(true); });
  on($('#tool-accept'), 'click', function () { acceptReady(false); });
  on($('#launch-riot'), 'click', function () { launch('riot'); });
  on($('#launch-league'), 'click', function () { launch('league'); });
  on($('#logout-riot'), 'click', logoutRiot);
  on($('#tool-open-data'), 'click', openDataFolder);

  on($('#settings-form'), 'submit', saveSettings);
  on($('#change-master'), 'click', function () { openMasterModal(false); });
  on($('#remove-master'), 'click', function () { openMasterModal(true); });
  on($('#forget-remember'), 'click', forgetRemembered);
  on($('#export-btn'), 'click', openExport);
  on($('#import-btn'), 'click', openImport);
  on($('#open-data'), 'click', openDataFolder);
  on($('#lock-now-settings'), 'click', function () { lockApp(); });

  ['pointerdown', 'keydown', 'mousemove', 'wheel'].forEach(function (name) {
    document.addEventListener(name, function () { markActivity(false); }, { passive: true });
  });
  document.addEventListener('visibilitychange', function () {
    if (document.visibilityState === 'visible' && S.unlocked) {
      markActivity(false);
      refreshLcuStatus({ silent: true });
    }
  });
}

function init() {
  bindStatic();
  updateLockChoice();
  window.setInterval(expireRankVisual, 30000);
  boot();
}

if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
else init();
