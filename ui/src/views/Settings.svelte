<script lang="ts">
  import { onMount } from "svelte";
  import { api, getAdminToken, setAdminToken, type Settings, type TestResult } from "../api";

  let settings: Settings | null = null;
  let loading = true;
  let error: string | null = null;
  let saving = false;
  let testing = false;
  let testResults: TestResult[] = [];
  let isAdmin = false;
  let adminSession = false;
  let tokenInput = "";

  async function load() {
    loading = true;
    error = null;
    try {
      const [s, sess] = await Promise.all([api.settings.get(), api.session()]);
      settings = s;
      isAdmin = sess.is_admin;
      adminSession = sess.is_admin;
    } catch (e) {
      error = friendlyError(e);
      const sess = await api.session().catch(() => ({ is_admin: false }));
      isAdmin = sess.is_admin;
      adminSession = sess.is_admin;
    } finally {
      loading = false;
    }
  }

  onMount(load);

  function friendlyError(err: unknown): string {
    const msg = (err as Error).message ?? "Request failed";
    if (msg.includes("403")) return "Admin access required — introduce el admin token abajo.";
    return msg;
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

  async function save() {
    if (!settings) return;
    saving = true;
    error = null;
    try {
      settings = await api.settings.update({
        screenscraper_devid: settings.screenscraper_devid ?? "",
        screenscraper_devpassword: settings.screenscraper_devpassword ?? "",
        screenscraper_ssid: settings.screenscraper_ssid ?? "",
        screenscraper_sspassword: settings.screenscraper_sspassword ?? "",
        screenscraper_region: settings.screenscraper_region,
        screenscraper_langue: settings.screenscraper_langue,
        steamgriddb_api_key: settings.steamgriddb_api_key ?? "",
        admin_token: settings.admin_token ?? "",
      });
      // If a new admin token was saved, use it from now on.
      if (settings.admin_token) setAdminToken(settings.admin_token);
      testResults = [];
    } catch (e) {
      error = friendlyError(e);
    } finally {
      saving = false;
    }
  }

  async function runTest(provider: string) {
    testing = true;
    error = null;
    testResults = [];
    try {
      testResults = await api.settings.test(provider);
    } catch (e) {
      error = friendlyError(e);
    } finally {
      testing = false;
    }
  }

  const regionOptions = [
    ["eu", "Europe"],
    ["us", "USA"],
    ["jp", "Japan"],
    ["wor", "World"],
  ];
  const langueOptions = [
    ["es", "Español"],
    ["en", "English"],
    ["fr", "Français"],
    ["de", "Deutsch"],
    ["it", "Italiano"],
  ];
</script>

<section>
  <p class="eyebrow">Settings</p>
  <h1 class="section-title mt-1">Metadata &amp; access</h1>
  <p class="section-subtitle">
    ScreenScraper + SteamGridDB credentials y el token de administrador remoto.
  </p>

  {#if !adminSession}
    <div class="cell span-6 mt-6">
      <p class="cell-eyebrow">Admin access</p>
      <p class="cell-meta mb-3">
        {#if getAdminToken()}
          Tienes un token guardado pero no es válido (o ha cambiado).
        {:else}
          Estas acciones requieren el token de administrador (se configura desde el host en esta misma vista).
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
  {/if}

  {#if loading}
    <div class="bento mt-6">
      <div class="cell span-6"><div class="cell-title">Loading…</div></div>
    </div>
  {:else if error}
    <p class="mt-6 text-rose-400">{error}</p>
  {:else if settings && isAdmin}
    {#if testResults.length > 0}
      <div class="mt-6 flex flex-col gap-2">
        {#each testResults as r (r.provider)}
          <div
            class={`rounded border px-4 py-3 text-sm ${
              r.ok
                ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-300"
                : "border-rose-500/30 bg-rose-500/10 text-rose-300"
            }`}
          >
            <span class="font-mono font-semibold">{r.provider}</span>
            <span class="ml-2">{r.ok ? "✓ OK" : "✗ " + r.message}</span>
          </div>
        {/each}
      </div>
    {/if}

    <div class="bento mt-6">
      <div class="cell span-3">
        <p class="cell-eyebrow">ScreenScraper</p>
        <label class="label mt-3">Dev ID</label>
        <input class="input" bind:value={settings.screenscraper_devid} placeholder="devid" />
        <label class="label mt-3">Dev Password</label>
        <input class="input" type="password" bind:value={settings.screenscraper_devpassword} placeholder="devpassword" />
        <label class="label mt-3">User ID (opcional, más límite)</label>
        <input class="input" bind:value={settings.screenscraper_ssid} placeholder="ssid" />
        <label class="label mt-3">User Password (opcional)</label>
        <input class="input" type="password" bind:value={settings.screenscraper_sspassword} placeholder="sspassword" />
        <div class="mt-3 grid grid-cols-2 gap-3">
          <div>
            <label class="label">Region</label>
            <select class="input" bind:value={settings.screenscraper_region}>
              {#each regionOptions as [v, l] (v)}
                <option value={v}>{l}</option>
              {/each}
            </select>
          </div>
          <div>
            <label class="label">Language</label>
            <select class="input" bind:value={settings.screenscraper_langue}>
              {#each langueOptions as [v, l] (v)}
                <option value={v}>{l}</option>
              {/each}
            </select>
          </div>
        </div>
        <button class="btn mt-4" on:click={() => runTest("screenscraper")} disabled={testing || saving}>
          {testing ? "Testing…" : "Test ScreenScraper"}
        </button>
      </div>

      <div class="cell span-3">
        <p class="cell-eyebrow">SteamGridDB</p>
        <label class="label mt-3">API Key</label>
        <input class="input" type="password" bind:value={settings.steamgriddb_api_key} placeholder="API key" />
        <p class="cell-meta mt-2">Se obtiene en steamgriddb.com → tu perfil → Preferences → API.</p>
        <button class="btn mt-4" on:click={() => runTest("steamgriddb")} disabled={testing || saving}>
          {testing ? "Testing…" : "Test SteamGridDB"}
        </button>
      </div>

      <div class="cell span-6">
        <p class="cell-eyebrow">Admin token (acceso remoto)</p>
        <p class="cell-meta mb-3">
          Lo usas desde el móvil u otros dispositivos para administrar la biblioteca
          (fuentes, escaneos, scrape). Se guarda en la SQLite local. Déjalo vacío para
          volver al modo solo-localhost.
        </p>
        <input
          class="input max-w-md"
          type="password"
          bind:value={settings.admin_token}
          placeholder={settings.admin_token_set ? "•••••••• (token actual)" : "Nuevo token…"}
        />
      </div>
    </div>

    <div class="mt-6 flex items-center gap-3">
      <button class="btn-primary" on:click={save} disabled={saving || testing}>
        {saving ? "Saving…" : "Save settings"}
      </button>
      {#if getAdminToken()}
        <button class="btn" on:click={clearToken}>Forget remote token</button>
      {/if}
    </div>
  {:else if settings && !isAdmin}
    <div class="empty-state mt-6">
      <p class="text-sm">Introduce el admin token arriba para ver y editar la configuración.</p>
    </div>
  {/if}
</section>
