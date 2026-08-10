<script lang="ts">
  import { onMount } from "svelte";
  import { api, getAdminToken, setAdminToken, type Source, type Session } from "../api";

  let session: Session = { is_admin: false };
  let sources: Source[] = [];
  let loading = true;
  let error: string | null = null;

  let path = "";
  let kind = "local";
  let label = "";
  let adding = false;
  let scanMsg: string | null = null;
  let tokenInput = "";
  let scrapingAll = false;
  let activeScan: number | "all" | null = null;

  function friendlyError(err: unknown): string {
    const msg = (err as Error).message ?? "Request failed";
    if (msg.includes("source path already added")) return "This source is already added.";
    return msg;
  }

  async function load(showLoading = true) {
    if (showLoading) loading = true;
    try {
      const [s, list] = await Promise.all([api.session(), api.sources.list().catch(() => [])]);
      session = s;
      if (s.is_admin) sources = list as Source[];
    } catch (e) {
      error = friendlyError(e);
    } finally {
      if (showLoading) loading = false;
    }
  }

  onMount(load);

  async function addSource() {
    adding = true;
    error = null;
    try {
      await api.sources.add({ path, kind, label: label || undefined });
      path = "";
      label = "";
      await load();
    } catch (e) {
      error = friendlyError(e);
    } finally {
      adding = false;
    }
  }

  async function removeSource(id: number) {
    if (!confirm("Remove this source and forget its indexed ROMs?")) return;
    try {
      await api.sources.remove(id);
      await load();
    } catch (e) {
      error = friendlyError(e);
    }
  }

  async function scanOne(id: number) {
    if (activeScan !== null) return;
    activeScan = id;
    scanMsg = null;
    error = null;
    try {
      const r = await api.sources.scan(id);
      scanMsg = `${r.discovered} found · ${r.upserted} upserted · ${r.removed} removed`;
      await load(false);
    } catch (e) {
      error = friendlyError(e);
    } finally {
      activeScan = null;
    }
  }

  async function scanAll() {
    if (activeScan !== null) return;
    activeScan = "all";
    scanMsg = null;
    error = null;
    try {
      const r = await api.sources.scanAll();
      const totals = r.scans.reduce(
        (acc, s) => {
          acc.discovered += s.discovered;
          acc.upserted += s.upserted;
          acc.removed += s.removed;
          return acc;
        },
        { discovered: 0, upserted: 0, removed: 0 },
      );
      scanMsg = `${totals.discovered} found · ${totals.upserted} upserted · ${totals.removed} removed`;
      await load(false);
    } catch (e) {
      error = friendlyError(e);
    } finally {
      activeScan = null;
    }
  }

  async function connectToken() {
    setAdminToken(tokenInput.trim() || null);
    tokenInput = "";
    await load();
  }

  function clearToken() {
    setAdminToken(null);
    tokenInput = "";
    load();
  }

  async function scrapeAll() {
    if (scrapingAll) return;
    scrapingAll = true;
    error = null;
    scanMsg = null;
    try {
      const r = await api.scrape.all();
      scanMsg = `scrape: ${r.attempted} attempted · ${r.scraped} scraped · ${r.failed} failed`;
      await load(false);
    } catch (e) {
      error = friendlyError(e);
    } finally {
      scrapingAll = false;
    }
  }
</script>

<section>
  <p class="eyebrow">Sources</p>
  <h1 class="section-title mt-1">Manage folders</h1>
  <p class="section-subtitle">Folders indexed and scanned for ROMs.</p>

  {#if loading}
    <div class="bento mt-6">
      <div class="cell span-6"><div class="cell-title">Loading…</div></div>
    </div>
  {:else if !session.is_admin}
    <div class="cell span-6 mt-6">
      <p class="cell-eyebrow">Admin access</p>
      <p class="cell-meta mb-3">
        {#if getAdminToken()}
          El token guardado no es válido (o ha cambiado). Actualízalo:
        {:else}
          Estas acciones requieren el token de administrador — lo configuras en
          Settings (desde el host) y lo introduces aquí para administrar desde
          este dispositivo.
        {/if}
      </p>
      <div class="flex flex-col gap-3 sm:flex-row">
        <input
          class="input max-w-md"
          type="password"
          placeholder="Admin token"
          bind:value={tokenInput}
        />
        <button class="btn" on:click={connectToken} disabled={!tokenInput.trim()}>Connect</button>
        {#if getAdminToken()}
          <button class="btn-danger" on:click={clearToken}>Clear token</button>
        {/if}
      </div>
    </div>
  {:else}
    {#if error}
      <div class="mt-6 rounded-xl border border-rose-500/30 bg-rose-500/10 px-4 py-3 text-sm text-rose-300">
        {error}
      </div>
    {/if}
    {#if scanMsg}
      <div class="mt-6 rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-3 text-sm text-emerald-300">
        Scan complete · {scanMsg}
      </div>
    {/if}

    <div class="bento mt-6">
      <div class="cell span-6">
        <p class="cell-eyebrow">Add source</p>
        <form
          class="mt-2 grid grid-cols-1 gap-3 md:grid-cols-[1fr_auto_auto_auto]"
          on:submit|preventDefault={addSource}
        >
          <input class="input" placeholder="D:\ROMs or \\nas\roms" bind:value={path} required />
          <select class="input md:w-32" bind:value={kind}>
            <option value="local">local</option>
            <option value="smb">smb / unc</option>
          </select>
          <input class="input md:w-40" placeholder="label (optional)" bind:value={label} />
          <button class="btn-primary" type="submit" disabled={adding}>
            {adding ? "Adding…" : "Add"}
          </button>
        </form>
      </div>

      <div class="cell span-6" aria-busy={activeScan === "all"}>
        <div class="flex items-center justify-between gap-4">
          <div>
            <p class="cell-eyebrow">Indexed sources</p>
            <p class="cell-title">{sources.length} folders</p>
          </div>
          <button class="btn shrink-0 gap-2" on:click={scanAll} disabled={activeScan !== null}>
            {#if activeScan === "all"}
              <span class="scan-spinner" aria-hidden="true"></span>
              Scanning...
            {:else}
              Scan all
            {/if}
          </button>
        </div>
      </div>

      {#each sources as s, i (s.id)}
        <div
          class="cell span-6"
          style={`--delay:${Math.min(i, 8) * 32}ms`}
          aria-busy={activeScan === s.id}
        >
          <div class="flex items-start justify-between gap-4">
            <div class="min-w-0 flex-1">
              <div class="cell-eyebrow">Source {String(i + 1).padStart(3, "0")}</div>
              <div class="truncate font-mono text-sm text-zinc-100">{s.path}</div>
              <div class="cell-meta mt-1">
                {s.kind}{#if s.label} · {s.label}{/if} · last scan: {s.last_scan_at ?? "never"}
              </div>
            </div>
            <div class="flex shrink-0 gap-2">
              <button
                class="btn gap-2"
                on:click={() => scanOne(s.id)}
                disabled={activeScan !== null}
              >
                {#if activeScan === s.id}
                  <span class="scan-spinner" aria-hidden="true"></span>
                  Scanning...
                {:else}
                  Re-scan
                {/if}
              </button>
              <button class="btn-danger" on:click={() => removeSource(s.id)} title="Remove source">
                <svg viewBox="0 0 24 24" class="h-4 w-4" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                  <path d="M3 6h18"></path>
                  <path d="M8 6V4h8v2"></path>
                  <path d="M19 6l-1 14H6L5 6"></path>
                  <path d="M10 11v6"></path>
                  <path d="M14 11v6"></path>
                </svg>
              </button>
            </div>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</section>
