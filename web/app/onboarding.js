/* Onboarding — pilih template (brand/affiliate/creator) -> agent & skill Muse */
"use strict";
const $ = (s) => document.querySelector(s);
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

function toast(msg, isErr = true) {
  const t = $("#toast");
  t.textContent = msg;
  t.className = isErr ? "err" : "";
  t.style.display = "block";
  setTimeout(() => (t.style.display = "none"), 4200);
}

async function api(method, path, body) {
  const opts = { method, headers: {} };
  if (body !== undefined) {
    opts.headers["Content-Type"] = "application/json";
    opts.body = JSON.stringify(body);
  }
  const r = await fetch(path, opts);
  if (r.status === 401) { location.href = "/login.html"; throw new Error("belum login"); }
  const data = await r.json();
  if (!data.ok) throw new Error(data.error || "gagal");
  return data.result;
}

const selectedTemplates = new Set();
const selectedPlatforms = new Set();

// Deskripsi agent & skill per template (untuk preview di form)
const PREVIEW = {
  brand: { agents: "🎯 Brand Manager · 🎨 Content Creator · 📤 Publisher · 📊 Analyst" },
  affiliate: { agents: "🔗 Affilo · 🎨 Content Creator · 📤 Publisher · 📊 Analyst" },
  creator: { agents: "🎨 Content Creator · 🎬 Editor · 📤 Publisher · 📊 Analyst" },
};

async function init() {
  let catalog, profile;
  try {
    [catalog, profile] = await Promise.all([
      api("GET", "/api/profile/catalog"),
      api("GET", "/api/profile").catch(() => null),
    ]);
  } catch (e) { toast(e.message); return; }

  // Kartu template (+ skill pack terpasang per template)
  const packs = catalog.packs || {};
  $("#template-list").innerHTML = catalog.templates.map((t) => {
    const tp = packs[t.id] || [];
    const chips = tp.slice(0, 10)
      .map((p) => `<span class="badge" style="font-size:.72rem">${esc(p.name)}</span>`).join("");
    const more = tp.length > 10 ? `<span class="badge" style="font-size:.72rem">+${tp.length - 10} lagi</span>` : "";
    return `
    <label class="card" style="cursor:pointer;padding:.85rem 1rem" data-tpl-card="${esc(t.id)}">
      <div class="row" style="justify-content:space-between">
        <b>${esc(t.name)}</b>
        <input type="checkbox" data-tpl="${esc(t.id)}" style="width:auto">
      </div>
      <div class="muted" style="font-size:.82rem">${esc(t.desc)}</div>
      <div class="muted" style="font-size:.78rem;margin-top:.35rem">Agent: ${PREVIEW[t.id] ? PREVIEW[t.id].agents : ""}</div>
      <div class="row" style="margin-top:.5rem;gap:.3rem">${chips}${more}</div>
    </label>`;
  }).join("");

  // Platform
  $("#platform-list").innerHTML = catalog.platforms.map((p) => `
    <label class="badge" style="cursor:pointer;padding:.45rem .9rem;font-size:.85rem">
      <input type="checkbox" data-plat="${esc(p)}" style="width:auto"> ${esc(p)}
    </label>`).join("");

  // Prefill bila profil sudah ada (mode edit)
  if (profile) {
    $("#o-office").value = profile.office_name || "";
    $("#o-brand").value = profile.brand_name || "";
    (profile.templates || []).forEach((t) => selectedTemplates.add(t));
    (profile.platforms || []).forEach((p) => selectedPlatforms.add(p));
    document.querySelectorAll("[data-tpl]").forEach((c) => (c.checked = selectedTemplates.has(c.dataset.tpl)));
    document.querySelectorAll("[data-plat]").forEach((c) => (c.checked = selectedPlatforms.has(c.dataset.plat)));
  }

  document.querySelectorAll("[data-tpl]").forEach((c) =>
    c.addEventListener("change", () => {
      c.checked ? selectedTemplates.add(c.dataset.tpl) : selectedTemplates.delete(c.dataset.tpl);
    }));
  document.querySelectorAll("[data-plat]").forEach((c) =>
    c.addEventListener("change", () => {
      c.checked ? selectedPlatforms.add(c.dataset.plat) : selectedPlatforms.delete(c.dataset.plat);
    }));
}

$("#onboard-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  if (selectedTemplates.size === 0) return toast("Pilih minimal satu template");
  if (selectedPlatforms.size === 0) return toast("Pilih minimal satu platform");
  try {
    await api("POST", "/api/profile", {
      templates: [...selectedTemplates],
      platforms: [...selectedPlatforms],
      office_name: $("#o-office").value.trim(),
      brand_name: $("#o-brand").value.trim(),
    });
    toast("Profil tersimpan!", false);
    setTimeout(() => (location.href = "/"), 600);
  } catch (err) { toast(err.message); }
});

init();
