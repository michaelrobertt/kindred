"use strict";

const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));

const tauri = window.__TAURI__;
const invoke = tauri && tauri.core ? tauri.core.invoke : null;

const S = {
  status: null,
  settings: null,
  accounts: [],
  filtered: [],
  selectedId: null,
  detail: null,
  detailToken: 0,
  view: "accounts",
  search: "",
  lockMode: "unlock",
  timers: { auto: null, lcu: null },
  lcuBusy: false,
  lockBusy: false,
  dashLoading: false,
  championsBusy: false,
  matchesBusy: false,
  lastTouch: 0,
  toastTimer: null,
  modalClose: null,
  keyHandler: null,
  lcu: { riot: false, league: false },
  lcuChecked: null,
  profile: null,
  profileLoading: false,
  profileError: "",
  profileChampions: null,
  profileBanners: null
};

const ROW_HEIGHT = 68;
const STALE_DAYS = 7;

function esc(value) {
  return String(value == null ? "" : value).replace(/[&<>"']/g, function (ch) {
    return { "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;", "'": "&#39;" }[ch];
  });
}

function icon(name) {
  return '<span class="icon ' + name + '" aria-hidden="true"></span>';
}

function fmtDate(value) {
  if (!value) return "—";
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return "—";
  try {
    return new Intl.DateTimeFormat("pt-BR", { dateStyle: "short", timeStyle: "short" }).format(date);
  } catch (_) {
    return date.toLocaleString();
  }
}

function ageLabel(value) {
  if (!value) return "sem data";
  const then = new Date(value).getTime();
  if (Number.isNaN(then)) return "sem data";
  const seconds = Math.max(0, Math.floor((Date.now() - then) / 1000));
  if (seconds < 60) return "há " + seconds + "s";
  if (seconds < 3600) return "há " + Math.floor(seconds / 60) + "min";
  if (seconds < 86400) return "há " + Math.floor(seconds / 3600) + "h";
  return "há " + Math.floor(seconds / 86400) + "d";
}

function isStale(value) {
  if (!value) return true;
  const then = new Date(value).getTime();
  if (Number.isNaN(then)) return true;
  return Date.now() - then > STALE_DAYS * 86400000;
}

function sourceLabel(source) {
  return { lcu: "LCU local", manual: "manual", import: "importação", unknown: "desconhecido" }[source] || "desconhecido";
}

function confidenceLabel(value) {
  return { high: "confiança alta", medium: "confiança média", low: "confiança baixa", unknown: "confiança desconhecida" }[value] || "confiança desconhecida";
}

function provLine(prov) {
  if (!prov) return '<div class="prov">desconhecido · sem fonte registrada</div>';
  const stale = isStale(prov.captured_at);
  const cls = stale ? "prov stale" : "prov";
  const staleText = stale ? " · desatualizado" : "";
  const text = sourceLabel(prov.source) + " · " + ageLabel(prov.captured_at) + staleText;
  return '<div class="' + cls + '" title="' + esc(fmtDate(prov.captured_at)) + '">' + esc(text) + '</div>';
}

function rankShort(rank) {
  if (!rank || !rank.tier || rank.tier === "NA") return "Sem elo";
  const division = rank.division && rank.division !== "NA" ? " " + rank.division : "";
  return rank.tier + division;
}

function rankLong(rank) {
  if (!rank || !rank.tier || rank.tier === "NA") return "Sem classificação";
  const division = rank.division && rank.division !== "NA" ? " " + rank.division : "";
  const provisional = rank.provisional ? " (provisório)" : "";
  return rank.tier + division + " · " + rank.lp + " LP" + provisional;
}

function initials(label) {
  const clean = String(label || "?").trim();
  const parts = clean.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) return (parts[0][0] + parts[1][0]).toUpperCase();
  return clean.slice(0, 2).toUpperCase() || "?";
}

function plural(count, one, many) {
  return count === 1 ? one : many;
}

function setText(element, value) {
  if (element) element.textContent = value == null ? "" : String(value);
}

function toast(message, kind) {
  const container = $("#toasts");
  if (!container) return;
  const node = document.createElement("div");
  node.className = "toast " + (kind || "");
  const symbol = kind === "error" || kind === "warn" ? "alert" : "check";
  node.innerHTML = icon(symbol) + "<div></div>";
  node.lastElementChild.textContent = message;
  container.appendChild(node);
  window.setTimeout(function () { node.remove(); }, 5600);
}

function call(name, args) {
  return invoke(name, args || {}).catch(function (error) {
    const message = error && error.message ? error.message : String(error);
    throw new Error(message.replace(/^Error:\s*/, ""));
  });
}

function setBusy(button, busy) {
  if (!button) return;
  button.classList.toggle("busy", Boolean(busy));
  button.disabled = Boolean(busy);
}

function formModal(title, description, body, submitLabel, danger) {
  return '<div class="modal"><div class="modal-head">' + icon(danger ? "alert" : "edit") +
    '<div><h3>' + esc(title) + '</h3><p>' + esc(description) + '</p></div></div>' +
    '<form><div class="modal-body">' + body + '<div class="modal-error error-text" role="alert"></div></div>' +
    '<div class="modal-foot"><button type="button" class="btn" data-cancel>Cancelar</button>' +
    '<button type="submit" class="btn ' + (danger ? "danger" : "primary") + '">' + esc(submitLabel) + '</button></div></form></div>';
}

function openModal(html, setup, onClose) {
  closeModal();
  const root = $("#modal-root");
  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  backdrop.innerHTML = html;
  root.appendChild(backdrop);
  backdrop.addEventListener("mousedown", function (event) {
    if (event.target === backdrop) closeModal();
  });
  S.modalClose = onClose || null;
  S.keyHandler = function (event) {
    if (event.key === "Escape") {
      event.preventDefault();
      closeModal();
    }
  };
  document.addEventListener("keydown", S.keyHandler);
  const target = backdrop.querySelector("[data-autofocus]") || backdrop.querySelector("input, select, textarea, button");
  window.setTimeout(function () { if (target) target.focus(); }, 30);
  if (setup) setup(backdrop);
  return backdrop;
}

function closeModal() {
  const root = $("#modal-root");
  const callback = S.modalClose;
  S.modalClose = null;
  if (S.keyHandler) {
    document.removeEventListener("keydown", S.keyHandler);
    S.keyHandler = null;
  }
  if (root) root.innerHTML = "";
  if (callback) callback();
}

function modalError(root, message) {
  const node = root.querySelector(".modal-error");
  if (node) node.textContent = message || "";
}

function confirmDialog(title, message, confirmLabel, danger) {
  return new Promise(function (resolve) {
    let done = false;
    function finish(value) {
      if (done) return;
      done = true;
      resolve(value);
    }
    const html = '<div class="modal"><div class="modal-head">' + icon(danger ? "alert" : "info") +
      '<div><h3>' + esc(title) + '</h3><p>' + esc(message) + '</p></div></div>' +
      '<div class="modal-foot"><button type="button" class="btn" data-cancel>Cancelar</button>' +
      '<button type="button" class="btn ' + (danger ? "danger" : "primary") + '" data-confirm>' + esc(confirmLabel) + '</button></div></div></div>';
    openModal(html, function (root) {
      root.querySelector("[data-cancel]").addEventListener("click", function () { finish(false); closeModal(); });
      root.querySelector("[data-confirm]").addEventListener("click", function () { finish(true); closeModal(); });
    }, function () { finish(false); });
  });
}

function showFatal(message) {
  const boot = $("#boot");
  if (!boot) return;
  boot.innerHTML = '<div class="boot-mark">' + icon("alert") + '</div><div style="max-width:440px;text-align:center"><b>Não foi possível iniciar</b><p class="hint">' + esc(message) + '</p></div>';
}

function showLock(mode, status, notice) {
  S.lockMode = mode;
  if (status) S.status = status;
  $("#boot").classList.add("hidden");
  $("#shell").classList.add("hidden");
  $("#lock").classList.remove("hidden");
  const setup = mode === "setup";
  const toggle = $("#use-master");
  if (toggle) toggle.checked = false;
  setText($("#lock-title"), setup ? "Criar seu espaço" : "Abrir seu espaço");
  setText($("#lock-subtitle"), setup ? "Duas vozes. Uma história." : "Sessão local · só neste PC");
  setText($("#lock-desc"), notice || (setup
    ? "Suas contas, suas marcas e seus rastros em um só lugar. A senha mestra é opcional."
    : (hasMasterPassword() ? "Digite a senha mestra para continuar." : "Este arquivo não usa senha mestra. A chave é selada pelo DPAPI do Windows.")));
  setText($("#lock-version"), "v" + ((S.status && S.status.version) || "0.2.0"));
  setText($("#lock-seal"), setup ? "Senha mestra opcional · DPAPI" : (hasMasterPassword() ? "Argon2id + XChaCha20-Poly1305" : "Chave selada pelo Windows"));
  setText($("#lock-error"), "");
  $("#lock-password").value = "";
  $("#lock-confirm").value = "";
  syncLockFields();
  window.setTimeout(function () {
    if (setup && $("#use-master")) $("#use-master").focus();
    else if (hasMasterPassword()) $("#lock-password").focus();
    else $("#lock-submit").focus();
  }, 60);
}

function enterApp(status) {
  S.status = status;
  S.settings = status.settings || S.settings;
  $("#boot").classList.add("hidden");
  $("#lock").classList.add("hidden");
  $("#shell").classList.remove("hidden");
  setText($("#app-version"), status.version || "0.2.0");
  setText($("#vault-path"), status.path || "—");
  $("#vault-path").title = status.path || "";
  renderChrome();
  setView("dashboard");
  loadAccounts();
  startTimers();
  markActivity(true);
  pollLcu();
}

async function boot() {
  if (!invoke) {
    showFatal("Esta interface precisa ser executada dentro do aplicativo Fable & Fang. Nenhum dado de demonstração foi carregado.");
    return;
  }
  try {
    const status = await call("vault_status");
    if (status.unlocked) {
      enterApp(status);
      return;
    }
    if (status.exists && !status.has_master_password) {
      try {
        const opened = await call("unlock_vault", { master: null });
        enterApp(opened);
        return;
      } catch (_) {
        // Se o desbloqueio sem senha falhar, a tela explica o estado.
      }
    }
    showLock(status.exists ? "unlock" : "setup", status);
  } catch (error) {
    showFatal(error.message);
  }
}

async function lockApp(notice) {
  if (S.lockBusy) return;
  S.lockBusy = true;
  stopTimers();
  closeModal();
  try {
    const status = await call("lock_vault");
    resetSensitiveView();
    S.dash = null;
    S.champions = [];
    S.matches = [];
    showLock("unlock", status, notice || (hasMasterPassword() ? "Sessão encerrada. Digite a senha mestra para continuar." : "Sessão encerrada. Abra o Fable & Fang para continuar."));
  } catch (error) {
    resetSensitiveView();
    showLock("unlock", S.status, notice || "Sessão encerrada nesta interface.");
    toast(error.message, "error");
  } finally {
    S.lockBusy = false;
  }
}

function resetSensitiveView() {
  S.accounts = [];
  S.filtered = [];
  S.selectedId = null;
  S.detail = null;
  S.search = "";
  S.lcu = { riot: false, league: false };
  const search = $("#search");
  if (search) search.value = "";
  const rows = $("#list-rows");
  if (rows) rows.innerHTML = "";
  const detail = $("#detail");
  if (detail) detail.innerHTML = "";
  const toasts = $("#toasts");
  if (toasts) toasts.innerHTML = "";
}

function renderChrome() {
  const count = S.accounts.length;
  setText($("#nav-count"), String(count));
  setText($("#nav-champs"), String((S.champions || []).length));
  setText($("#accounts-sub"), count === 0 ? "Nenhuma conta na matilha ainda." : count + " " + plural(count, "conta", "contas") + " na sua matilha.");
  const crumbs = { dashboard: "Espelho", champions: "Marcas", matches: "Rastros", accounts: "Matilha", tools: "Ritual", settings: "Ajustes" };
  setText($("#crumb"), crumbs[S.view] || "Espelho");
  const pill = $("#vault-pill");
  if (pill) {
    pill.innerHTML = icon(hasMasterPassword() ? "lock" : "unlock") + (hasMasterPassword() ? "Arquivo protegido" : "Chave do Windows");
    pill.title = hasMasterPassword() ? "Senha mestra ativa" : "Chave selada pelo DPAPI do Windows";
  }
  const live = S.dash && S.dash.summoner;
  if (live) {
    setText($("#side-name"), live.name);
    setText($("#side-level"), "Nível " + live.level + " · " + phaseLabel(S.dash.phase));
    setText($("#side-avatar"), initials(live.name));
  } else {
    const account = dashboardAccount();
    setText($("#side-name"), account ? account.label : "Fable & Fang");
    setText($("#side-level"), account ? (account.riot_id || "Conta na matilha") : "companheiro local");
    setText($("#side-avatar"), initials(account ? account.label : "FF"));
  }
  $$(".nav-btn").forEach(function (button) {
    button.classList.toggle("active", button.getAttribute("data-view") === S.view);
  });
  renderLcu();
}

function renderLcu() {
  const riot = $("#lcu-riot");
  const league = $("#lcu-league");
  if (riot) {
    riot.className = "pill " + (S.lcu.riot ? "on" : "off");
    riot.innerHTML = '<span class="dot"></span>' + (S.lcu.riot ? "Riot aberto" : "Riot fechado");
  }
  if (league) {
    league.className = "pill " + (S.lcu.league ? "on" : "off");
    league.innerHTML = '<span class="dot"></span>' + (S.lcu.league ? "Cliente aberto" : "Cliente fechado");
  }
  setText($("#lcu-checked"), S.lcuChecked
    ? "LCU " + ageLabel(S.lcuChecked)
    : (S.lcuBusy || S.dashLoading ? "LCU consultando…" : "LCU não consultada"));
}

function setView(view) {
  const allowed = ["dashboard", "champions", "matches", "accounts", "tools", "settings"];
  S.view = allowed.indexOf(view) >= 0 ? view : "dashboard";
  allowed.forEach(function (name) {
    const node = $("#view-" + name);
    if (node) node.classList.toggle("hidden", name !== S.view);
  });
  renderChrome();
  const page = $("#view-" + S.view + " .page") || $("#view-" + S.view);
  if (page) page.scrollTop = 0;
  if (S.view === "dashboard") refreshDashboard(false);
  if (S.view === "champions") loadChampions();
  if (S.view === "matches") loadMatches();
  if (S.view === "accounts") renderList();
  if (S.view === "settings") renderSettings();
  if (S.view === "tools") { syncToolState(); loadProfilePreview(false); }
}

async function loadAccounts() {
  try {
    const accounts = await call("list_accounts");
    S.accounts = accounts || [];
    const stillThere = S.selectedId && S.accounts.some(function (a) { return a.id === S.selectedId; });
    if (!stillThere) {
      S.selectedId = S.accounts.length ? S.accounts[0].id : null;
    }
    renderChrome();
    renderList();
    if (S.selectedId) loadDetail(S.selectedId);
    else renderDetailEmpty();
  } catch (error) {
    if (String(error.message).toLowerCase().indexOf("bloqueado") >= 0) { lockApp(); return; }
    toast(error.message, "error");
    renderDetailEmpty("Não foi possível carregar as contas.");
  }
}

function filteredAccounts() {
  const needle = S.search.trim().toLowerCase();
  if (!needle) return S.accounts;
  return S.accounts.filter(function (account) {
    const haystack = [account.label, account.masked_email, account.riot_id, (account.tags || []).join(" ")].join(" ").toLowerCase();
    return haystack.indexOf(needle) >= 0;
  });
}

function renderList() {
  const list = $("#account-list");
  const rows = $("#list-rows");
  if (!list || !rows) return;
  S.filtered = filteredAccounts();
  setText($("#list-count"), String(S.filtered.length));
  if (!S.filtered.length) {
    rows.style.height = "auto";
    rows.innerHTML = S.accounts.length
      ? '<div class="list-empty">' + icon("search") + "<b>Nenhuma conta encontrada</b><div>Revise a busca ou limpe o filtro.</div></div>"
      : '<div class="list-empty">' + icon("accounts") + "<b>Sua matilha está vazia</b><div>Adicione a primeira conta para começar.</div></div>";
    return;
  }
  rows.style.height = (S.filtered.length * ROW_HEIGHT) + "px";
  const scrollTop = list.scrollTop;
  const viewport = list.clientHeight || 600;
  const start = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - 4);
  const end = Math.min(S.filtered.length, Math.ceil((scrollTop + viewport) / ROW_HEIGHT) + 4);
  let html = "";
  for (let index = start; index < end; index += 1) {
    const account = S.filtered[index];
    const selected = account.id === S.selectedId;
    const secondary = account.riot_id || account.masked_email;
    const level = account.level == null ? "sem nível" : "Nv. " + account.level;
    html += '<button type="button" role="option" aria-selected="' + (selected ? "true" : "false") + '" class="account-row' + (selected ? " selected" : "") + '" data-id="' + esc(account.id) + '" title="' + esc(account.label) + '" style="top:' + (index * ROW_HEIGHT) + 'px">' +
      '<span class="avatar">' + esc(initials(account.label)) + "</span>" +
      '<span class="row-main"><b>' + esc(account.label) + "</b><span>" + esc(secondary) + "</span></span>" +
      '<span class="row-side"><b>' + esc(rankShort(account.solo)) + "</b><span>" + esc(level) + "</span></span>" +
      "</button>";
  }
  rows.innerHTML = html;
}

function selectAccount(id) {
  if (!id) return;
  S.selectedId = id;
  renderList();
  loadDetail(id);
}

function renderDetailEmpty(message) {
  const detail = $("#detail");
  if (!detail) return;
  detail.innerHTML = '<div class="detail-empty"><img src="assets/branding/riftvault-icon.svg" alt="" />' +
    "<h3>" + (S.accounts.length ? "Selecione uma conta" : "Comece pela sua matilha") + "</h3>" +
    "<p>" + esc(message || "Os detalhes, a proveniência de cada campo e as ações de login aparecem aqui.") + "</p>" +
    (S.accounts.length ? "" : '<button type="button" class="btn primary" data-action="add">' + icon("plus") + "Adicionar conta</button>") +
    "</div>";
}

function detailError(message) {
  const detail = $("#detail");
  if (!detail) return;
  detail.innerHTML = '<div class="detail-empty">' + icon("alert") + "<h3>Não foi possível abrir a conta</h3><p>" + esc(message) + "</p>" +
    '<button type="button" class="btn" data-action="retry-detail">' + icon("refresh") + "Tentar novamente</button></div>";
}

async function loadDetail(id) {
  const detail = $("#detail");
  if (!detail) return;
  const token = ++S.detailToken;
  detail.innerHTML = '<div class="detail-empty"><div class="spinner"></div><p>Carregando detalhes…</p></div>';
  try {
    const account = await call("account_detail", { accountId: id });
    if (token !== S.detailToken || S.selectedId !== id) return;
    S.detail = account;
    detail.innerHTML = detailHtml(account);
  } catch (error) {
    if (token !== S.detailToken || S.selectedId !== id) return;
    detailError(error.message);
  }
}

function metaCard(label, value, prov) {
  return '<div class="meta-card"><div class="k">' + esc(label) + '</div><div class="v">' + esc(value || "desconhecido") + "</div>" + provLine(prov) + "</div>";
}

function rankCard(label, rank, prov) {
  let body;
  if (!rank || !rank.tier || rank.tier === "NA") {
    body = '<div class="v">desconhecido</div>';
  } else {
    body = '<div class="rank-card"><div class="rank-line"><b>' + esc(rankLong(rank)) + "</b></div>" +
      '<div class="wl">' + esc(String(rank.wins)) + "V / " + esc(String(rank.losses)) + "D · fila " + esc(rank.queue) + "</div></div>";
  }
  return '<div class="meta-card"><div class="k">' + icon("trophy") + esc(label) + "</div>" + body + provLine(prov) + "</div>";
}

function detailHtml(account) {
  const tags = (account.tags || []).map(function (tag) { return '<span class="tag">' + esc(tag) + "</span>"; }).join("");
  const identity = account.identity_bound
    ? '<span class="identity bound">' + icon("shield") + "identidade vinculada</span>"
    : '<span class="identity">identidade não vinculada</span>';
  const riot = account.riot_id
    ? '<span>' + esc(account.riot_id.value) + "</span>"
    : '<span>Riot ID não vinculado</span>';
  let html = '<div class="detail-head"><span class="avatar lg">' + esc(initials(account.label)) + "</span>" +
    '<div class="detail-title"><h2>' + esc(account.label) + "</h2>" +
    '<div class="riot">' + riot + identity + "</div>" +
    '<div class="tags">' + tags + "</div></div>" +
    '<div class="detail-actions">' +
      '<button type="button" class="btn small" data-action="copy" title="Copiar senha para o clipboard">' + icon("copy") + "Senha</button>" +
      '<button type="button" class="btn small" data-action="sync" title="Ler dados da LCU local">' + icon("sync") + "Sincronizar</button>" +
      '<button type="button" class="btn small primary" data-action="login" title="Abrir o Riot Client e autenticar">' + icon("login") + "Entrar</button>" +
      '<button type="button" class="btn small ghost" data-action="edit" title="Editar dados da conta">' + icon("edit") + "Editar</button>" +
      '<button type="button" class="btn small ghost" data-action="remove" title="Remover conta da matilha">' + icon("trash") + "Remover</button>" +
    "</div></div>";
  html += '<div class="detail-body">' +
    '<section><div class="section-label">Identidade</div><div class="meta-grid">' +
      '<div class="meta-card"><div class="k">' + icon("user") + 'Email</div><div class="v" title="' + esc(account.email) + '">' + esc(account.email) + '</div><div class="prov">cadastro local</div></div>' +
      metaCard("Servidor", account.server ? account.server.value : "desconhecido", account.server) +
      metaCard("Nível", account.level == null ? "desconhecido" : String(account.level.value), account.level) +
      metaCard("Riot ID", account.riot_id ? account.riot_id.value : "não vinculado", account.riot_id) +
    "</div></section>" +
    '<section><div class="section-label">Classificação</div><div class="meta-grid">' +
      rankCard("Solo/Duo", account.solo ? account.solo.value : null, account.solo) +
      rankCard("Flex", account.flex ? account.flex.value : null, account.flex) +
    "</div></section>" +
    '<section><div class="section-label">Notas</div><div class="notes' + (account.notes ? "" : " empty") + '">' + esc(account.notes || "Sem notas.") + "</div></section>" +
    '<div class="detail-foot">' +
      "<span>Cadastrada " + esc(fmtDate(account.created_at)) + "</span>" +
      "<span>Atualizada " + esc(fmtDate(account.updated_at)) + "</span>" +
      "<span>Último login " + (account.last_login_at ? esc(fmtDate(account.last_login_at)) : "não registrado") + "</span>" +
      "<span>Último sync " + (account.last_sync_at ? esc(fmtDate(account.last_sync_at)) : "nunca") + "</span>" +
    "</div></div>";
  return html;
}

function openAccountForm(mode, account) {
  const editing = mode === "edit";
  const data = account || {};
  const server = data.server ? data.server.value : "";
  const tags = (data.tags || []).join(", ");
  const body = '<div class="form-grid">' +
    '<div class="field full"><label for="account-label">Rótulo</label><input id="account-label" class="input" data-autofocus maxlength="80" placeholder="Ex.: Conta principal" value="' + esc(data.label || "") + '" /></div>' +
    '<div class="field full"><label for="account-email">Email da conta Riot</label><input id="account-email" class="input" type="email" autocomplete="off" spellcheck="false" required placeholder="voce@exemplo.com" value="' + esc(data.email || "") + '" /></div>' +
    '<div class="field full"><label for="account-password">' + (editing ? "Nova senha (opcional)" : "Senha da conta") + '</label><input id="account-password" class="input" type="password" autocomplete="new-password" spellcheck="false" ' + (editing ? "" : "required") + ' placeholder="' + (editing ? "Deixe em branco para manter a atual" : "Senha usada no login") + '" /></div>' +
    '<div class="field"><label for="account-server">Servidor</label><input id="account-server" class="input" maxlength="8" placeholder="BR, NA, EUW…" value="' + esc(server) + '" /><div class="hint">Opcional. Alterar marca o campo como manual.</div></div>' +
    '<div class="field"><label for="account-tags">Tags</label><input id="account-tags" class="input" maxlength="200" placeholder="smurf, principal" value="' + esc(tags) + '" /><div class="hint">Separe por vírgula.</div></div>' +
    '<div class="field full"><label for="account-notes">Notas</label><textarea id="account-notes" class="textarea" maxlength="4000" placeholder="Anotações privadas sobre esta conta">' + esc(data.notes || "") + '</textarea></div>' +
    '</div>' +
    '<div class="callout">' + icon("shield") + '<span>A senha é enviada diretamente ao backend Rust e gravada cifrada. Ela nunca é exibida na lista nem volta para esta interface.</span></div>';
  const html = formModal(editing ? "Editar conta" : "Adicionar conta", editing ? "Atualize os dados desta conta." : "Cadastre uma conta na sua matilha local.", body, editing ? "Salvar alterações" : "Adicionar à matilha", false);
  openModal(html, function (root) {
    const form = root.querySelector("form");
    form.addEventListener("submit", async function (event) {
      event.preventDefault();
      const submit = root.querySelector("button[type=submit]");
      const label = $("#account-label", root).value.trim();
      const email = $("#account-email", root).value.trim();
      const password = $("#account-password", root).value;
      const serverValue = $("#account-server", root).value.trim();
      const tagList = $("#account-tags", root).value.split(",").map(function (tag) { return tag.trim(); }).filter(Boolean);
      const notes = $("#account-notes", root).value.trim();
      if (editing && !label) { modalError(root, "O rótulo não pode ficar vazio."); return; }
      if (!email || email.indexOf("@") < 0) { modalError(root, "Informe um email válido."); return; }
      if (!editing && !password) { modalError(root, "Informe a senha da conta."); return; }
      modalError(root, "");
      setBusy(submit, true);
      try {
        if (editing) {
          await call("update_account", {
            accountId: data.id,
            label: label,
            email: email,
            server: serverValue,
            notes: notes,
            tags: tagList
          });
          if (password) {
            await call("set_account_password", { accountId: data.id, password: password });
          }
          closeModal();
          toast("Conta atualizada.", "success");
          await loadAccounts();
          if (S.selectedId) loadDetail(S.selectedId);
        } else {
          const id = await call("add_account", {
            label: label || email.split("@")[0],
            email: email,
            password: password
          });
          closeModal();
          toast("Conta adicionada à matilha.", "success");
          S.selectedId = id;
          await loadAccounts();
          selectAccount(id);
        }
      } catch (error) {
        modalError(root, error.message);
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
  const body = '<div class="callout warn">' + icon("alert") + '<span>O RSO é experimental e não tem taxa de sucesso medida. O login por UI age apenas no cliente local.</span></div>' +
    '<div class="field"><label for="login-backend">Backend</label><select id="login-backend" class="select">' +
      '<option value="auto">Automático</option><option value="ui">UI (digitação no cliente)</option><option value="rso">RSO (experimental)</option></select>' +
      '<div class="hint">O modo automático tenta o fluxo de interface e usa o RSO como alternativa quando disponível.</div></div>' +
    '<div class="check"><input id="login-dry-run" type="checkbox" /><label for="login-dry-run">Simulação: valida o fluxo sem autenticar de verdade</label></div>' +
    '<div class="check"><input id="login-fallback" type="checkbox" ' + (fallbackDefault ? "checked" : "") + ' /><label for="login-fallback">Permitir fallback por clipboard se a digitação falhar</label></div>' +
    (requireConfirm ? '<div class="check"><input id="login-confirm" type="checkbox" /><label for="login-confirm">Confirmo que quero iniciar o login desta conta agora</label></div>' : "") +
    '<div class="callout">' + icon("info") + '<span>O Riot Client precisa estar instalado. O Fable & Fang não envia suas credenciais para nenhum servidor próprio.</span></div>';
  const html = formModal("Entrar com " + account.label, "Abrir o cliente e autenticar esta conta.", body, "Iniciar login", false);
  openModal(html, function (root) {
    const form = root.querySelector("form");
    form.addEventListener("submit", async function (event) {
      event.preventDefault();
      const submit = root.querySelector("button[type=submit]");
      const backend = $("#login-backend", root).value;
      const dryRun = $("#login-dry-run", root).checked;
      const fallback = $("#login-fallback", root).checked;
      const confirm = $("#login-confirm", root);
      if (requireConfirm && confirm && !confirm.checked) {
        modalError(root, "Marque a confirmação para iniciar o login.");
        return;
      }
      modalError(root, "");
      setBusy(submit, true);
      try {
        const report = await call("login_account", {
          accountId: account.id,
          backend: backend,
          dryRun: dryRun,
          allowClipboardFallback: fallback
        });
        closeModal();
        showLoginResult(report);
        if (!report.dry_run) {
          await loadAccounts();
          if (S.selectedId) loadDetail(S.selectedId);
        }
      } catch (error) {
        modalError(root, error.message);
      } finally {
        setBusy(submit, false);
      }
    });
  });
}

function showLoginResult(report) {
  const ok = Boolean(report.authenticated);
  const kind = ok ? "" : "warn";
  const title = report.dry_run ? "Simulação concluída" : ok ? "Login concluído" : "Login precisa de atenção";
  const body = '<div class="callout ' + kind + '">' + icon(ok ? "check" : "alert") + "<span>" + esc(report.note || (ok ? "O cliente foi autenticado." : "A automação não confirmou a autenticação.")) + "</span></div>" +
    '<div class="meta-grid"><div class="meta-card"><div class="k">Backend</div><div class="v">' + esc(report.backend) + '</div></div>' +
    '<div class="meta-card"><div class="k">Interação manual</div><div class="v">' + (report.needs_interaction ? "necessária" : "não necessária") + '</div></div></div>';
  const html = '<div class="modal"><div class="modal-head">' + icon(ok ? "check" : "alert") + '<div><h3>' + esc(title) + '</h3><p>Relatório desta tentativa</p></div></div><div class="modal-body">' + body + '</div><div class="modal-foot"><button type="button" class="btn primary" data-cancel>Fechar</button></div></div>';
  openModal(html);
}

async function syncSelected(account, bind) {
  if (!account) return;
  try {
    const report = await call("sync_account", { accountId: account.id, bind: Boolean(bind) });
    const fields = [];
    if (report.riot_id) fields.push("Riot ID");
    if (report.server) fields.push("servidor");
    if (report.level) fields.push("nível");
    if (report.solo) fields.push("elo solo");
    if (report.flex) fields.push("elo flex");
    if (report.identity_bound) fields.push("identidade vinculada");
    toast(fields.length ? "Sincronizado: " + fields.join(", ") + "." : "LCU respondeu, mas não retornou campos novos.", "success");
    await loadAccounts();
    if (S.selectedId) loadDetail(S.selectedId);
  } catch (error) {
    const message = error.message || "";
    if (!bind && message.toLowerCase().indexOf("confirma") >= 0) {
      const proceed = await confirmDialog("Vincular identidade", "A LCU ainda não tem uma identidade vinculada a esta conta. Confirmar o vínculo com a conta atualmente logada no cliente?", "Vincular e sincronizar", false);
      if (proceed) await syncSelected(account, true);
      return;
    }
    toast(message, "error");
  }
}

function renderSettings() {
  if (!S.settings) return;
  $("#set-auto-lock").value = String(S.settings.auto_lock_minutes);
  $("#set-clipboard").value = String(S.settings.clipboard_clear_seconds);
  $("#set-lcu-poll").value = String(S.settings.lcu_poll_seconds);
  $("#set-confirm-login").checked = Boolean(S.settings.confirm_before_login);
  $("#set-clipboard-fallback").checked = Boolean(S.settings.allow_clipboard_fallback);
  $("#set-auto-accept").checked = Boolean(S.settings.auto_accept_ready_check);
  const has = hasMasterPassword();
  setText($("#master-desc"), has
    ? "O arquivo usa senha mestra e a pede a cada abertura."
    : "O arquivo está sem senha mestra, protegido pelo DPAPI deste usuário Windows. Você pode adicionar uma quando quiser.");
  setText($("#change-master"), has ? "Trocar senha mestra" : "Adicionar senha mestra");
  $("#remove-master").classList.toggle("hidden", !has);
  const remembered = Boolean(S.status && S.status.remember_device);
  setText($("#remember-desc"), has
    ? (remembered
      ? "A senha mestra está lembrada neste dispositivo, selada pelo DPAPI do Windows. Qualquer pessoa com acesso à sua conta do Windows pode abrir o arquivo."
      : "A senha mestra não está lembrada neste dispositivo.")
    : "Arquivos sem senha mestra abrem direto; a chave é selada pelo DPAPI deste usuário Windows.");
  $("#forget-remember").classList.toggle("hidden", !has || !remembered);
  syncToolState();
}

function openExport() {
  const body = '<div class="callout">' + icon("info") + '<span>JSON preserva a proveniência dos campos. CSV é mais simples, mas perde metadados de fonte e data.</span></div>' +
    '<div class="field"><label for="export-format">Formato</label><select id="export-format" class="select"><option value="json">JSON</option><option value="csv">CSV</option></select></div>' +
    '<div class="check"><input id="export-secrets" type="checkbox" /><label for="export-secrets">Incluir emails e senhas no arquivo exportado</label></div>' +
    '<div id="export-warning" class="hidden"><div class="callout danger">' + icon("alert") + '<span>O arquivo conterá credenciais em texto. Grave apenas em um local confiável, nunca em nuvem pública ou repositório. O Fable & Fang aplica permissão restrita ao arquivo no Windows.</span></div>' +
    '<div class="check"><input id="export-confirm" type="checkbox" /><label for="export-confirm">Entendo o risco e quero exportar as credenciais</label></div></div>' +
    '<div class="callout">' + icon("shield") + '<span>A exportação padrão inclui o email da conta, mas não a senha. Sem o checkbox de credenciais, o arquivo ainda contém dados pessoais.</span></div>';
  const html = formModal("Exportar contas", "Escolha o formato e onde salvar.", body, "Escolher arquivo e exportar", false);
  openModal(html, function (root) {
    const secrets = $("#export-secrets", root);
    const warning = $("#export-warning", root);
    secrets.addEventListener("change", function () { warning.classList.toggle("hidden", !secrets.checked); });
    root.querySelector("form").addEventListener("submit", async function (event) {
      event.preventDefault();
      const submit = root.querySelector("button[type=submit]");
      const format = $("#export-format", root).value;
      const include = secrets.checked;
      const confirm = $("#export-confirm", root);
      if (include && (!confirm || !confirm.checked)) {
        modalError(root, "Confirme o risco antes de exportar credenciais.");
        return;
      }
      modalError(root, "");
      setBusy(submit, true);
      try {
        const path = await call("pick_path", { kind: "export", format: format });
        if (!path) { setBusy(submit, false); return; }
        await call("export_accounts", { path: path, csv: format === "csv", includeSecrets: include });
        closeModal();
        toast(include ? "Exportação com credenciais concluída." : "Exportação concluída.", "success");
      } catch (error) {
        modalError(root, error.message);
      } finally {
        setBusy(submit, false);
      }
    });
  });
}

function openImport() {
  const body = '<div class="callout">' + icon("info") + '<span>Contas com o mesmo email atualizam o cadastro existente quando você marca “substituir”. Sem marcar, os dados existentes são preservados.</span></div>' +
    '<div class="field"><label for="import-format">Formato</label><select id="import-format" class="select"><option value="json">JSON</option><option value="csv">CSV</option></select></div>' +
    '<div class="check"><input id="import-replace" type="checkbox" /><label for="import-replace">Substituir os dados das contas já existentes</label></div>' +
    '<div class="callout">' + icon("shield") + '<span>O arquivo é lido localmente. Nada é enviado para a internet.</span></div>';
  const html = formModal("Importar contas", "Selecione um arquivo exportado pelo Fable & Fang.", body, "Escolher arquivo e importar", false);
  openModal(html, function (root) {
    root.querySelector("form").addEventListener("submit", async function (event) {
      event.preventDefault();
      const submit = root.querySelector("button[type=submit]");
      const format = $("#import-format", root).value;
      const replace = $("#import-replace", root).checked;
      modalError(root, "");
      setBusy(submit, true);
      try {
        const path = await call("pick_path", { kind: "import", format: format });
        if (!path) { setBusy(submit, false); return; }
        const result = await call("import_accounts", { path: path, csv: format === "csv", replace: replace });
        closeModal();
        toast("Importação: " + result.added + " adicionada(s), " + result.updated + " atualizada(s), " + result.skipped + " ignorada(s).", "success");
        await loadAccounts();
      } catch (error) {
        modalError(root, error.message);
      } finally {
        setBusy(submit, false);
      }
    });
  });
}

function openMasterPassword() {
  const has = hasMasterPassword();
  const body = '<div class="callout warn">' + icon("alert") + '<span>' + (has ? "A troca re-cifra o arquivo inteiro. Um backup do arquivo anterior é mantido se algo falhar." : "Adicionar uma senha re-cifra o arquivo e passa a exigi-la na próxima abertura.") + '</span></div>' +
    (has ? '<div class="field"><label for="master-current">Senha mestra atual</label><input id="master-current" class="input" type="password" autocomplete="current-password" required /></div>' : "") +
    '<div class="field"><label for="master-new">Nova senha mestra</label><input id="master-new" class="input" type="password" autocomplete="new-password" required /><div class="hint">Mínimo de 12 caracteres.</div></div>' +
    '<div class="field"><label for="master-confirm">Confirmar nova senha</label><input id="master-confirm" class="input" type="password" autocomplete="new-password" required /></div>';
  const html = formModal(has ? "Trocar senha mestra" : "Adicionar senha mestra", has ? "Confirme a senha atual antes de re-cifrar o arquivo." : "O arquivo passará a pedir esta senha na abertura.", body, has ? "Trocar senha" : "Adicionar senha", true);
  openModal(html, function (root) {
    root.querySelector("form").addEventListener("submit", async function (event) {
      event.preventDefault();
      const submit = root.querySelector("button[type=submit]");
      const current = has ? $("#master-current", root).value : "";
      const next = $("#master-new", root).value;
      const confirm = $("#master-confirm", root).value;
      if (next.length < 12) { modalError(root, "A nova senha mestra deve ter pelo menos 12 caracteres."); return; }
      if (next !== confirm) { modalError(root, "A confirmação não confere."); return; }
      modalError(root, "");
      setBusy(submit, true);
      try {
        await call("change_master_password_ui", { currentPassword: current, newPassword: next });
        const status = await call("vault_status");
        S.status = status;
        closeModal();
        renderChrome();
        renderSettings();
        toast(has ? "Senha mestra trocada." : "Senha mestra adicionada.", "success");
      } catch (error) {
        modalError(root, error.message);
      } finally {
        setBusy(submit, false);
      }
    });
  });
}

function startTimers() {
  stopTimers();
  S.timers.auto = window.setInterval(checkAutoLock, 5000);
  if (S.settings && S.settings.auto_accept_ready_check) {
    S.timers.accept = window.setInterval(checkAutoAccept, 2000);
  }
  scheduleLcu(1200);
}

function stopTimers() {
  if (S.timers.auto) { window.clearInterval(S.timers.auto); S.timers.auto = null; }
  if (S.timers.lcu) { window.clearTimeout(S.timers.lcu); S.timers.lcu = null; }
  if (S.timers.accept) { window.clearInterval(S.timers.accept); S.timers.accept = null; }
}

function scheduleLcu(delay) {
  if (S.timers.lcu) window.clearTimeout(S.timers.lcu);
  S.timers.lcu = window.setTimeout(function () {
    pollLcu().finally(function () {
      if (S.status && S.status.unlocked && !S.lockBusy) {
        const seconds = Math.max(5, Number(S.settings && S.settings.lcu_poll_seconds) || 30);
        // Retry sooner while the client is closed so opening League is
        // reflected without waiting a full poll interval.
        scheduleLcu(S.lcu.league ? seconds * 1000 : Math.min(seconds * 1000, 8000));
      }
    });
  }, delay);
}

async function pollLcu() {
  if (!S.status || !S.status.unlocked || S.lcuBusy) return;
  S.lcuBusy = true;
  try {
    const result = await call("probe_lcu");
    S.lcu = { riot: Boolean(result.riot), league: Boolean(result.league) };
    S.lcuChecked = new Date().toISOString();
    if (result.league && S.view === "dashboard") {
      S.lcuBusy = false;
      await refreshDashboard(true);
      return;
    }
  } catch (_) {
    S.lcu = { riot: false, league: false };
  } finally {
    S.lcuBusy = false;
    renderLcu();
  }
}

async function checkAutoLock() {
  if (!S.status || !S.status.unlocked || S.lockBusy) return;
  try {
    const expired = await call("check_auto_lock");
    if (expired) await lockApp(hasMasterPassword() ? "Sessão ocultada por inatividade. Digite a senha mestra para continuar." : "Sessão ocultada por inatividade. Abra o Fable & Fang para continuar.");
  } catch (_) {
    // Falha de leitura não deve expor nem destruir a sessão.
  }
}

function markActivity(force) {
  if (!S.status || !S.status.unlocked) return;
  const now = Date.now();
  if (!force && now - S.lastTouch < 20000) return;
  S.lastTouch = now;
  call("touch_vault").catch(function () { /* sessão pode ter expirado */ });
}

async function launch(target) {
  try {
    await call(target === "riot" ? "launch_riot" : "launch_league");
    toast(target === "riot" ? "Riot Client iniciado." : "League of Legends iniciado.", "success");
  } catch (error) {
    toast(error.message, "error");
  }
}

async function logoutRiot() {
  const proceed = await confirmDialog("Sair da conta Riot", "Isso encerra a sessão do Riot Client neste computador. Seu arquivo local permanece intacto.", "Sair da conta Riot", true);
  if (!proceed) return;
  try {
    const result = await call("logout_riot", { confirmed: true });
    const parts = [];
    if (result.authorization_revoked) parts.push("autorização revogada");
    if (result.session_destroyed) parts.push("sessão encerrada");
    toast(parts.length ? "Riot: " + parts.join(", ") + "." : "Logout solicitado.", "success");
  } catch (error) {
    toast(error.message, "error");
  }
}

async function copyPassword(account) {
  if (!account) return;
  try {
    const result = await call("copy_password", { accountId: account.id });
    toast(result.seconds > 0 ? "Senha copiada. O clipboard será limpo em " + result.seconds + "s." : "Senha copiada. A limpeza automática está desativada.", "success");
  } catch (error) {
    toast(error.message, "error");
  }
}

async function removeAccount(account) {
  if (!account) return;
  const proceed = await confirmDialog("Remover conta", "Remover “" + account.label + "” da matilha? Esta ação não apaga a conta na Riot.", "Remover da matilha", true);
  if (!proceed) return;
  try {
    await call("remove_account", { accountId: account.id, confirmed: true });
    S.selectedId = null;
    S.detail = null;
    toast("Conta removida da matilha.", "success");
    await loadAccounts();
  } catch (error) {
    toast(error.message, "error");
  }
}

async function handleDetailAction(action) {
  if (action === "add") { openAccountForm("add"); return; }
  if (action === "retry-detail") { if (S.selectedId) loadDetail(S.selectedId); return; }
  const account = S.detail;
  if (!account) return;
  markActivity();
  if (action === "copy") await copyPassword(account);
  else if (action === "sync") await syncSelected(account, false);
  else if (action === "login") openLogin(account);
  else if (action === "edit") openAccountForm("edit", account);
  else if (action === "remove") await removeAccount(account);
}

function updateLockStrength() {
  if (S.lockMode !== "setup" || !$("#use-master").checked) { setText($("#lock-strength"), ""); return; }
  const value = $("#lock-password").value;
  if (!value) { setText($("#lock-strength"), "Mínimo de 12 caracteres. Use uma frase longa e única."); return; }
  if (value.length < 12) { setText($("#lock-strength"), "Faltam " + (12 - value.length) + " caractere(s) para o mínimo."); return; }
  setText($("#lock-strength"), "Comprimento mínimo atingido. Uma frase longa e única é melhor que uma senha curta.");
}

function bindStatic() {
  $("#lock-form").addEventListener("submit", async function (event) {
    event.preventDefault();
    const submit = $("#lock-submit");
    const setup = S.lockMode === "setup";
    const useMaster = setup ? $("#use-master").checked : hasMasterPassword();
    const master = useMaster ? $("#lock-password").value : "";
    const rememberPassword = useMaster && Boolean($("#remember-device") && $("#remember-device").checked);
    const errorNode = $("#lock-error");
    setText(errorNode, "");
    try {
      let status;
      if (setup) {
        if (useMaster) {
          if (master.length < 12) { setText(errorNode, "A senha mestra deve ter pelo menos 12 caracteres."); return; }
          if (master !== $("#lock-confirm").value) { setText(errorNode, "A confirmação não confere."); return; }
        }
        setBusy(submit, true);
        status = await call("create_vault", { master: useMaster ? master : null, remember: rememberPassword });
      } else {
        setBusy(submit, true);
        status = await call("unlock_vault", { master: useMaster ? master : null, remember: rememberPassword });
      }
      $("#lock-password").value = "";
      $("#lock-confirm").value = "";
      setBusy(submit, false);
      enterApp(status);
    } catch (error) {
      setBusy(submit, false);
      setText(errorNode, error.message);
      $("#lock-password").value = "";
      $("#lock-confirm").value = "";
      if (useMaster) $("#lock-password").focus();
    }
  });
  $("#use-master").addEventListener("change", function () {
    syncLockFields();
    setText($("#lock-error"), "");
    if (this.checked) $("#lock-password").focus();
  });
  $("#toggle-lock-password").addEventListener("click", function () {
    const input = $("#lock-password");
    const showing = input.type === "text";
    input.type = showing ? "password" : "text";
    const symbol = this.querySelector(".icon");
    symbol.className = "icon " + (showing ? "unlock" : "lock");
    this.setAttribute("aria-label", showing ? "Mostrar senha" : "Ocultar senha");
  });
  $("#lock-password").addEventListener("input", updateLockStrength);
  $("#forget-remember").addEventListener("click", async function () {
    try {
      await call("forget_remembered_password");
      if (S.status) S.status.remember_device = false;
      renderSettings();
      toast("Senha mestra esquecida neste dispositivo.", "success");
    } catch (error) {
      toast(error.message, "error");
    }
  });
  $("#search").addEventListener("input", function () { S.search = this.value; renderList(); });
  $("#btn-add").addEventListener("click", function () { openAccountForm("add"); });
  $("#lock-now").addEventListener("click", function () { lockApp(); });
  [["launch-riot", function () { launch("riot"); }], ["launch-league", function () { launch("league"); }], ["logout-riot", logoutRiot]].forEach(function (binding) {
    const node = $("#" + binding[0]);
    if (node) node.addEventListener("click", binding[1]);
  });
  $("#open-data").addEventListener("click", function () { call("open_data_folder").catch(function (error) { toast(error.message, "error"); }); });
  $("#change-master").addEventListener("click", openMasterPassword);
  $("#remove-master").addEventListener("click", removeMasterPassword);
  $("#account-list").addEventListener("scroll", function () { renderList(); }, { passive: true });
  $("#account-list").addEventListener("click", function (event) {
    const row = event.target.closest(".account-row");
    if (row) selectAccount(row.getAttribute("data-id"));
  });
  $("#detail").addEventListener("click", function (event) {
    const button = event.target.closest("[data-action]");
    if (button) handleDetailAction(button.getAttribute("data-action"));
  });
  document.addEventListener("click", function (event) {
    const viewButton = event.target.closest("[data-view]");
    if (viewButton) { setView(viewButton.getAttribute("data-view")); return; }
    if (event.target.closest("[data-action=live-accept]")) { acceptReady(false); return; }
    const cancel = event.target.closest("[data-cancel]");
    if (cancel) { event.preventDefault(); closeModal(); }
  });
  $("#dash-refresh").addEventListener("click", function () { refreshDashboard(true); });
  $("#dash-accept").addEventListener("click", function () { acceptReady(false); });
  $("#champ-refresh").addEventListener("click", loadChampions);
  $("#matches-refresh").addEventListener("click", loadMatches);
  $("#quick-accept").addEventListener("click", function () { acceptReady(false); });
  $("#quick-status").addEventListener("click", function () { setView("tools"); $("#tool-status").focus(); });
  $("#quick-icon").addEventListener("click", function () { setView("tools"); openProfilePicker("icon"); });
  $("#profile-refresh").addEventListener("click", function () { loadProfilePreview(true); });
  $("#pick-icon").addEventListener("click", function () { openProfilePicker("icon"); });
  $("#pick-background").addEventListener("click", function () { openProfilePicker("background"); });
  $("#pick-banner").addEventListener("click", function () { openProfilePicker("banner"); });
  $("#tool-accept").addEventListener("click", function () { acceptReady(false); });
  $("#tool-status-form").addEventListener("submit", async function (event) {
    event.preventDefault();
    const submit = this.querySelector("button[type=submit]");
    setBusy(submit, true);
    try {
      await call("live_set_status", { message: $("#tool-status").value });
      toast("Status atualizado.", "success");
    } catch (error) {
      toast(error.message, "error");
    } finally {
      setBusy(submit, false);
    }
  });
  $("#tool-auto-accept").addEventListener("change", function () { saveAutoAccept(this.checked); });
  $("#settings-form").addEventListener("submit", async function (event) {
    event.preventDefault();
    const auto = Math.trunc(Number($("#set-auto-lock").value));
    const clipboard = Math.trunc(Number($("#set-clipboard").value));
    const poll = Math.trunc(Number($("#set-lcu-poll").value));
    if (!Number.isFinite(auto) || auto < 1 || auto > 1440) { toast("Auto-ocultar deve ficar entre 1 e 1440 minutos.", "error"); return; }
    if (!Number.isFinite(clipboard) || clipboard < 0 || clipboard > 600) { toast("Limpeza do clipboard deve ficar entre 0 e 600 segundos.", "error"); return; }
    if (!Number.isFinite(poll) || poll < 5 || poll > 300) { toast("Intervalo da LCU deve ficar entre 5 e 300 segundos.", "error"); return; }
    const submit = this.querySelector("button[type=submit]");
    const settings = Object.assign({}, S.settings, {
      auto_lock_minutes: auto,
      clipboard_clear_seconds: clipboard,
      lcu_poll_seconds: poll,
      confirm_before_login: $("#set-confirm-login").checked,
      allow_clipboard_fallback: $("#set-clipboard-fallback").checked,
      auto_accept_ready_check: $("#set-auto-accept").checked,
      remember_device: Boolean(S.settings && S.settings.remember_device)
    });
    setBusy(submit, true);
    try {
      await saveSettingsObject(settings);
      toast("Ajustes salvos.", "success");
    } catch (error) {
      toast(error.message, "error");
    } finally {
      setBusy(submit, false);
    }
  });
  document.addEventListener("pointerdown", function () { markActivity(false); }, { passive: true });
  document.addEventListener("keydown", function () { markActivity(false); });
  document.addEventListener("focusin", function () { markActivity(false); });
  window.addEventListener("resize", function () { if (S.view === "accounts") renderList(); });
  document.addEventListener("visibilitychange", function () {
    if (!document.hidden) { checkAutoLock(); if (S.view === "dashboard") refreshDashboard(true); }
  });
}

function init() {
  bindStatic();
  boot();
}

init();

/* Fable & Fang — funções do painel League (suite). */
function hasMasterPassword() {
  return Boolean(S.status && S.status.has_master_password);
}

function phaseLabel(phase) {
  const labels = {
    "": "Cliente aberto",
    "None": "Cliente aberto",
    "Lobby": "No lobby",
    "Matchmaking": "Na fila",
    "ReadyCheck": "Pronto para aceitar",
    "ChampSelect": "Seleção de campeões",
    "InProgress": "Em partida",
    "Reconnect": "Reconectando",
    "WaitingForStats": "Fim de partida",
    "EndOfGame": "Fim de partida"
  };
  return labels[phase] || phase || "Desconhecido";
}

function fmtPoints(value) {
  return Number(value || 0).toLocaleString("pt-BR");
}

function fmtDuration(seconds) {
  const total = Math.max(0, Number(seconds) || 0);
  const minutes = Math.floor(total / 60);
  const rest = Math.floor(total % 60);
  return minutes + ":" + String(rest).padStart(2, "0");
}

function winRate(rank) {
  if (!rank) return "—";
  const games = (rank.wins || 0) + (rank.losses || 0);
  if (!games) return "sem partidas";
  return Math.round(((rank.wins || 0) / games) * 100) + "% em " + games + " jogos";
}

function dashboardAccount() {
  if (S.detail) return S.detail;
  return S.accounts.find(function (account) { return account.id === S.selectedId; }) || null;
}

async function acceptReady(automatic) {
  try {
    await call("live_accept_ready");
    toast(automatic ? "Ready check aceito automaticamente." : "Ready check aceito.", "success");
    await refreshDashboard(true);
  } catch (error) {
    if (!automatic) toast(error.message, "error");
  }
}

function syncLockFields() {
  const setup = S.lockMode === "setup";
  const useMaster = setup ? Boolean($("#use-master") && $("#use-master").checked) : hasMasterPassword();
  const fields = $("#master-fields");
  const toggle = $("#master-toggle-row");
  const rememberRow = $("#remember-row");
  const rememberBox = $("#remember-device");
  if (toggle) toggle.classList.toggle("hidden", !setup);
  if (fields) fields.classList.toggle("hidden", !useMaster);
  if (rememberRow) rememberRow.classList.toggle("hidden", !useMaster);
  if (rememberBox) rememberBox.checked = setup ? false : Boolean(S.status && S.status.remember_device);
  const password = $("#lock-password");
  if (password) password.required = useMaster;
  const confirmField = $("#lock-confirm-field");
  if (confirmField) confirmField.classList.toggle("hidden", !setup || !useMaster);
  const confirm = $("#lock-confirm");
  if (confirm) confirm.required = setup && useMaster;
  setText($("#lock-submit"), setup
    ? (useMaster ? "Criar espaço protegido" : "Criar espaço sem senha")
    : (useMaster ? "Entrar" : "Abrir meu espaço"));
  if (setup) {
    setText($("#lock-strength"), useMaster ? "Mínimo de 12 caracteres. Use uma frase longa e única." : "Sem senha mestra, o arquivo abre direto e usa o DPAPI deste usuário Windows.");
  } else {
    setText($("#lock-strength"), "");
  }
}

function refreshDashboard(force) {
  if (S.dashBusy) return Promise.resolve();
  if (!force && S.dash && S.dash.updated_at && (Date.now() - new Date(S.dash.updated_at).getTime()) < 4000) {
    renderDashboard();
    return Promise.resolve();
  }
  S.dashBusy = true;
  S.dashLoading = true;
  renderLive();
  renderChrome();
  // O overview é a leitura crítica. Campeões e partidas carregam depois,
  // sem bloquear a primeira pintura do painel.
  const overviewPromise = call("live_overview").then(function (overview) {
    S.dash = overview;
    S.lcu.league = Boolean(overview);
    S.lcuChecked = new Date().toISOString();
    S.dashLoading = false;
    S.dashBusy = false;
    renderDashboard();
    renderChrome();
    if (!S.profile) loadProfilePreview(false).then(applyDashArt).catch(function () {});
    else applyDashArt();
    return true;
  }).catch(function () {
    S.dashLoading = false;
    S.dashBusy = false;
    S.lcuChecked = new Date().toISOString();
    renderDashboard();
    renderChrome();
    return false;
  });
  loadChampions();
  loadMatches(5);
  return overviewPromise;
}

function renderDashboard() {
  const overview = S.dash;
  const summoner = overview && overview.summoner;
  const account = dashboardAccount();
  if (summoner) {
    setText($("#dash-title"), "Bom te ver, " + summoner.name.split("#")[0] + ".");
      setText($("#dash-title-em"), "o espelho está aberto.");
    setText($("#dash-sub"), phaseLabel(overview.phase) + " · atualizado " + ageLabel(overview.updated_at));
  } else {
    setText($("#dash-title"), "Sua história,");
    setText($("#dash-title-em"), "em duas vozes.");
    setText($("#dash-sub"), S.dashLoading ? "Consultando a LCU local deste computador…" : (S.lcu.league ? "Cliente aberto, mas o painel ainda não respondeu. Tente atualizar." : "Abra o cliente para carregar o painel. Os dados vêm da LCU local deste computador."));
  }
  const solo = overview && overview.solo;
  const flex = overview && overview.flex;
  setText($("#dash-solo"), solo ? rankShort(solo) : "Sem elo");
  setText($("#dash-solo-meta"), solo ? rankLong(solo) + " · " + winRate(solo) : "Ranqueada Solo sem dados");
  const bar = $("#dash-solo-bar");
  if (bar) bar.style.width = solo ? Math.max(2, Math.min(100, Number(solo.lp) || 0)) + "%" : "0";
  setText($("#dash-flex"), flex ? rankShort(flex) : "Sem elo");
  setText($("#dash-flex-meta"), flex ? flex.lp + " LP · " + winRate(flex) : "Sem dados");
  setText($("#dash-account"), account ? account.label : "Nenhuma conta");
  setText($("#dash-account-meta"), account ? (account.riot_id || account.masked_email || "na matilha") : S.accounts.length + " conta(s) na matilha");
  const ready = overview && overview.phase === "ReadyCheck";
  $("#dash-accept").classList.toggle("hidden", !ready);
  renderLive();
  renderMiniChampions();
  renderMiniMatches();
  syncToolState();
}

function renderLive() {
  const overview = S.dash;
  const phaseNode = $("#live-phase");
  const dot = $("#live-dot");
  const body = $("#live-body");
  if (!overview) {
    setText(phaseNode, S.dashLoading ? "Conectando…" : "Desconectado");
    if (dot) dot.className = "status-dot " + (S.dashLoading ? "busy" : "off");
    body.innerHTML = S.dashLoading
      ? '<div class="empty compact">Consultando a LCU local…</div>'
      : '<div class="empty compact">Nenhum cliente League detectado. Abra o League of Legends para ativar o painel.</div>';
    return;
  }
  setText(phaseNode, phaseLabel(overview.phase));
  if (dot) dot.className = "status-dot " + (overview.phase === "InProgress" ? "busy" : "on");
  const summoner = overview.summoner;
  if (!summoner) {
    body.innerHTML = '<div class="empty compact">Fase: ' + esc(phaseLabel(overview.phase)) + '. Sem dados de invocador.</div>';
    return;
  }
  const lobby = overview.lobby;
  const select = overview.champ_select;
  const tags = [phaseLabel(overview.phase)];
  if (lobby) tags.push(lobby.queue);
  if (select && select.my_champion) tags.push(select.my_champion);
  if (select && select.my_turn) tags.push("sua vez");
  let html = '<div class="live-session"><div class="live-avatar">' + esc(initials(summoner.name)) + '</div><div><div class="live-name">' + esc(summoner.name) + '</div><div class="live-level">Nível ' + esc(summoner.level) + '</div><div class="live-tags">' + tags.map(function (tag) { return '<span class="pill">' + esc(tag) + '</span>'; }).join("") + '</div></div></div>';
  html += '<div class="live-grid">';
  html += '<div class="live-stat"><span>Fila</span><b>' + esc(lobby ? lobby.queue : "—") + '</b></div>';
  html += '<div class="live-stat"><span>Lobby</span><b>' + esc(lobby ? lobby.members + " jogador(es)" : "—") + '</b></div>';
  html += '<div class="live-stat"><span>Champ select</span><b>' + esc(select && select.my_champion ? select.my_champion : "—") + '</b></div>';
  html += '</div>';
  if (select) {
    const bits = [];
    if (select.my_pick) bits.push("pick: " + select.my_pick);
    if (select.my_ban) bits.push("ban: " + select.my_ban);
    if (select.my_turn) bits.push("sua ação está ativa");
    if (bits.length) html += '<div class="live-alert">' + icon("info") + '<span>' + esc(bits.join(" · ")) + '</span></div>';
  }
  if (overview.phase === "ReadyCheck") {
    html += '<div class="live-alert">' + icon("check") + '<span>Ready check ativo. <button class="btn small primary" type="button" data-action="live-accept">Aceitar agora</button></span></div>';
  }
  body.innerHTML = html;
}

function renderMiniChampions() {
  const node = $("#dash-champions");
  if (!node) return;
  if (!S.champions.length) {
    node.innerHTML = '<div class="empty compact">Sem dados de campeões. Abra o League para carregar a coleção.</div>';
    return;
  }
  node.innerHTML = S.champions.slice(0, 5).map(function (champion) {
    return '<div class="mini-champ"><div class="champ-avatar">' + esc(initials(champion.name)) + '</div><div class="who"><b>' + esc(champion.name) + '</b><span>' + esc(fmtPoints(champion.mastery_points)) + ' pts</span></div>' + (champion.mastery_level ? '<span class="mastery-badge">M' + esc(champion.mastery_level) + '</span>' : "") + '</div>';
  }).join("");
}

function renderMiniMatches() {
  const node = $("#dash-matches");
  if (!node) return;
  if (!S.matches.length) {
    node.innerHTML = '<div class="empty compact">Sem partidas recentes. A LCU pode retornar vazio enquanto o histórico não sincroniza.</div>';
    return;
  }
  node.innerHTML = S.matches.slice(0, 4).map(function (match) {
    return '<div class="mini-match ' + (match.win ? "win" : "loss") + '"><div class="champ-avatar">' + esc(initials(match.champion)) + '</div><div class="who"><b>' + esc(match.champion) + '</b><span>' + esc(match.queue) + ' · ' + esc(fmtDuration(match.duration_seconds)) + '</span></div><span class="kda">' + esc(match.kills + "/" + match.deaths + "/" + match.assists) + '</span><span class="match-result ' + (match.win ? "win" : "loss") + '">' + (match.win ? "V" : "D") + '</span></div>';
  }).join("");
}

async function loadChampions() {
  if (S.championsBusy) return;
  S.championsBusy = true;
  try {
    const champions = await call("live_champions");
    S.champions = Array.isArray(champions) ? champions : [];
    S.lcu.league = true;
    S.lcuChecked = new Date().toISOString();
  } catch (_) {
    S.champions = [];
  } finally {
    S.championsBusy = false;
  }
  renderChampions();
  renderMiniChampions();
  renderChrome();
}

function renderChampions() {
  const node = $("#champ-grid");
  if (!node) return;
  setText($("#champ-count"), S.champions.length + " campeões");
  setText($("#nav-champs"), String(S.champions.length));
  if (!S.champions.length) {
    node.innerHTML = '<div class="empty">Abra o League para carregar a coleção.</div>';
    return;
  }
  node.innerHTML = S.champions.map(function (champion) {
    return '<div class="champ-card"><div class="champ-avatar">' + esc(initials(champion.name)) + '</div><div class="who"><b>' + esc(champion.name) + '</b><span>' + esc(champion.title || "Campeão") + '</span></div><div class="numbers"><b>' + (champion.mastery_level ? "M" + esc(champion.mastery_level) : "—") + '</b><span>' + esc(fmtPoints(champion.mastery_points)) + ' pts</span></div></div>';
  }).join("");
}

async function loadMatches(limit) {
  if (S.matchesBusy) return;
  S.matchesBusy = true;
  try {
    const matches = await call("live_matches", { limit: limit || 10 });
    S.matches = Array.isArray(matches) ? matches : [];
    S.lcu.league = true;
    S.lcuChecked = new Date().toISOString();
  } catch (_) {
    S.matches = [];
  } finally {
    S.matchesBusy = false;
  }
  renderMatches();
  renderMiniMatches();
  renderChrome();
}

function renderMatches() {
  const node = $("#matches-list");
  if (!node) return;
  if (!S.matches.length) {
    node.innerHTML = '<div class="empty">Sem partidas recentes. A LCU pode retornar vazio enquanto o histórico não sincroniza.</div>';
    return;
  }
  node.innerHTML = S.matches.map(function (match) {
    return '<div class="match-row ' + (match.win ? "win" : "loss") + '"><div class="champ-avatar">' + esc(initials(match.champion)) + '</div><div class="match-main"><b>' + esc(match.champion) + ' <span class="match-result ' + (match.win ? "win" : "loss") + '">' + (match.win ? "VITÓRIA" : "DERROTA") + '</span></b><span>' + esc(match.queue) + ' · ' + esc(fmtDuration(match.duration_seconds)) + '</span></div><div class="match-kda">' + esc(match.kills + " / " + match.deaths + " / " + match.assists) + '<small>KDA</small></div><div class="match-time">' + esc(match.played_at ? fmtDate(match.played_at) : "sem data") + '</div></div>';
  }).join("");
}

async function loadProfilePreview(force) {
  if (S.profileLoading) return;
  if (!force && S.profile) return;
  S.profileLoading = true;
  S.profileError = "";
  const note = $("#profile-note");
  if (note) setText(note, "Consultando o perfil na LCU local…");
  try {
    const profile = await call("live_profile_visual");
    S.profile = profile;
    S.lcu.league = true;
    S.lcuChecked = new Date().toISOString();
    renderProfilePreview();
    renderChrome();
  } catch (error) {
    S.profileError = error.message;
    const champion = $("#profile-champion");
    const skin = $("#profile-skin");
    setText(champion, "Perfil indisponível");
    setText(skin, error.message);
    if (note) setText(note, "Abra o cliente do League of Legends para carregar ícone, fundo e banner.");
  } finally {
    S.profileLoading = false;
  }
}

function applyDashArt() {
  const art = $("#dash-art");
  if (!art) return;
  const profile = S.profile;
  art.style.backgroundImage = profile && profile.background_splash ? 'url("' + profile.background_splash + '")' : "";
}

function renderProfilePreview() {
  const profile = S.profile;
  if (!profile) return;
  const banner = $(".profile-banner");
  if (banner) {
    banner.style.backgroundImage = profile.background_splash ? 'url("' + profile.background_splash + '")' : "";
  }
  const iconNode = $("#profile-icon");
  if (iconNode) {
    iconNode.innerHTML = profile.profile_icon_data
      ? '<img alt="Ícone de invocador atual" src="' + esc(profile.profile_icon_data) + '">'
      : icon( "user" );
  }
  setText($("#profile-champion"), profile.background_champion || "Sem fundo definido");
  applyDashArt();
  setText($("#profile-skin"), profile.background_skin_name || "Escolha uma skin para o fundo do perfil");
  const note = $("#profile-note");
  if (note) setText(note, "Imagens e catálogo vêm da LCU local. Itens não possuídos aparecem marcados, mas continuam selecionáveis.");
}

function pickerShell(kind, title, description) {
  const tabs = [["icon", "Ícone"], ["background", "Fundo"], ["banner", "Banner"]].map(function (item) {
    return '<button type="button" class="picker-tab' + (item[0] === kind ? " active" : "") + '" data-picker-kind="' + item[0] + '">' + item[1] + '</button>';
  }).join("");
  return '<div class="modal wide picker-modal"><div class="modal-head">' + icon("edit") +
    '<div><h3>Personalizar identidade</h3><p>' + esc(description) + '</p></div></div>' +
    '<div class="picker-tabs">' + tabs + '</div>' +
    '<div class="modal-body"><div class="modal-error error-text" role="alert"></div>' +
    '<div id="picker-content"><div class="empty">Carregando catálogo da LCU local…</div></div></div>' +
    '<div class="modal-foot"><button type="button" class="btn" data-cancel>Fechar</button></div></div>';
}

function wirePickerTabs(root, kind) {
  root.querySelectorAll("[data-picker-kind]").forEach(function (button) {
    button.addEventListener("click", function () {
      const next = button.getAttribute("data-picker-kind");
      if (next === kind) return;
      closeModal();
      openProfilePicker(next);
    });
  });
}

function openProfilePicker(kind) {
  if (kind === "icon") openIconPicker();
  else if (kind === "background") openBackgroundPicker();
  else openBannerPicker();
}

function openIconPicker() {
  const root = openModal(pickerShell("icon", "Ícone de invocador", "Selecione visualmente um ícone do inventário. A troca é aplicada direto na LCU local."));
  wirePickerTabs(root, "icon");
  const content = root.querySelector("#picker-content");
  call("live_profile_icons").then(function (data) {
    if (!document.body.contains(root)) return;
    const icons = data.icons || [];
    if (!icons.length) {
      content.innerHTML = '<div class="empty">A LCU não retornou ícones. Abra o cliente e tente novamente.</div>';
      return;
    }
    content.innerHTML = '<div class="picker-title"><b>' + icons.length + ' ícones</b><span>· atual #' + esc(data.current) + '</span>' +
      (data.complete ? "" : '<span>· inventário incompleto</span>') + '</div>' +
      '<div class="picker-grid">' + icons.map(function (item) {
        return '<button type="button" class="picker-item' + (item.id === data.current ? " current" : "") + '" data-icon-id="' + item.id + '" title="Ícone ' + item.id + '">' +
          '<img loading="lazy" alt="" src="' + esc(item.data) + '"><span>#' + item.id + '</span>' +
          (item.id === data.current ? '<span class="picker-check">✓</span>' : "") + '</button>';
      }).join("") + '</div>';
    content.querySelector(".picker-grid").addEventListener("click", async function (event) {
      const button = event.target.closest("[data-icon-id]");
      if (!button) return;
      button.disabled = true;
      modalError(root, "");
      try {
        await call("live_set_icon", { iconId: Number(button.getAttribute("data-icon-id")) });
        closeModal();
        toast("Ícone atualizado.", "success");
        await loadProfilePreview(true);
        refreshDashboard(true);
      } catch (error) {
        button.disabled = false;
        modalError(root, error.message);
      }
    });
  }).catch(function (error) {
    if (!document.body.contains(root)) return;
    modalError(root, error.message);
    content.innerHTML = '<div class="empty">Não foi possível carregar os ícones. Abra o cliente do League of Legends e tente novamente.</div>';
  });
}

function openBackgroundPicker() {
  const root = openModal(pickerShell("background", "Fundo do perfil", "Escolha um campeão e depois a skin. Skins não possuídas também podem ser tentadas; a LCU informa se recusar."));
  wirePickerTabs(root, "background");
  showBackgroundChampions(root);
}

async function showBackgroundChampions(root) {
  const content = root.querySelector("#picker-content");
  content.innerHTML = '<div class="empty">Carregando campeões da LCU local…</div>';
  try {
    if (!S.profileChampions) S.profileChampions = await call("live_champion_visuals");
  } catch (error) {
    modalError(root, error.message);
    content.innerHTML = '<div class="empty">Não foi possível carregar os campeões.</div>';
    return;
  }
  if (!document.body.contains(root)) return;
  content.innerHTML = '<input id="picker-search" class="input picker-search" type="search" placeholder="Buscar campeão…" autocomplete="off">' +
    '<div class="picker-title"><b>' + S.profileChampions.length + ' campeões</b><span>· selecione para ver as skins</span></div>' +
    '<div id="picker-results" class="picker-grid"></div>';
  const results = content.querySelector("#picker-results");
  function render(query) {
    const needle = String(query || "").trim().toLowerCase();
    const found = S.profileChampions.filter(function (champion) {
      return !needle || champion.name.toLowerCase().indexOf(needle) >= 0 || champion.title.toLowerCase().indexOf(needle) >= 0;
    });
    results.innerHTML = found.length ? found.map(function (champion) {
      return '<button type="button" class="picker-item" data-champion-id="' + champion.id + '" title="' + esc(champion.name) + '">' +
        (champion.icon ? '<img loading="lazy" alt="" src="' + esc(champion.icon) + '">' : '<span class="icon user"></span>') +
        '<span>' + esc(champion.name) + '</span></button>';
    }).join("") : '<div class="empty">Nenhum campeão encontrado.</div>';
  }
  render("");
  content.querySelector("#picker-search").addEventListener("input", function () { render(this.value); });
  results.addEventListener("click", function (event) {
    const button = event.target.closest("[data-champion-id]");
    if (!button) return;
    const champion = S.profileChampions.find(function (item) { return item.id === Number(button.getAttribute("data-champion-id")); });
    if (champion) showChampionSkins(root, champion);
  });
}

async function showChampionSkins(root, champion) {
  const content = root.querySelector("#picker-content");
  content.innerHTML = '<div class="picker-title"><button type="button" class="btn small" id="picker-back">Voltar</button><b>' + esc(champion.name) + '</b><span>· skins</span></div>' +
    '<div id="skin-results" class="skin-grid"><div class="empty">Carregando skins…</div></div>';
  content.querySelector("#picker-back").addEventListener("click", function () { showBackgroundChampions(root); });
  let skins;
  try {
    skins = await call("live_champion_skins", { championId: champion.id });
  } catch (error) {
    modalError(root, error.message);
    content.querySelector("#skin-results").innerHTML = '<div class="empty">Não foi possível carregar as skins.</div>';
    return;
  }
  if (!document.body.contains(root)) return;
  const results = content.querySelector("#skin-results");
  const current = S.profile ? S.profile.background_skin_id : 0;
  results.innerHTML = skins.map(function (skin) {
    const image = skin.tile
      ? '<img loading="lazy" alt="" src="' + esc(skin.tile) + '">'
      : '<div class="skin-placeholder">' + esc(initials(skin.name)) + '</div>';
    return '<button type="button" class="skin-card' + (skin.id === current ? " current" : "") + '" data-skin-id="' + skin.id + '">' +
      image + (skin.owned ? "" : '<span class="picker-badge">NÃO POSSUÍDO</span>') +
      '<span class="skin-label">' + esc(skin.name) + '<small>' + (skin.owned ? "Possuído" : "Não possuído") + (skin.is_base ? " · base" : "") + ' · ID ' + skin.id + '</small></span></button>';
  }).join("");
  results.addEventListener("click", async function (event) {
    const button = event.target.closest("[data-skin-id]");
    if (!button) return;
    button.disabled = true;
    modalError(root, "");
    try {
      await call("live_set_background", { skinId: Number(button.getAttribute("data-skin-id")) });
      closeModal();
      toast("Fundo do perfil atualizado.", "success");
      await loadProfilePreview(true);
      refreshDashboard(true);
    } catch (error) {
      button.disabled = false;
      modalError(root, error.message);
    }
  });
}

function openBannerPicker() {
  const root = openModal(pickerShell("banner", "Banner do perfil", "Catálogo de banners da LCU local. Banners não possuídos aparecem marcados e continuam selecionáveis; o emblema/crest atual é preservado."));
  wirePickerTabs(root, "banner");
  const content = root.querySelector("#picker-content");
  call("live_profile_banners").then(function (data) {
    if (!document.body.contains(root)) return;
    S.profileBanners = data;
    if (!data.banners.length) {
      content.innerHTML = '<div class="empty">A LCU não retornou banners. Abra o cliente e tente novamente.</div>';
      return;
    }
    let html = '<div class="picker-title"><b>' + data.banners.length + ' banners</b><span>· atual ' + esc(data.current_banner === "blank" ? "sem banner" : data.current_banner) + '</span></div><div class="banner-grid">';
    html += data.banners.map(function (banner) {
      return '<button type="button" class="banner-card' + (banner.id === data.current_banner ? " current" : "") + '" data-banner-type="' + esc(banner.id) + '" data-asset-path="' + esc(banner.asset_path) + '">' +
        '<img loading="lazy" alt="" data-banner-image>' + (banner.owned ? "" : '<span class="picker-badge">NÃO POSSUÍDO</span>') +
        '<span class="skin-label">' + esc(banner.name) + '<small>' + (banner.owned ? "Possuído" : "Não possuído") + ' · ID ' + esc(banner.id) + '</small></span></button>';
    }).join("");
    html += '</div>';
    content.innerHTML = html;
    hydrateBannerImages(content);
    content.querySelector(".banner-grid").addEventListener("click", async function (event) {
      const button = event.target.closest("[data-banner-type]");
      if (!button) return;
      button.disabled = true;
      modalError(root, "");
      try {
        await call("live_set_regalia_banner", { bannerType: button.getAttribute("data-banner-type") });
        closeModal();
        toast("Banner atualizado.", "success");
        await loadProfilePreview(true);
        refreshDashboard(true);
      } catch (error) {
        button.disabled = false;
        modalError(root, error.message);
      }
    });
  }).catch(function (error) {
    if (!document.body.contains(root)) return;
    modalError(root, error.message);
    content.innerHTML = '<div class="empty">Não foi possível carregar os banners. Abra o cliente do League of Legends e tente novamente.</div>';
  });
}

async function hydrateBannerImages(root) {
  const nodes = Array.from(root.querySelectorAll("[data-asset-path]"));
  let cursor = 0;
  async function worker() {
    while (cursor < nodes.length) {
      const node = nodes[cursor++];
      if (!document.body.contains(node)) continue;
      const image = node.querySelector("img");
      if (!image) continue;
      const path = node.getAttribute("data-asset-path");
      try {
        const data = await call("live_asset_data", { path: path });
        image.src = data;
      } catch (_) {
        node.classList.add("image-missing");
      }
    }
  }
  await Promise.all([worker(), worker(), worker(), worker()]);
}

function syncToolState() {
  const auto = $("#tool-auto-accept");
  if (auto) auto.checked = Boolean(S.settings && S.settings.auto_accept_ready_check);
  const ready = Boolean(S.dash && S.dash.phase === "ReadyCheck");
  const accept = $("#tool-accept");
  if (accept) {
    accept.disabled = !ready;
    accept.title = ready ? "Aceitar o ready check agora" : "Aguardando um ready check na LCU";
    setText(accept, ready ? "Aceitar agora" : "Aguardando ready check");
  }
  const quick = $("#quick-accept");
  if (quick) quick.disabled = !ready;
}

async function saveSettingsObject(settings) {
  const saved = await call("save_settings", { settings: settings });
  S.settings = saved;
  if (S.status) S.status.settings = saved;
  startTimers();
  syncToolState();
  return saved;
}

async function saveAutoAccept(enabled) {
  if (!S.settings) return;
  try {
    await saveSettingsObject(Object.assign({}, S.settings, { auto_accept_ready_check: Boolean(enabled) }));
    toast(enabled ? "Auto-aceitar ativado." : "Auto-aceitar desativado.", "success");
  } catch (error) {
    toast(error.message, "error");
    syncToolState();
  }
}

function removeMasterPassword() {
  const body = '<div class="callout danger">' + icon("alert") + '<span>Remover a senha mestra deixa o arquivo protegido apenas pelo DPAPI deste usuário Windows. Um backup é mantido.</span></div>' +
    '<div class="field"><label for="master-remove-current">Senha mestra atual</label><input id="master-remove-current" class="input" type="password" autocomplete="current-password" required /></div>';
  const html = formModal("Remover senha mestra", "Confirme a senha atual para re-cifrar o arquivo sem senha.", body, "Remover senha", true);
  openModal(html, function (root) {
    root.querySelector("form").addEventListener("submit", async function (event) {
      event.preventDefault();
      const submit = root.querySelector("button[type=submit]");
      const current = $("#master-remove-current", root).value;
      modalError(root, "");
      setBusy(submit, true);
      try {
        await call("remove_master_password", { currentPassword: current });
        const status = await call("vault_status");
        S.status = status;
        closeModal();
        renderChrome();
        renderSettings();
        toast("Senha mestra removida.", "success");
      } catch (error) {
        modalError(root, error.message);
      } finally {
        setBusy(submit, false);
      }
    });
  });
}

async function checkAutoAccept() {
  if (!S.status || !S.status.unlocked || !S.settings || !S.settings.auto_accept_ready_check || S.autoAcceptBusy) return;
  S.autoAcceptBusy = true;
  try {
    const overview = await call("live_overview");
    S.dash = overview;
    if (overview.phase !== "ReadyCheck") S.acceptGuard = 0;
    if (S.view === "dashboard") renderDashboard();
    if (overview.phase === "ReadyCheck" && Date.now() - S.acceptGuard > 15000) {
      S.acceptGuard = Date.now();
      await call("live_accept_ready");
      toast("Ready check aceito automaticamente.", "success");
    }
  } catch (_) {
    // Cliente fechado ou endpoint indisponível: tenta de novo no próximo ciclo.
  } finally {
    S.autoAcceptBusy = false;
  }
}
