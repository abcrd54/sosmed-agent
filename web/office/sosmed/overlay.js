/* Sosmed overlay — setup/admin sosmed-agent sebagai panel DI DALAM pixel office.
 * Self-contained (namespace sm*), memanggil /api/* yang sama dengan dashboard.
 * Tidak menyentuh game.js / kode MVO. Dimuat dari index.html (defer). */
(function () {
  "use strict";
  if (window.__smOverlay) return;
  window.__smOverlay = true;

  // ---------- API + helper ----------
  async function api(method, path, body) {
    const opts = { method, headers: {}, credentials: "same-origin" };
    if (body !== undefined) {
      opts.headers["Content-Type"] = "application/json";
      opts.body = JSON.stringify(body);
    }
    const r = await fetch(path, opts);
    if (r.status === 401) { location.href = "/login.html?next=" + encodeURIComponent(location.pathname); throw new Error("belum login"); }
    const data = await r.json();
    if (!data.ok) throw new Error(data.error || "permintaan gagal");
    return data.result;
  }
  const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const fmtTs = (ts) => (ts ? new Date(ts * 1000).toLocaleString("id-ID", { dateStyle: "medium", timeStyle: "short" }) : "—");
  const B = { draft: "", in_review: "warn", approved: "info", scheduled: "info", publishing: "warn", published: "ok", failed: "err", pending: "warn", in_progress: "info", done: "ok", active: "ok" };
  const badge = (s) => `<span class="sm-badge ${B[s] || ""}">${esc(s)}</span>`;
  const el = (html) => { const t = document.createElement("template"); t.innerHTML = html.trim(); return t.content.firstElementChild; };

  let toastEl;
  function toast(msg, isErr = true) {
    toastEl.textContent = msg;
    toastEl.className = "sm-toast show" + (isErr ? " err" : "");
    clearTimeout(toast._t); toast._t = setTimeout(() => (toastEl.className = "sm-toast"), 4000);
  }

  // ---------- shell ----------
  let root, overlay, bodyEl, navEl, whoEl, wsSel, loaded = false, current = "dashboard";
  const state = { accounts: [], contents: [], links: [], workspaceId: null };

  function buildShell() {
    root = el(`<div class="sm-root"></div>`);
    const launch = el(`<button class="sm-launch" title="Kelola sosmed-agent">⚙ Setup Sosmed</button>`);
    launch.addEventListener("click", open);
    overlay = el(`
      <div class="sm-overlay" role="dialog" aria-modal="true">
        <div class="sm-modal">
          <div class="sm-head">
            <div class="sm-brand">Office <span>Agent</span></div>
            <select class="sm-ws" title="Project aktif"></select>
            <div class="sm-who"></div>
            <button class="sm-x" title="Tutup (Esc)">&times;</button>
          </div>
          <nav class="sm-nav"></nav>
          <div class="sm-body"></div>
        </div>
      </div>`);
    navEl = overlay.querySelector(".sm-nav");
    bodyEl = overlay.querySelector(".sm-body");
    whoEl = overlay.querySelector(".sm-who");
    wsSel = overlay.querySelector(".sm-ws");
    wsSel.addEventListener("change", async () => {
      const v = wsSel.value;
      if (v === "__new__") { location.href = "/onboarding.html"; return; }
      try {
        await api("POST", `/api/workspaces/${v}/activate`);
        // Ganti project = ganti kantor: reload supaya kanvas office ikut berganti.
        location.reload();
      } catch (e) { toast(e.message); }
    });
    overlay.querySelector(".sm-x").addEventListener("click", close);
    overlay.addEventListener("mousedown", (e) => { if (e.target === overlay) close(); });
    document.addEventListener("keydown", (e) => { if (e.key === "Escape" && overlay.classList.contains("open")) close(); });
    toastEl = el(`<div class="sm-toast"></div>`);
    PANELS.forEach((p) => {
      const b = el(`<button data-p="${p.id}">${esc(p.label)}</button>`);
      b.addEventListener("click", () => go(p.id));
      navEl.appendChild(b);
    });
    root.append(launch, overlay, toastEl);
    document.body.appendChild(root);
  }

  async function open() {
    overlay.classList.add("open");
    if (!loaded) {
      try { const me = await api("GET", "/api/auth/me"); whoEl.textContent = `${me.username} · ${me.role}`; loaded = true; }
      catch (e) { if (e.message !== "belum login") toast(e.message); return; }
    }
    try { await loadWorkspaces(); } catch (e) { toast(e.message); }
    go(current);
  }

  async function loadWorkspaces() {
    const [list, active] = await Promise.all([
      api("GET", "/api/workspaces"),
      api("GET", "/api/workspaces/active").catch(() => null),
    ]);
    state.workspaceId = (active && active.id) || (list[0] && list[0].id) || null;
    wsSel.innerHTML =
      list.map((w) => `<option value="${esc(w.id)}">${esc(w.name)}</option>`).join("") +
      `<option value="__new__">+ Project baru…</option>`;
    if (state.workspaceId) wsSel.value = state.workspaceId;
  }
  function close() { overlay.classList.remove("open"); }

  function go(id) {
    current = id;
    navEl.querySelectorAll("button").forEach((b) => b.classList.toggle("active", b.dataset.p === id));
    const p = PANELS.find((x) => x.id === id);
    bodyEl.innerHTML = `<div class="sm-muted">Memuat…</div>`;
    Promise.resolve().then(() => p.render()).catch((e) => { bodyEl.innerHTML = ""; toast(e.message); });
  }

  const accName = (id) => state.accounts.find((a) => a.id === id)?.handle || id;

  // ---------- panels ----------
  const PANELS = [
    { id: "dashboard", label: "📊 Ringkasan", render: renderDashboard },
    { id: "akun", label: "👤 Akun", render: renderAkun },
    { id: "konten", label: "📝 Konten", render: renderKonten },
    { id: "kalender", label: "📅 Kalender", render: renderKalender },
    { id: "affiliate", label: "🔗 Affiliate", render: renderAffiliate },
    { id: "tugas", label: "🤖 Tugas Muse", render: renderTugas },
    { id: "connect", label: "🔌 Connect Muse", render: renderConnect },
  ];

  async function renderDashboard() {
    const s = await api("GET", "/api/analytics/summary");
    const byStatus = s.content_by_status || {};
    const total = Object.values(byStatus).reduce((a, b) => a + b, 0);
    const stats = [["Akun", s.accounts], ["Konten", total], ["Published", byStatus.published || 0],
      ["Klik link", s.link_clicks], ["Konversi", s.conversions], ["Komisi", Number(s.confirmed_commission).toLocaleString("id-ID")]];
    state.contents = await api("GET", "/api/content");
    state.accounts = await api("GET", "/api/accounts");
    bodyEl.innerHTML = `
      <h2>Ringkasan</h2><p class="sm-sub">Status kerja kantor kamu.</p>
      <div class="sm-cards">${stats.map(([l, n]) => `<div class="sm-stat"><div class="n">${n}</div><div class="l">${l}</div></div>`).join("")}</div>
      <div class="sm-card"><h3>Konten terbaru</h3><table class="sm-table">
        <thead><tr><th>Judul</th><th>Akun</th><th>Status</th><th>Jadwal</th></tr></thead>
        <tbody>${state.contents.slice(0, 8).map((c) => `<tr><td>${esc(c.title || c.id)}</td><td>${esc(accName(c.account_id))}</td><td>${badge(c.status)}</td><td>${fmtTs(c.scheduled_at)}</td></tr>`).join("") || `<tr><td colspan="4" class="sm-muted">Belum ada konten.</td></tr>`}</tbody>
      </table></div>`;
  }

  async function renderAkun() {
    state.accounts = await api("GET", "/api/accounts");
    bodyEl.innerHTML = `
      <h2>Akun</h2><p class="sm-sub">Akun sosmed yang kamu kelola.</p>
      <div class="sm-card"><h3>Tambah akun</h3>
        <form class="sm-grid" id="sm-acc-form">
          <div class="sm-field"><label>Platform</label><select name="platform">${["instagram","tiktok","youtube","facebook","threads"].map((p) => `<option value="${p}">${p}</option>`).join("")}</select></div>
          <div class="sm-field"><label>Handle</label><input name="handle" placeholder="@akun" required></div>
          <div class="sm-field"><label>Nama tampilan</label><input name="display_name" placeholder="opsional"></div>
          <div class="sm-field"><label>Brand</label><input name="brand" placeholder="opsional"></div>
          <div class="sm-field wide"><button class="sm-btn" type="submit">Simpan akun</button></div>
        </form></div>
      <div class="sm-card"><h3>Daftar akun</h3><table class="sm-table">
        <thead><tr><th>Platform</th><th>Handle</th><th>Brand</th><th>Status</th></tr></thead>
        <tbody>${state.accounts.map((a) => `<tr><td>${esc(a.platform)}</td><td>${esc(a.handle)}</td><td>${esc(a.brand)}</td><td>${badge(a.status)}</td></tr>`).join("") || `<tr><td colspan="4" class="sm-muted">Belum ada akun.</td></tr>`}</tbody>
      </table></div>`;
    bodyEl.querySelector("#sm-acc-form").addEventListener("submit", async (e) => {
      e.preventDefault(); const f = e.target;
      try {
        await api("POST", "/api/accounts", { platform: f.platform.value, handle: f.handle.value.trim(), display_name: f.display_name.value.trim(), brand: f.brand.value.trim() });
        toast("Akun tersimpan", false); renderAkun();
      } catch (err) { toast(err.message); }
    });
  }

  async function renderKonten() {
    [state.contents, state.accounts] = await Promise.all([api("GET", "/api/content"), api("GET", "/api/accounts")]);
    const accOpts = state.accounts.map((a) => `<option value="${a.id}">${esc(a.platform)} · ${esc(a.handle)}</option>`).join("") || `<option value="">— tambah akun dulu —</option>`;
    bodyEl.innerHTML = `
      <h2>Konten</h2><p class="sm-sub">Buat & kelola konten; setujui lalu jadwalkan.</p>
      <div class="sm-card"><h3>Buat konten</h3>
        <form class="sm-grid" id="sm-con-form">
          <div class="sm-field"><label>Akun</label><select name="account_id">${accOpts}</select></div>
          <div class="sm-field"><label>Jenis</label><select name="kind">${["image","video","carousel","text","story","reel"].map((k) => `<option>${k}</option>`).join("")}</select></div>
          <div class="sm-field"><label>Judul</label><input name="title" placeholder="judul"></div>
          <div class="sm-field"><label>Status</label><select name="status">${["draft","in_review","approved","scheduled"].map((s) => `<option>${s}</option>`).join("")}</select></div>
          <div class="sm-field wide"><label>Caption</label><textarea name="caption"></textarea></div>
          <div class="sm-field"><label>Hashtags</label><input name="hashtags" placeholder="#a #b"></div>
          <div class="sm-field"><label>Jadwal</label><input type="datetime-local" name="schedule"></div>
          <div class="sm-field wide"><button class="sm-btn" type="submit">Simpan konten</button></div>
        </form></div>
      <div class="sm-card"><h3>Daftar konten</h3><table class="sm-table">
        <thead><tr><th>Judul</th><th>Akun</th><th>Jenis</th><th>Status</th><th>Jadwal</th><th></th></tr></thead>
        <tbody>${state.contents.map((c) => {
          const acc = state.accounts.find((a) => a.id === c.account_id);
          return `<tr><td>${esc(c.title || c.id)}<div class="sm-muted" style="font-size:.76rem">${esc((c.caption || "").slice(0, 70))}</div></td>
            <td>${esc(acc ? acc.handle : c.account_id)}</td><td>${esc(c.kind)}</td><td>${badge(c.status)}</td><td>${fmtTs(c.scheduled_at)}</td>
            <td class="sm-row">${c.status !== "approved" && c.status !== "published" ? `<button class="sm-btn small secondary" data-approve="${c.id}">Setujui</button>` : ""}${c.status === "approved" ? `<button class="sm-btn small" data-schedule="${c.id}">Jadwalkan +1j</button>` : ""}</td></tr>`;
        }).join("") || `<tr><td colspan="6" class="sm-muted">Belum ada konten.</td></tr>`}</tbody>
      </table></div>`;
    bodyEl.querySelector("#sm-con-form").addEventListener("submit", async (e) => {
      e.preventDefault(); const f = e.target;
      try {
        await api("POST", "/api/content", { account_id: f.account_id.value, kind: f.kind.value, title: f.title.value.trim(), caption: f.caption.value, hashtags: f.hashtags.value.trim(), status: f.status.value, scheduled_at: f.schedule.value ? Math.floor(new Date(f.schedule.value).getTime() / 1000) : null });
        toast("Konten tersimpan", false); renderKonten();
      } catch (err) { toast(err.message); }
    });
    const setStatus = async (id, status, sched) => {
      const c = state.contents.find((x) => x.id === id); if (!c) return;
      const body = { ...c, status, scheduled_at: sched ?? c.scheduled_at }; delete body.created_at; delete body.updated_at;
      try { await api("PATCH", `/api/content/${id}`, body); toast(`Status → ${status}`, false); renderKonten(); } catch (e) { toast(e.message); }
    };
    bodyEl.querySelectorAll("[data-approve]").forEach((b) => b.addEventListener("click", () => setStatus(b.dataset.approve, "approved")));
    bodyEl.querySelectorAll("[data-schedule]").forEach((b) => b.addEventListener("click", () => setStatus(b.dataset.schedule, "scheduled", Math.floor(Date.now() / 1000) + 3600)));
  }

  let calDate = new Date();
  async function renderKalender() {
    const y = calDate.getFullYear(), m = calDate.getMonth();
    const first = new Date(y, m, 1), last = new Date(y, m + 1, 0);
    const from = Math.floor(new Date(y, m, 1 - first.getDay()).getTime() / 1000);
    const to = Math.floor(new Date(y, m + 1, 6 - last.getDay() + 1).getTime() / 1000);
    const items = await api("GET", `/api/calendar?from=${from}&to=${to}`);
    const dows = ["Min", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab"];
    const today = new Date();
    let cells = dows.map((d) => `<div class="sm-muted" style="text-align:center;font-size:.74rem">${d}</div>`).join("");
    for (let i = 0; i < 42; i++) {
      const d = new Date(y, m, 1 - first.getDay() + i);
      const dim = d.getMonth() !== m ? "opacity:.4;" : "";
      const tod = d.toDateString() === today.toDateString() ? "outline:1.5px solid var(--sm-accent);" : "";
      const di = items.filter((c) => new Date(c.scheduled_at * 1000).toDateString() === d.toDateString());
      cells += `<div style="min-height:70px;background:var(--sm-panel2);border:1px solid var(--sm-line);border-radius:7px;padding:.3rem;font-size:.74rem;${dim}${tod}">
        <div class="sm-muted" style="font-weight:650">${d.getDate()}</div>
        ${di.map((c) => `<div title="${esc(c.title)}" style="margin-top:.2rem;padding:.12rem .3rem;border-radius:5px;background:rgba(108,140,255,.22);white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${esc(c.title || c.id)}</div>`).join("")}
      </div>`;
    }
    bodyEl.innerHTML = `
      <h2>Kalender editorial</h2>
      <div class="sm-row" style="margin-bottom:.8rem"><button class="sm-btn small secondary" id="sm-cal-prev">‹</button>
        <b id="sm-cal-label">${calDate.toLocaleDateString("id-ID", { month: "long", year: "numeric" })}</b>
        <button class="sm-btn small secondary" id="sm-cal-next">›</button></div>
      <div style="display:grid;grid-template-columns:repeat(7,1fr);gap:5px">${cells}</div>`;
    bodyEl.querySelector("#sm-cal-prev").addEventListener("click", () => { calDate.setMonth(m - 1); renderKalender(); });
    bodyEl.querySelector("#sm-cal-next").addEventListener("click", () => { calDate.setMonth(m + 1); renderKalender(); });
  }

  async function renderAffiliate() {
    [state.links, state.contents, state.accounts] = await Promise.all([api("GET", "/api/affiliate/links"), api("GET", "/api/content"), api("GET", "/api/accounts")]);
    const stats = await Promise.all(state.links.map((l) => api("GET", `/api/affiliate/links/${l.id}/stats`).catch(() => ({ clicks: 0, conversions: 0, confirmed_commission: 0 }))));
    const convs = await api("GET", "/api/conversions");
    bodyEl.innerHTML = `
      <h2>Affiliate</h2><p class="sm-sub">Link, klik, dan konversi.</p>
      <div class="sm-card"><h3>Buat link</h3>
        <form class="sm-grid" id="sm-link-form">
          <div class="sm-field"><label>Target URL</label><input name="target_url" placeholder="https://…" required></div>
          <div class="sm-field"><label>Label</label><input name="label"></div>
          <div class="sm-field"><label>Kode (opsional)</label><input name="code"></div>
          <div class="sm-field wide"><button class="sm-btn" type="submit">Buat link</button></div>
        </form></div>
      <div class="sm-card"><h3>Link</h3><table class="sm-table">
        <thead><tr><th>Label</th><th>Short</th><th>Target</th><th>Klik</th><th>Konv</th><th>Komisi</th></tr></thead>
        <tbody>${state.links.map((l, i) => `<tr><td>${esc(l.label || l.id)}</td><td><a class="sm-mono" href="/l/${esc(l.code)}" target="_blank">/l/${esc(l.code)}</a></td>
          <td class="sm-mono" style="max-width:180px;overflow:hidden;text-overflow:ellipsis">${esc(l.target_url)}</td><td>${stats[i].clicks}</td><td>${stats[i].conversions}</td><td>${Number(stats[i].confirmed_commission).toLocaleString("id-ID")}</td></tr>`).join("") || `<tr><td colspan="6" class="sm-muted">Belum ada link.</td></tr>`}</tbody>
      </table></div>
      <div class="sm-card"><h3>Catat konversi</h3>
        <form class="sm-grid" id="sm-conv-form">
          <div class="sm-field"><label>Link</label><select name="link_id">${state.links.map((l) => `<option value="${l.id}">${esc(l.label || l.code)}</option>`).join("") || `<option value="">— belum ada link —</option>`}</select></div>
          <div class="sm-field"><label>Jenis</label><select name="kind">${["sale","lead","signup"].map((k) => `<option>${k}</option>`).join("")}</select></div>
          <div class="sm-field"><label>Nominal</label><input name="amount" type="number" value="0"></div>
          <div class="sm-field"><label>Komisi</label><input name="commission" type="number" value="0"></div>
          <div class="sm-field"><label>Status</label><select name="status">${["pending","confirmed","rejected"].map((s) => `<option>${s}</option>`).join("")}</select></div>
          <div class="sm-field wide"><button class="sm-btn" type="submit">Catat konversi</button></div>
        </form></div>
      <div class="sm-card"><h3>Konversi</h3><table class="sm-table">
        <thead><tr><th>Waktu</th><th>Link</th><th>Jenis</th><th>Nominal</th><th>Komisi</th><th>Status</th></tr></thead>
        <tbody>${convs.map((v) => `<tr><td>${fmtTs(v.ts)}</td><td>${esc(state.links.find((l) => l.id === v.link_id)?.label || v.link_id || "—")}</td><td>${esc(v.kind)}</td><td>${Number(v.amount).toLocaleString("id-ID")}</td><td>${Number(v.commission).toLocaleString("id-ID")}</td><td>${badge(v.status)}</td></tr>`).join("") || `<tr><td colspan="6" class="sm-muted">Belum ada konversi.</td></tr>`}</tbody>
      </table></div>`;
    bodyEl.querySelector("#sm-link-form").addEventListener("submit", async (e) => {
      e.preventDefault(); const f = e.target;
      try { const body = { target_url: f.target_url.value.trim(), label: f.label.value.trim() }; if (f.code.value.trim()) body.code = f.code.value.trim();
        await api("POST", "/api/affiliate/links", body); toast("Link dibuat", false); renderAffiliate(); } catch (err) { toast(err.message); }
    });
    bodyEl.querySelector("#sm-conv-form").addEventListener("submit", async (e) => {
      e.preventDefault(); const f = e.target;
      try { await api("POST", "/api/conversions", { link_id: f.link_id.value || null, kind: f.kind.value, amount: Number(f.amount.value) || 0, commission: Number(f.commission.value) || 0, status: f.status.value });
        toast("Konversi tercatat", false); renderAffiliate(); } catch (err) { toast(err.message); }
    });
  }

  async function renderTugas() {
    const tasks = await api("GET", "/api/tasks?workspace_id=" + encodeURIComponent(state.workspaceId || ""));
    bodyEl.innerHTML = `
      <h2>Tugas Muse</h2><p class="sm-sub">Brief untuk Muse AI (muncul juga di worker/inbox).</p>
      <div class="sm-card"><h3>Buat tugas</h3>
        <form class="sm-grid" id="sm-task-form">
          <div class="sm-field"><label>Jenis</label><select name="kind">${["content","publish","analytics","affiliate","other"].map((k) => `<option>${k}</option>`).join("")}</select></div>
          <div class="sm-field"><label>Judul</label><input name="title" required></div>
          <div class="sm-field wide"><label>Brief</label><textarea name="brief"></textarea></div>
          <div class="sm-field wide"><button class="sm-btn" type="submit">Buat tugas</button></div>
        </form></div>
      <div class="sm-card"><h3>Daftar tugas</h3><table class="sm-table">
        <thead><tr><th>Judul</th><th>Jenis</th><th>Status</th><th>Dibuat</th><th></th></tr></thead>
        <tbody>${tasks.map((t) => `<tr><td>${esc(t.title)}<div class="sm-muted" style="font-size:.76rem">${esc((t.brief || "").slice(0, 80))}</div></td><td>${esc(t.kind)}</td><td>${badge(t.status)}</td><td>${fmtTs(t.created_at)}</td>
          <td class="sm-row">${t.status === "pending" ? `<button class="sm-btn small secondary" data-claim="${t.id}">Klaim</button>` : ""}${t.status !== "done" && t.status !== "failed" ? `<button class="sm-btn small" data-done="${t.id}">Selesai</button><button class="sm-btn small danger" data-fail="${t.id}">Gagal</button>` : ""}</td></tr>`).join("") || `<tr><td colspan="5" class="sm-muted">Belum ada tugas.</td></tr>`}</tbody>
      </table></div>`;
    bodyEl.querySelector("#sm-task-form").addEventListener("submit", async (e) => {
      e.preventDefault(); const f = e.target;
      try { await api("POST", "/api/tasks", { kind: f.kind.value, title: f.title.value.trim(), brief: f.brief.value, workspace_id: state.workspaceId }); toast("Tugas dibuat", false); renderTugas(); } catch (err) { toast(err.message); }
    });
    const complete = async (id, status) => { const result = prompt(status === "done" ? "Ringkasan hasil:" : "Alasan gagal:"); if (result === null) return;
      try { await api("POST", `/api/tasks/${id}/complete`, { status, result }); toast(status === "done" ? "Tugas selesai" : "Ditandai gagal", false); renderTugas(); } catch (e) { toast(e.message); } };
    bodyEl.querySelectorAll("[data-claim]").forEach((b) => b.addEventListener("click", async () => { try { await api("PATCH", `/api/tasks/${b.dataset.claim}`, { status: "in_progress" }); renderTugas(); } catch (e) { toast(e.message); } }));
    bodyEl.querySelectorAll("[data-done]").forEach((b) => b.addEventListener("click", () => complete(b.dataset.done, "done")));
    bodyEl.querySelectorAll("[data-fail]").forEach((b) => b.addEventListener("click", () => complete(b.dataset.fail, "failed")));
  }

  function connectSnippet(token) {
    const t = token || "<token-dari-tombol-generate>";
    return [`export VO_URL="${location.origin}"`, `export VO_TOKEN="${t}"`, ``, `# contoh: lihat tugas pending, klaim, selesaikan`,
      `python worker/scripts/task.py list --status pending`, `python worker/scripts/task.py claim --task-id <id>`,
      `python worker/scripts/task.py complete --task-id <id> --status done \\`, `  --result-file worker/outbox/<user>/<id>/report.md`].join("\n");
  }

  async function renderConnect() {
    const tokens = await api("GET", "/api/agent-tokens");
    bodyEl.innerHTML = `
      <h2>Connect Muse</h2><p class="sm-sub">Hubungkan Muse AI milikmu (otak di VM + WhatsApp sendiri) ke kantor ini. Muse pakai <b>agent token</b> — bukan password-mu. Panduan: <span class="sm-mono">docs/MUSE-CONNECT.md</span>.</p>
      <div class="sm-card"><h3>Buat agent token</h3>
        <form class="sm-grid" id="sm-tok-form">
          <div class="sm-field wide"><label>Label (untuk mengingat token ini)</label><input name="label" placeholder="mis. Muse VM utama"></div>
          <div class="sm-field wide"><button class="sm-btn" type="submit">Generate token</button></div>
        </form>
        <div id="sm-tok-new" hidden style="margin-top:.6rem">
          <label class="sm-muted" style="font-size:.78rem">Token baru — salin sekarang, hanya muncul sekali:</label>
          <div class="sm-row"><input id="sm-tok-val" class="sm-mono" readonly style="flex:1;background:var(--sm-panel2);color:var(--sm-text);border:1px solid var(--sm-line);border-radius:8px;padding:.5rem .65rem"><button class="sm-btn small" id="sm-tok-copy">Salin</button></div>
        </div>
      </div>
      <div class="sm-card"><h3>Cara menghubungkan</h3><p class="sm-muted" style="font-size:.85rem;margin:.1rem 0">Di mesin Muse, set environment lalu jalankan <span class="sm-mono">task.py</span>:</p><pre class="sm-code" id="sm-snippet"></pre></div>
      <div class="sm-card"><h3>Token aktif</h3><table class="sm-table">
        <thead><tr><th>Label</th><th>Prefix</th><th>Dibuat</th><th>Dipakai terakhir</th><th>Status</th><th></th></tr></thead>
        <tbody>${tokens.map((t) => { const active = !t.revoked_at; return `<tr><td>${esc(t.label || "—")}</td><td class="sm-mono">${esc(t.prefix)}…</td><td>${fmtTs(t.created_at)}</td><td>${fmtTs(t.last_used_at)}</td>
          <td>${active ? badge("active") : `<span class="sm-badge err">dicabut</span>`}</td><td class="sm-row">${active ? `<button class="sm-btn small danger" data-revoke="${t.id}">Cabut</button>` : ""}</td></tr>`; }).join("") || `<tr><td colspan="6" class="sm-muted">Belum ada token. Generate di atas.</td></tr>`}</tbody>
      </table></div>`;
    bodyEl.querySelector("#sm-snippet").textContent = connectSnippet(null);
    bodyEl.querySelector("#sm-tok-form").addEventListener("submit", async (e) => {
      e.preventDefault(); const f = e.target;
      try { const r = await api("POST", "/api/agent-tokens", { label: f.label.value.trim() });
        bodyEl.querySelector("#sm-tok-val").value = r.token; bodyEl.querySelector("#sm-tok-new").hidden = false;
        bodyEl.querySelector("#sm-snippet").textContent = connectSnippet(r.token); f.label.value = "";
        toast("Token dibuat — salin sekarang, hanya muncul sekali", false);
        const tbody = bodyEl.querySelector(".sm-table tbody"); // refresh tabel tanpa hapus snippet token baru
        const tokens2 = await api("GET", "/api/agent-tokens");
        tbody.innerHTML = tokens2.map((t) => { const active = !t.revoked_at; return `<tr><td>${esc(t.label || "—")}</td><td class="sm-mono">${esc(t.prefix)}…</td><td>${fmtTs(t.created_at)}</td><td>${fmtTs(t.last_used_at)}</td><td>${active ? badge("active") : `<span class="sm-badge err">dicabut</span>`}</td><td class="sm-row">${active ? `<button class="sm-btn small danger" data-revoke="${t.id}">Cabut</button>` : ""}</td></tr>`; }).join("");
        wireRevoke();
      } catch (err) { toast(err.message); }
    });
    bodyEl.querySelector("#sm-tok-copy").addEventListener("click", async () => {
      const v = bodyEl.querySelector("#sm-tok-val").value;
      try { await navigator.clipboard.writeText(v); toast("Token disalin", false); } catch { bodyEl.querySelector("#sm-tok-val").select(); document.execCommand("copy"); toast("Token disalin", false); }
    });
    function wireRevoke() {
      bodyEl.querySelectorAll("[data-revoke]").forEach((b) => b.addEventListener("click", async () => {
        if (!confirm("Cabut token ini? Muse yang memakainya langsung kehilangan akses.")) return;
        try { await api("POST", `/api/agent-tokens/${b.dataset.revoke}/revoke`); toast("Token dicabut", false); renderConnect(); } catch (e) { toast(e.message); }
      }));
    }
    wireRevoke();
  }

  // ---------- init ----------
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", buildShell);
  else buildShell();
})();
