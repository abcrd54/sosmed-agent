/* Office Agent — frontend MVP (vanilla JS, tanpa dependensi) */
"use strict";

const $ = (s) => document.querySelector(s);
const $$ = (s) => Array.from(document.querySelectorAll(s));

// ---------- API ----------
async function api(method, path, body) {
  const opts = { method, headers: {} };
  if (body !== undefined) {
    opts.headers["Content-Type"] = "application/json";
    opts.body = JSON.stringify(body);
  }
  const r = await fetch(path, opts);
  if (r.status === 401) {
    location.href = "/login.html";
    throw new Error("belum login");
  }
  const data = await r.json();
  if (!data.ok) throw new Error(data.error || "permintaan gagal");
  return data.result;
}

function toast(msg, isErr = true) {
  const t = $("#toast");
  t.textContent = msg;
  t.className = isErr ? "err" : "";
  t.style.display = "block";
  setTimeout(() => (t.style.display = "none"), 4200);
}

const fmtTs = (ts) => (ts ? new Date(ts * 1000).toLocaleString("id-ID", { dateStyle: "medium", timeStyle: "short" }) : "—");
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

const STATUS_BADGE = {
  draft: "", in_review: "warn", approved: "info", scheduled: "info",
  publishing: "warn", published: "ok", failed: "err",
  pending: "warn", in_progress: "info", done: "ok",
};
const badge = (status) => `<span class="badge ${STATUS_BADGE[status] || ""}">${esc(status)}</span>`;

// ---------- State ----------
let me = null;
let accounts = [];
let contents = [];
let links = [];

// ---------- Navigasi ----------
$$("#nav button").forEach((btn) =>
  btn.addEventListener("click", () => {
    $$("#nav button").forEach((b) => b.classList.remove("active"));
    btn.classList.add("active");
    $$(".page").forEach((p) => p.classList.remove("active"));
    $(`#page-${btn.dataset.page}`).classList.add("active");
    loadPage(btn.dataset.page);
  })
);

function loadPage(name) {
  const loaders = {
    dashboard: loadDashboard, konten: loadKonten, kalender: renderCalendar,
    akun: loadAkun, affiliate: loadAffiliate, tugas: loadTugas, connect: loadConnect,
  };
  loaders[name]?.().catch((e) => toast(e.message));
}

// ---------- Dashboard ----------
async function loadDashboard() {
  const s = await api("GET", "/api/analytics/summary");
  const byStatus = s.content_by_status || {};
  const totalContent = Object.values(byStatus).reduce((a, b) => a + b, 0);
  $("#stat-cards").innerHTML = [
    ["Akun", s.accounts],
    ["Konten", totalContent],
    ["Published", byStatus.published || 0],
    ["Klik link", s.link_clicks],
    ["Konversi", s.conversions],
    ["Komisi (confirmed)", Number(s.confirmed_commission).toLocaleString("id-ID")],
  ].map(([lbl, num]) => `<div class="card"><div class="num">${num}</div><div class="lbl">${lbl}</div></div>`).join("");

  contents = await api("GET", "/api/content");
  accounts = await api("GET", "/api/accounts");
  const accName = (id) => accounts.find((a) => a.id === id)?.handle || id;
  $("#recent-content").innerHTML = contents.slice(0, 8).map((c) => `
    <tr><td>${esc(c.title || c.id)}</td><td>${esc(accName(c.account_id))}</td>
    <td>${badge(c.status)}</td><td>${fmtTs(c.scheduled_at)}</td></tr>`).join("")
    || `<tr><td colspan="4" class="muted">Belum ada konten.</td></tr>`;
}

// ---------- Konten ----------
async function loadKonten() {
  [contents, accounts] = await Promise.all([
    api("GET", "/api/content"),
    api("GET", "/api/accounts"),
  ]);
  $("#c-account").innerHTML = accounts.map((a) =>
    `<option value="${a.id}">${esc(a.platform)} · ${esc(a.handle)}</option>`).join("")
    || `<option value="">— belum ada akun, tambah dulu —</option>`;

  $("#content-table").innerHTML = contents.map((c) => {
    const acc = accounts.find((a) => a.id === c.account_id);
    return `<tr>
      <td>${esc(c.title || c.id)}<div class="muted" style="font-size:.78rem">${esc(c.caption.slice(0, 80))}</div></td>
      <td>${esc(acc ? acc.handle : c.account_id)}</td>
      <td>${esc(c.kind)}</td>
      <td>${badge(c.status)}</td>
      <td>${fmtTs(c.scheduled_at)}</td>
      <td class="row">
        ${c.status !== "approved" && c.status !== "published" ? `<button class="btn small secondary" data-approve="${c.id}">Setujui</button>` : ""}
        ${c.status === "approved" ? `<button class="btn small" data-schedule="${c.id}">Jadwalkan +1h</button>` : ""}
      </td>
    </tr>`;
  }).join("") || `<tr><td colspan="6" class="muted">Belum ada konten.</td></tr>`;

  $$("[data-approve]").forEach((b) => b.addEventListener("click", () => setStatus(b.dataset.approve, "approved")));
  $$("[data-schedule]").forEach((b) => b.addEventListener("click", () => setStatus(b.dataset.schedule, "scheduled", Math.floor(Date.now() / 1000) + 3600)));
}

async function setStatus(id, status, scheduledAt) {
  const c = contents.find((x) => x.id === id);
  if (!c) return;
  const body = { ...c, status, scheduled_at: scheduledAt ?? c.scheduled_at };
  delete body.created_at; delete body.updated_at;
  try {
    await api("PATCH", `/api/content/${id}`, body);
    toast(`Status → ${status}`, false);
    loadKonten();
  } catch (e) { toast(e.message); }
}

$("#content-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const schedule = $("#c-schedule").value;
  try {
    await api("POST", "/api/content", {
      account_id: $("#c-account").value,
      kind: $("#c-kind").value,
      title: $("#c-title").value.trim(),
      caption: $("#c-caption").value,
      hashtags: $("#c-hashtags").value.trim(),
      status: $("#c-status").value,
      scheduled_at: schedule ? Math.floor(new Date(schedule).getTime() / 1000) : null,
    });
    toast("Konten tersimpan", false);
    e.target.reset();
    loadKonten();
  } catch (err) { toast(err.message); }
});

// ---------- Kalender ----------
let calDate = new Date();

async function renderCalendar() {
  const y = calDate.getFullYear(), m = calDate.getMonth();
  $("#cal-label").textContent = calDate.toLocaleDateString("id-ID", { month: "long", year: "numeric" });
  const first = new Date(y, m, 1), last = new Date(y, m + 1, 0);
  const from = Math.floor(new Date(y, m, 1 - first.getDay()).getTime() / 1000);
  const to = Math.floor(new Date(y, m + 1, 6 - last.getDay() + 1).getTime() / 1000);
  const items = await api("GET", `/api/calendar?from=${from}&to=${to}`);

  const days = ["Min", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab"];
  let html = days.map((d) => `<div class="dow">${d}</div>`).join("");
  const today = new Date();
  for (let i = 0; i < 42; i++) {
    const d = new Date(y, m, 1 - first.getDay() + i);
    const dim = d.getMonth() !== m ? " dim" : "";
    const isToday = d.toDateString() === today.toDateString() ? " today" : "";
    const dayItems = items.filter((c) => new Date(c.scheduled_at * 1000).toDateString() === d.toDateString());
    html += `<div class="cal-cell${dim}${isToday}">
      <div class="d">${d.getDate()}</div>
      ${dayItems.map((c) => `<div class="cal-item" title="${esc(c.title)}">${esc(c.title || c.id)}</div>`).join("")}
    </div>`;
  }
  $("#cal-grid").innerHTML = html;
}
$("#cal-prev").addEventListener("click", () => { calDate.setMonth(calDate.getMonth() - 1); renderCalendar().catch((e) => toast(e.message)); });
$("#cal-next").addEventListener("click", () => { calDate.setMonth(calDate.getMonth() + 1); renderCalendar().catch((e) => toast(e.message)); });

// ---------- Akun ----------
async function loadAkun() {
  accounts = await api("GET", "/api/accounts");
  $("#account-table").innerHTML = accounts.map((a) => `
    <tr><td>${esc(a.platform)}</td><td>${esc(a.handle)}</td><td>${esc(a.brand)}</td>
    <td>${badge(a.status)}</td></tr>`).join("")
    || `<tr><td colspan="4" class="muted">Belum ada akun.</td></tr>`;
}

$("#account-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  try {
    await api("POST", "/api/accounts", {
      platform: $("#a-platform").value,
      handle: $("#a-handle").value.trim(),
      display_name: $("#a-display").value.trim(),
      brand: $("#a-brand").value.trim(),
    });
    toast("Akun tersimpan", false);
    e.target.reset();
    loadAkun();
  } catch (err) { toast(err.message); }
});

// ---------- Affiliate ----------
async function loadAffiliate() {
  [links, contents, accounts] = await Promise.all([
    api("GET", "/api/affiliate/links"),
    api("GET", "/api/content"),
    api("GET", "/api/accounts"),
  ]);
  const stats = await Promise.all(links.map((l) =>
    api("GET", `/api/affiliate/links/${l.id}/stats`).catch(() => ({ clicks: 0, conversions: 0, confirmed_commission: 0 }))));

  $("#link-table").innerHTML = links.map((l, i) => `
    <tr>
      <td>${esc(l.label || l.id)}</td>
      <td><a class="mono" href="/l/${esc(l.code)}" target="_blank">/l/${esc(l.code)}</a></td>
      <td class="mono" style="max-width:220px;overflow:hidden;text-overflow:ellipsis">${esc(l.target_url)}</td>
      <td>${stats[i].clicks}</td><td>${stats[i].conversions}</td>
      <td>${Number(stats[i].confirmed_commission).toLocaleString("id-ID")}</td>
    </tr>`).join("") || `<tr><td colspan="6" class="muted">Belum ada link.</td></tr>`;

  $("#v-link").innerHTML = links.map((l) =>
    `<option value="${l.id}">${esc(l.label || l.code)}</option>`).join("")
    || `<option value="">— belum ada link —</option>`;

  const convs = await api("GET", "/api/conversions");
  $("#conversion-table").innerHTML = convs.map((v) => `
    <tr><td>${fmtTs(v.ts)}</td>
    <td>${esc(links.find((l) => l.id === v.link_id)?.label || v.link_id || "—")}</td>
    <td>${esc(v.kind)}</td><td>${Number(v.amount).toLocaleString("id-ID")}</td>
    <td>${Number(v.commission).toLocaleString("id-ID")}</td><td>${badge(v.status)}</td></tr>`).join("")
    || `<tr><td colspan="6" class="muted">Belum ada konversi.</td></tr>`;
}

$("#link-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  try {
    const body = {
      target_url: $("#l-url").value.trim(),
      label: $("#l-label").value.trim(),
    };
    const code = $("#l-code").value.trim();
    if (code) body.code = code;
    await api("POST", "/api/affiliate/links", body);
    toast("Link dibuat", false);
    e.target.reset();
    loadAffiliate();
  } catch (err) { toast(err.message); }
});

$("#conversion-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  try {
    await api("POST", "/api/conversions", {
      link_id: $("#v-link").value || null,
      kind: $("#v-kind").value,
      amount: Number($("#v-amount").value) || 0,
      commission: Number($("#v-commission").value) || 0,
      status: $("#v-status").value,
      note: $("#v-note").value.trim(),
    });
    toast("Konversi tercatat", false);
    e.target.reset();
    loadAffiliate();
  } catch (err) { toast(err.message); }
});

// ---------- Tugas Muse ----------
let profileSkills = [];

async function loadSkills() {
  try {
    const r = await fetch("/api/profile");
    const d = await r.json();
    const profile = d.ok ? d.result : null;
    profileSkills = (profile && profile.skills) || [];
    $("#skills-panel").hidden = profileSkills.length === 0;
    $("#skill-list").innerHTML = profileSkills.map((s) =>
      `<button class="btn secondary small" data-skill="${esc(s.id)}">${esc(s.name)}</button>`).join("");
    $$("[data-skill]").forEach((b) => b.addEventListener("click", () => {
      const s = profileSkills.find((x) => x.id === b.dataset.skill);
      if (!s) return;
      $("#t-title").value = s.name;
      $("#t-brief").value = s.brief;
      $("#t-title").focus();
      toast(`Skill "${s.name}" dimuat ke form tugas`, false);
    }));
  } catch (e) { /* profil belum ada */ }
}

async function loadTugas() {
  loadSkills();
  const tasks = await api("GET", "/api/tasks");
  $("#task-table").innerHTML = tasks.map((t) => `
    <tr>
      <td>${esc(t.title)}<div class="muted" style="font-size:.78rem">${esc((t.brief || "").slice(0, 90))}</div></td>
      <td>${esc(t.kind)}</td><td>${badge(t.status)}</td><td>${fmtTs(t.created_at)}</td>
      <td class="row">
        ${t.status === "pending" ? `<button class="btn small secondary" data-claim="${t.id}">Klaim</button>` : ""}
        ${t.status !== "done" && t.status !== "failed" ? `
          <button class="btn small" data-done="${t.id}">Selesai</button>
          <button class="btn small danger" data-fail="${t.id}">Gagal</button>` : ""}
      </td>
    </tr>`).join("") || `<tr><td colspan="5" class="muted">Belum ada tugas.</td></tr>`;

  $$("[data-claim]").forEach((b) => b.addEventListener("click", async () => {
    try { await api("PATCH", `/api/tasks/${b.dataset.claim}`, { status: "in_progress" }); loadTugas(); }
    catch (e) { toast(e.message); }
  }));
  $$("[data-done]").forEach((b) => b.addEventListener("click", () => completeTask(b.dataset.done, "done")));
  $$("[data-fail]").forEach((b) => b.addEventListener("click", () => completeTask(b.dataset.fail, "failed")));
}

async function completeTask(id, status) {
  const result = prompt(status === "done" ? "Ringkasan hasil:" : "Alasan gagal:");
  if (result === null) return;
  try {
    await api("POST", `/api/tasks/${id}/complete`, { status, result });
    toast(status === "done" ? "Tugas selesai" : "Tugas ditandai gagal", false);
    loadTugas();
  } catch (e) { toast(e.message); }
}

$("#task-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  try {
    await api("POST", "/api/tasks", {
      kind: $("#t-kind").value,
      title: $("#t-title").value.trim(),
      brief: $("#t-brief").value,
    });
    toast("Tugas dibuat — brief muncul di worker/inbox", false);
    e.target.reset();
    loadTugas();
  } catch (err) { toast(err.message); }
});

// ---------- Connect Muse (agent token) ----------
function connectSnippet(token) {
  const t = token || "<token-dari-tombol-generate>";
  return [
    `export VO_URL="${location.origin}"`,
    `export VO_TOKEN="${t}"`,
    ``,
    `# contoh: lihat tugas pending, klaim, selesaikan`,
    `python worker/scripts/task.py list --status pending`,
    `python worker/scripts/task.py claim --task-id <id>`,
    `python worker/scripts/task.py complete --task-id <id> --status done \\`,
    `  --result-file worker/outbox/<user>/<id>/report.md`,
  ].join("\n");
}

async function loadConnect() {
  $("#connect-snippet").textContent = connectSnippet(null);
  const tokens = await api("GET", "/api/agent-tokens");
  $("#token-table").innerHTML = tokens.map((t) => {
    const active = !t.revoked_at;
    return `<tr>
      <td>${esc(t.label || "—")}</td>
      <td class="mono">${esc(t.prefix)}…</td>
      <td>${fmtTs(t.created_at)}</td>
      <td>${fmtTs(t.last_used_at)}</td>
      <td>${active ? badge("done") : `<span class="badge err">dicabut</span>`}</td>
      <td class="row">${active ? `<button class="btn small danger" data-revoke="${t.id}">Cabut</button>` : ""}</td>
    </tr>`;
  }).join("") || `<tr><td colspan="6" class="muted">Belum ada token. Generate di atas.</td></tr>`;

  $$("[data-revoke]").forEach((b) => b.addEventListener("click", async () => {
    if (!confirm("Cabut token ini? Muse yang memakainya akan langsung kehilangan akses.")) return;
    try {
      await api("POST", `/api/agent-tokens/${b.dataset.revoke}/revoke`);
      toast("Token dicabut", false);
      loadConnect();
    } catch (e) { toast(e.message); }
  }));
}

$("#token-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  try {
    const r = await api("POST", "/api/agent-tokens", { label: $("#tok-label").value.trim() });
    $("#tok-value").value = r.token;
    $("#token-new").hidden = false;
    $("#connect-snippet").textContent = connectSnippet(r.token);
    $("#tok-label").value = "";
    toast("Token dibuat — salin sekarang, hanya muncul sekali", false);
    loadConnect();
  } catch (err) { toast(err.message); }
});

$("#tok-copy").addEventListener("click", async () => {
  const v = $("#tok-value").value;
  try { await navigator.clipboard.writeText(v); toast("Token disalin", false); }
  catch { $("#tok-value").select(); document.execCommand("copy"); toast("Token disalin", false); }
});

// ---------- Init ----------
(async function init() {
  try {
    me = await api("GET", "/api/auth/me");
    $("#username").textContent = me.username;
    $("#role").textContent = me.role;
    await loadDashboard();
  } catch (e) {
    if (e.message !== "belum login") toast(e.message);
  }
})();

$("#logout").addEventListener("click", async () => {
  try { await api("POST", "/api/auth/logout"); } catch (e) { /* abaikan */ }
  location.href = "/login.html";
});
