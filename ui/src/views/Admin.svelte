<script lang="ts">
  import { onMount } from "svelte";
  import {
    api,
    getAdminToken,
    relativeTime,
    setAdminToken,
    type ScrapeAllResult,
    type Session,
    type Source,
  } from "../api";

  let session: Session = { is_admin: false };
  let sources: Source[] = [];
  let loading = true;
  let error: string | null = null;

  let path = "";
  let kind = "local";
  let label = "";
  let adding = false;
  let scanMsg: string | null = null;
  let scrapeSummary: ScrapeAllResult | null = null;
  let tokenInput = "";
  let scrapingMode: "missing" | "force" | null = null;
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
      scanMsg = `Scan complete · ${r.discovered} found · ${r.upserted} upserted · ${r.removed} removed`;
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
      scanMsg = `Scan complete · ${totals.discovered} found · ${totals.upserted} upserted · ${totals.removed} removed`;
      await load(false);
    } catch (e) {
      error = friendlyError(e);
    } finally {
      activeScan = null;
    }
  }

  async function runScrapeAll(force: boolean) {
    if (scrapingMode !== null) return;
    scrapingMode = force ? "force" : "missing";
    error = null;
    scrapeSummary = null;
    try {
      scrapeSummary = await api.scrape.all({ force });
      await load(false);
    } catch (e) {
      error = friendlyError(e);
    } finally {
      scrapingMode = null;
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
</script>

<section>
  <div class="grid-band py-6 sm:py-8">
    <div class="container-arc">
      <div class="ds-top-screen px-5 py-5 sm:px-6 sm:py-6">
        <div class="flex items-center gap-4">
          <div class="ds-cart-badge ds-float-icon pill-sky h-14 w-14" style="border-radius: 14px;">
            SRC
          </div>
          <div>
            <div class="flex items-center gap-2">
              <span class="pill pill-sky">DATA MANAGEMENT</span>
              <span class="kicker">INDEXER / SOURCES</span>
            </div>
            <h1 class="display-h1 mt-1">Manage folders</h1>
            <p class="lead-copy mt-1 max-w-xl">
              Register local directories or network shares, trigger library scans, and fetch cover art metadata.
            </p>
          </div>
        </div>
      </div>
    </div>
  </div>

  <div class="ds-hinge">
    <span class="ds-lr" aria-hidden="true">L</span>
    <span class="ds-hinge-line" aria-hidden="true"></span>
    <span class="ds-hinge-pill">▼ Touch Deck · Storage Sources</span>
    <span class="ds-hinge-line" aria-hidden="true"></span>
    <span class="ds-lr" aria-hidden="true">R</span>
  </div>

  <div class="container-arc py-8">
    {#if loading}
      <div class="well p-5">
        <div class="kicker">Loading sources…</div>
      </div>
    {:else if !session.is_admin}
      <div class="well p-6">
        <p class="kicker">Admin access required</p>
        <p class="lead-copy mt-2 max-w-xl">
          {#if getAdminToken()}
            The stored admin token is invalid or has changed. Enter a valid token below.
          {:else}
            Source management is restricted to localhost or devices with a valid admin token
            configured in Settings.
          {/if}
        </p>
        <div class="mt-4 flex flex-col gap-2.5 sm:flex-row">
          <input
            class="input max-w-md"
            type="password"
            placeholder="Admin token"
            bind:value={tokenInput}
          />
          <button
            type="button"
            class="btn-primary"
            on:click={connectToken}
            disabled={!tokenInput.trim()}
          >
            Connect
          </button>
          {#if getAdminToken()}
            <button type="button" class="btn-danger" on:click={clearToken}>
              Clear token
            </button>
          {/if}
        </div>
      </div>
    {:else}
      {#if error}
        <div class="notice-err mb-5">{error}</div>
      {/if}
      {#if scanMsg}
        <div class="notice-ok mb-5">{scanMsg}</div>
      {/if}
      {#if scrapeSummary}
        <div class="notice-ok mb-5">
          Metadata scrape · {scrapeSummary.attempted} attempted · {scrapeSummary.scraped} scraped · {scrapeSummary.failed} failed
        </div>
      {/if}

      <div class="flex flex-col gap-5">
        <!-- Add source -->
        <div class="well p-5">
          <h2 class="kicker">Add source</h2>
          <form
            class="mt-3 grid grid-cols-1 gap-3 md:grid-cols-[1fr_140px_180px_auto]"
            on:submit|preventDefault={addSource}
          >
            <input
              class="input"
              placeholder="D:\ROMs or /mnt/roms or \\nas\roms"
              bind:value={path}
              required
            />
            <select class="input" bind:value={kind} aria-label="Source kind">
              <option value="local">local</option>
              <option value="smb">smb / unc</option>
            </select>
            <input class="input" placeholder="label (optional)" bind:value={label} />
            <button class="btn-primary" type="submit" disabled={adding}>
              {adding ? "Adding…" : "Add folder"}
            </button>
          </form>
        </div>

        <!-- Metadata scraping toolbar -->
        <div class="well p-5" aria-busy={scrapingMode !== null}>
          <div class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
            <div>
              <h2 class="kicker">Metadata &amp; Cover Art</h2>
              <p class="lead-copy mt-1">
                Fetch covers, synopses, and specs via ScreenScraper &amp; SteamGridDB.
              </p>
            </div>
            <div class="flex flex-wrap items-center gap-2">
              <button
                type="button"
                class="btn-accent"
                on:click={() => runScrapeAll(false)}
                disabled={scrapingMode !== null || activeScan !== null}
              >
                {#if scrapingMode === "missing"}
                  <span class="spinner" aria-hidden="true"></span>
                  Scraping missing…
                {:else}
                  Scrape missing metadata
                {/if}
              </button>
              <button
                type="button"
                class="btn"
                on:click={() => runScrapeAll(true)}
                disabled={scrapingMode !== null || activeScan !== null}
              >
                {#if scrapingMode === "force"}
                  <span class="spinner" aria-hidden="true"></span>
                  Re-scraping all…
                {:else}
                  Re-scrape all
                {/if}
              </button>
            </div>
          </div>
        </div>

        <!-- Indexed sources list -->
        <div class="well p-5" aria-busy={activeScan === "all"}>
          <div class="flex flex-wrap items-center justify-between gap-3">
            <div class="flex items-center gap-2.5">
              <h2 class="kicker">Indexed sources</h2>
              <span class="index-num text-sm">{String(sources.length).padStart(2, "0")}</span>
            </div>
            <button
              type="button"
              class="btn"
              on:click={scanAll}
              disabled={activeScan !== null || scrapingMode !== null || sources.length === 0}
            >
              {#if activeScan === "all"}
                <span class="spinner" aria-hidden="true"></span>
                Scanning all…
              {:else}
                Scan all
              {/if}
            </button>
          </div>

          {#if sources.length === 0}
            <div class="empty-state mt-4">
              <p class="font-mono text-xs">No folders added yet.</p>
            </div>
          {:else}
            <div class="mt-4 flex flex-col gap-2">
              {#each sources as s, i (s.id)}
                <div class="row-item flex-wrap sm:flex-nowrap" aria-busy={activeScan === s.id}>
                  <span class="index-num w-6 text-sm">{String(i + 1).padStart(2, "0")}</span>
                  <span class="pill pill-muted shrink-0">{s.kind}</span>
                  <div class="min-w-0 flex-1">
                    <div class="truncate font-mono text-sm text-[var(--ink)]">{s.path}</div>
                    <div class="mono-meta mt-0.5 text-[11px]">
                      {#if s.label}{s.label} · {/if}last scan: {relativeTime(s.last_scan_at)}
                    </div>
                  </div>
                  <div class="flex shrink-0 items-center gap-2">
                    <button
                      type="button"
                      class="btn btn-sm"
                      on:click={() => scanOne(s.id)}
                      disabled={activeScan !== null || scrapingMode !== null}
                    >
                      {#if activeScan === s.id}
                        <span class="spinner" aria-hidden="true"></span>
                        Scanning…
                      {:else}
                        Re-scan
                      {/if}
                    </button>
                    <button
                      type="button"
                      class="btn-danger btn-sm"
                      on:click={() => removeSource(s.id)}
                      title="Remove source"
                    >
                      Remove
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </div>
    {/if}
  </div>
</section>
