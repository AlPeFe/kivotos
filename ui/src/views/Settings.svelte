<script lang="ts">
  import { createEventDispatcher, onMount } from "svelte";
  import {
    api,
    getAdminToken,
    relativeTime,
    setAdminToken,
    type AccessTokenInfo,
    type DiscoveryQr,
    type MetadataStats,
    type Settings,
    type SystemInfo,
    type TestResult,
  } from "../api";

  type ThemePref = "auto" | "light" | "dark";
  type TabId = "metadata" | "mods" | "library" | "system";

  export let theme: ThemePref = "auto";
  const dispatch = createEventDispatcher<{ theme: ThemePref }>();

  let activeTab: TabId = "metadata";
  let settings: Settings | null = null;
  let sysInfo: SystemInfo | null = null;
  let stats: MetadataStats | null = null;
  let qrInfo: DiscoveryQr | null = null;
  let accessTokens: AccessTokenInfo[] = [];
  let newAccessPassword = "";

  let loading = true;
  let error: string | null = null;
  let notice: string | null = null;
  let saving = false;
  let testingProvider: string | null = null;
  let testResults: TestResult[] = [];
  let isAdmin = false;
  let tokenInput = "";

  // Maintenance action states
  let scrapingMode: "missing" | "force" | null = null;
  let relinking = false;
  let clearingCache = false;
  let showToken = false;
  let copiedField: string | null = null;

  const tabs: { id: TabId; label: string; code: string }[] = [
    { id: "metadata", label: "Metadatos", code: "01" },
    { id: "mods", label: "Mods y escaneo", code: "02" },
    { id: "library", label: "Biblioteca y tema", code: "03" },
    { id: "system", label: "Acceso y sistema", code: "04" },
  ];

  async function load() {
    loading = true;
    error = null;
    try {
      const [sess, st] = await Promise.all([
        api.session(),
        api.metadataStats().catch(() => null),
      ]);
      isAdmin = sess.is_admin;
      stats = st;
      if (sess.is_admin) {
        const [s, info, qr, toks] = await Promise.all([
          api.settings.get(),
          api.settings.systemInfo().catch(() => null),
          api.settings.discoveryQr().catch(() => null),
          api.settings.accessTokens().catch(() => [] as AccessTokenInfo[]),
        ]);
        settings = s;
        sysInfo = info;
        qrInfo = qr;
        accessTokens = toks;
      } else {
        settings = null;
        sysInfo = null;
        qrInfo = null;
        accessTokens = [];
      }
    } catch (e) {
      error = friendlyError(e);
      const sess = await api.session().catch(() => ({ is_admin: false }));
      isAdmin = sess.is_admin;
    } finally {
      loading = false;
    }
  }

  onMount(load);

  function friendlyError(err: unknown): string {
    const msg = (err as Error).message ?? "Request failed";
    if (msg.includes("403")) return "Se requiere acceso de administrador — introduce el token abajo.";
    return msg;
  }

  function selectTheme(next: ThemePref) {
    theme = next;
    dispatch("theme", next);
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
    notice = null;
    try {
      const hashMb = Math.max(0, Math.min(8192, Number(settings.md5_hash_limit_mb) || 0));
      const payload: Record<string, string | boolean | number | null> = {
        screenscraper_devid: settings.screenscraper_devid ?? "",
        screenscraper_devpassword: settings.screenscraper_devpassword ?? "",
        screenscraper_ssid: settings.screenscraper_ssid ?? "",
        screenscraper_sspassword: settings.screenscraper_sspassword ?? "",
        screenscraper_region: settings.screenscraper_region,
        screenscraper_langue: settings.screenscraper_langue,
        steamgriddb_api_key: settings.steamgriddb_api_key ?? "",
        artwork_preference: settings.artwork_preference,
        auto_scrape_on_scan: settings.auto_scrape_on_scan,
        md5_hash_limit_mb: hashMb,
        mods_auto_detect: settings.mods_auto_detect,
        mods_auto_link: settings.mods_auto_link,
        mods_folder_keywords: settings.mods_folder_keywords ?? "",
        show_pokemon_collection: settings.show_pokemon_collection,
        default_view_mode: settings.default_view_mode,
        vault_name: settings.vault_name ?? "kivotos",
        tailscale_url: settings.tailscale_url ?? "",
        public_url: settings.public_url ?? "",
        require_auth_on_lan: settings.require_auth_on_lan,
        admin_token: settings.admin_token ?? "",
      };
      if (newAccessPassword.trim().length > 0) {
        payload.access_password = newAccessPassword.trim();
      }
      settings = await api.settings.update(payload);
      newAccessPassword = "";
      if (settings.admin_token) setAdminToken(settings.admin_token);
      // Sync local view defaults if user hasn't explicitly overridden or wants them applied
      try {
        window.localStorage.setItem("kivotos.home.view-mode", settings.default_view_mode);
        window.localStorage.setItem("kivotos.platform.view-mode", settings.default_view_mode);
      } catch {
        // ignore storage errors
      }
      testResults = [];
      notice = "Configuración guardada correctamente.";
      const [info, qr, toks] = await Promise.all([
        api.settings.systemInfo().catch(() => sysInfo),
        api.settings.discoveryQr().catch(() => qrInfo),
        api.settings.accessTokens().catch(() => accessTokens),
      ]);
      sysInfo = info;
      qrInfo = qr;
      accessTokens = toks;
    } catch (e) {
      error = friendlyError(e);
    } finally {
      saving = false;
    }
  }

  async function runTest(provider?: string) {
    testingProvider = provider ?? "all";
    error = null;
    notice = null;
    testResults = [];
    try {
      testResults = await api.settings.test(provider);
    } catch (e) {
      error = friendlyError(e);
    } finally {
      testingProvider = null;
    }
  }

  async function runScrapeAll(force: boolean) {
    if (scrapingMode !== null) return;
    if (
      force &&
      !confirm("¿Volver a descargar metadatos y carátulas para TODOS los videojuegos?")
    ) {
      return;
    }
    scrapingMode = force ? "force" : "missing";
    error = null;
    notice = null;
    try {
      const r = await api.scrape.all({ force });
      notice = `Scrape completado: ${r.attempted} intentados · ${r.scraped} actualizados · ${r.failed} sin resultado.`;
      const [st, info] = await Promise.all([
        api.metadataStats().catch(() => stats),
        api.settings.systemInfo().catch(() => sysInfo),
      ]);
      stats = st;
      sysInfo = info;
    } catch (e) {
      error = friendlyError(e);
    } finally {
      scrapingMode = null;
    }
  }

  async function runRelinkMods() {
    if (relinking) return;
    relinking = true;
    error = null;
    notice = null;
    try {
      const r = await api.settings.relinkMods();
      notice = `Enlazado completado: ${r.linked} ${r.linked === 1 ? "mod actualizado" : "mods actualizados"}.`;
    } catch (e) {
      error = friendlyError(e);
    } finally {
      relinking = false;
    }
  }

  async function runClearCache() {
    if (clearingCache) return;
    if (
      !confirm(
        "¿Eliminar todos los metadatos y carátulas cacheadas localmente? Tus ROMs y mods en disco no se tocarán.",
      )
    ) {
      return;
    }
    clearingCache = true;
    error = null;
    notice = null;
    try {
      const r = await api.settings.clearMetadataCache();
      notice = `Caché limpiada (${r.cleared} registros eliminados).`;
      const [st, info] = await Promise.all([
        api.metadataStats().catch(() => stats),
        api.settings.systemInfo().catch(() => sysInfo),
      ]);
      stats = st;
      sysInfo = info;
    } catch (e) {
      error = friendlyError(e);
    } finally {
      clearingCache = false;
    }
  }

  function generateRandomToken() {
    if (!settings) return;
    const bytes = new Uint8Array(24);
    crypto.getRandomValues(bytes);
    const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
    settings.admin_token = `kv_${hex}`;
    showToken = true;
    notice = "Token generado — pulsa «Guardar configuración» para activarlo.";
  }

  async function copyText(label: string, value: string | null | undefined) {
    if (!value) return;
    try {
      await navigator.clipboard.writeText(value);
      copiedField = label;
      window.setTimeout(() => {
        if (copiedField === label) copiedField = null;
      }, 1800);
    } catch {
      // clipboard unavailable
    }
  }

  async function clearAccessPassword() {
    if (!confirm("¿Desactivar la contraseña de acceso al catálogo?")) return;
    saving = true;
    error = null;
    try {
      settings = await api.settings.update({ access_password: "" });
      newAccessPassword = "";
      accessTokens = [];
      qrInfo = await api.settings.discoveryQr().catch(() => qrInfo);
      notice = "Contraseña de acceso eliminada.";
    } catch (e) {
      error = friendlyError(e);
    } finally {
      saving = false;
    }
  }

  async function revokeDevice(id: number) {
    try {
      await api.settings.revokeToken(id);
      accessTokens = accessTokens.filter((t) => t.id !== id);
      notice = "Dispositivo revocado.";
    } catch (e) {
      error = friendlyError(e);
    }
  }

  const regionOptions = [
    ["eu", "Europe (eu)"],
    ["us", "USA (us)"],
    ["jp", "Japan (jp)"],
    ["wor", "World (wor)"],
  ];
  const langueOptions = [
    ["es", "Español (es)"],
    ["en", "English (en)"],
    ["fr", "Français (fr)"],
    ["de", "Deutsch (de)"],
    ["it", "Italiano (it)"],
  ];
</script>

<section>
  <div class="grid-band py-6 sm:py-8">
    <div class="container-arc">
      <div class="ds-top-screen px-5 py-5 sm:px-6 sm:py-6">
        <div class="flex flex-col gap-5 sm:flex-row sm:items-center sm:justify-between">
          <div class="flex items-center gap-4">
            <div class="ds-cart-badge ds-float-icon pill-amber h-14 w-14" style="border-radius: 14px;">
              CFG
            </div>
            <div>
              <div class="flex items-center gap-2">
                <span class="pill pill-amber">SYSTEM SETTINGS</span>
                <span class="kicker">CONFIG / 3DS-ARC</span>
              </div>
              <h1 class="display-h1 mt-1">Configuración</h1>
              <p class="lead-copy mt-1 max-w-xl">
                Gestiona proveedores de carátulas, reglas de mods, tema de la consola y acceso remoto.
              </p>
            </div>
          </div>

          {#if isAdmin && settings}
            <button
              type="button"
              class="btn-accent shrink-0"
              on:click={save}
              disabled={saving || testingProvider !== null}
            >
              {#if saving}
                <span class="spinner" aria-hidden="true"></span>
                Guardando…
              {:else}
                Guardar configuración
              {/if}
            </button>
          {/if}
        </div>
      </div>

      <!-- Section tabs -->
      <div class="mt-5 flex flex-wrap gap-2" role="tablist" aria-label="Secciones de configuración">
        {#each tabs as t (t.id)}
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === t.id}
            class={activeTab === t.id ? "btn-primary btn-sm" : "btn btn-sm"}
            on:click={() => (activeTab = t.id)}
          >
            <span class="index-num mr-1.5 text-[11px] opacity-70">{t.code}</span>
            {t.label}
          </button>
        {/each}
      </div>
    </div>
  </div>

  <div class="ds-hinge">
    <span class="ds-lr" aria-hidden="true">L</span>
    <span class="ds-hinge-line" aria-hidden="true"></span>
    <span class="ds-hinge-pill">▼ Touch Deck · System Settings</span>
    <span class="ds-hinge-line" aria-hidden="true"></span>
    <span class="ds-lr" aria-hidden="true">R</span>
  </div>

  <div class="container-arc py-8">
    {#if error}
      <div class="notice-err mb-5">{error}</div>
    {/if}
    {#if notice}
      <div class="notice-ok mb-5">{notice}</div>
    {/if}

    {#if testResults.length > 0}
      <div class="mb-5 flex flex-col gap-2">
        {#each testResults as r (r.provider)}
          <div class={r.ok ? "notice-ok" : "notice-err"}>
            <span class="font-bold uppercase">{r.provider}</span>
            <span class="ml-2">{r.ok ? "OK — " + (r.message || "conectado") : r.message}</span>
          </div>
        {/each}
      </div>
    {/if}

    {#if !isAdmin && !loading && activeTab !== "library"}
      <div class="well mb-6 p-6">
        <p class="kicker">Acceso de administrador</p>
        <p class="lead-copy mt-2 max-w-xl">
          {#if getAdminToken()}
            El token guardado no es válido o ha cambiado.
          {:else}
            Esta sección requiere acceso desde localhost o el token de administrador configurado en
            el host. Puedes cambiar el tema de interfaz en la pestaña «Biblioteca y tema».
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
            Conectar
          </button>
          {#if getAdminToken()}
            <button type="button" class="btn-danger" on:click={clearToken}>
              Borrar token
            </button>
          {/if}
        </div>
      </div>
    {/if}

    {#if loading}
      <div class="well p-5">
        <div class="kicker">Cargando configuración…</div>
      </div>
    {:else if activeTab === "library"}
      <!-- Biblioteca y Apariencia (theme works even for non-admin LAN devices) -->
      <div class="grid grid-cols-1 gap-5 lg:grid-cols-2">
        <div class="well p-5">
          <div class="flex items-center justify-between">
            <h2 class="kicker">Apariencia (este dispositivo)</h2>
            <span class="pill pill-coral">BRAND.MD</span>
          </div>
          <p class="lead-copy mt-2">
            Alterna entre el tema claro mate Putty Stone, oscuro Anodized Charcoal o seguimiento
            automático del sistema.
          </p>

          <div class="mt-4 grid grid-cols-3 gap-2.5">
            <button
              type="button"
              class={theme === "auto" ? "btn-primary" : "btn"}
              on:click={() => selectTheme("auto")}
            >
              Auto
            </button>
            <button
              type="button"
              class={theme === "light" ? "btn-primary" : "btn"}
              on:click={() => selectTheme("light")}
            >
              Claro
            </button>
            <button
              type="button"
              class={theme === "dark" ? "btn-primary" : "btn"}
              on:click={() => selectTheme("dark")}
            >
              Oscuro
            </button>
          </div>
        </div>

        {#if isAdmin && settings}
          <div class="well p-5">
            <div class="flex items-center justify-between">
              <h2 class="kicker">Catálogo y estanterías</h2>
              <span class="pill pill-ink">GLOBAL</span>
            </div>

            <div class="mt-4 space-y-4">
              <div>
                <label class="field-label" for="default-view">Vista por defecto</label>
                <select id="default-view" class="input" bind:value={settings.default_view_mode}>
                  <option value="grid">Cuadrícula (Grid con carátulas)</option>
                  <option value="list">Lista compacta (List)</option>
                </select>
              </div>

              <label class="flex cursor-pointer items-start gap-3 rounded-[var(--radius-sm)] border border-[var(--hairline)] p-3.5">
                <input
                  type="checkbox"
                  class="mt-1 h-4 w-4 accent-[var(--pill-coral-bg)]"
                  bind:checked={settings.show_pokemon_collection}
                />
                <span>
                  <span class="block text-sm font-medium text-[var(--ink)]">
                    Mostrar colección virtual Pokémon
                  </span>
                  <span class="mono-meta mt-0.5 block text-[11px]">
                    Agrupa todos los títulos de Pokémon en una estantería dedicada en Inicio.
                  </span>
                </span>
              </label>
            </div>
          </div>
        {:else}
          <div class="well p-5">
            <h2 class="kicker">Opciones globales de biblioteca</h2>
            <p class="lead-copy mt-2">
              Inicia sesión con el token de administrador para cambiar las estanterías virtuales y
              la vista global por defecto.
            </p>
          </div>
        {/if}
      </div>
    {:else if settings && isAdmin}
      {#if activeTab === "metadata"}
        <!-- TAB 01: METADATOS -->
        <div class="grid grid-cols-1 gap-5 lg:grid-cols-2">
          <!-- ScreenScraper -->
          <div class="well p-5">
            <div class="flex items-center justify-between">
              <h2 class="kicker">ScreenScraper</h2>
              <span class="pill pill-sky">METADATOS + BOX ART</span>
            </div>

            <div class="mt-4 space-y-3.5">
              <div>
                <label class="field-label" for="ss-devid">Dev ID</label>
                <input
                  id="ss-devid"
                  class="input"
                  bind:value={settings.screenscraper_devid}
                  placeholder="devid"
                />
              </div>
              <div>
                <label class="field-label" for="ss-devpw">Dev Password</label>
                <input
                  id="ss-devpw"
                  class="input"
                  type="password"
                  bind:value={settings.screenscraper_devpassword}
                  placeholder="devpassword"
                />
              </div>
              <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div>
                  <label class="field-label" for="ss-ssid">User ID (opcional)</label>
                  <input
                    id="ss-ssid"
                    class="input"
                    bind:value={settings.screenscraper_ssid}
                    placeholder="ssid"
                  />
                </div>
                <div>
                  <label class="field-label" for="ss-sspw">User Password (opcional)</label>
                  <input
                    id="ss-sspw"
                    class="input"
                    type="password"
                    bind:value={settings.screenscraper_sspassword}
                    placeholder="sspassword"
                  />
                </div>
              </div>

              <div class="grid grid-cols-2 gap-3">
                <div>
                  <label class="field-label" for="ss-region">Región preferida</label>
                  <select id="ss-region" class="input" bind:value={settings.screenscraper_region}>
                    {#each regionOptions as [v, l] (v)}
                      <option value={v}>{l}</option>
                    {/each}
                  </select>
                </div>
                <div>
                  <label class="field-label" for="ss-lang">Idioma de sinopsis</label>
                  <select id="ss-lang" class="input" bind:value={settings.screenscraper_langue}>
                    {#each langueOptions as [v, l] (v)}
                      <option value={v}>{l}</option>
                    {/each}
                  </select>
                </div>
              </div>
            </div>

            <div class="mt-5 flex flex-wrap gap-2">
              <button
                type="button"
                class="btn"
                on:click={() => runTest("screenscraper")}
                disabled={testingProvider !== null || saving}
              >
                {#if testingProvider === "screenscraper"}
                  <span class="spinner" aria-hidden="true"></span>
                  Probando…
                {:else}
                  Probar ScreenScraper
                {/if}
              </button>
            </div>
          </div>

          <!-- SteamGridDB + Estrategia -->
          <div class="flex flex-col gap-5">
            <div class="well p-5">
              <div class="flex items-center justify-between">
                <h2 class="kicker">SteamGridDB</h2>
                <span class="pill pill-teal">GRIDS · HEROES · LOGOS</span>
              </div>

              <div class="mt-4">
                <label class="field-label" for="sgdb-key">API Key</label>
                <input
                  id="sgdb-key"
                  class="input"
                  type="password"
                  bind:value={settings.steamgriddb_api_key}
                  placeholder="API key de SteamGridDB"
                />
                <p class="mono-meta mt-2 text-[11px]">
                  Genera tu clave en steamgriddb.com → Profile → Preferences → API.
                </p>
              </div>

              <div class="mt-4 flex flex-wrap gap-2">
                <button
                  type="button"
                  class="btn"
                  on:click={() => runTest("steamgriddb")}
                  disabled={testingProvider !== null || saving}
                >
                  {#if testingProvider === "steamgriddb"}
                    <span class="spinner" aria-hidden="true"></span>
                    Probando…
                  {:else}
                    Probar SteamGridDB
                  {/if}
                </button>
                <button
                  type="button"
                  class="btn-ghost"
                  on:click={() => runTest()}
                  disabled={testingProvider !== null || saving}
                >
                  Probar ambos
                </button>
              </div>
            </div>

            <div class="well flex-1 p-5">
              <div class="flex items-center justify-between">
                <h2 class="kicker">Estrategia de scraping</h2>
                <span class="pill pill-amber">PIPELINE</span>
              </div>

              <div class="mt-4 space-y-3.5">
                <div>
                  <label class="field-label" for="art-pref">Prioridad de carátulas</label>
                  <select id="art-pref" class="input" bind:value={settings.artwork_preference}>
                    <option value="screenscraper">
                      ScreenScraper primero (cajas 2D/3D originales)
                    </option>
                    <option value="steamgriddb">
                      SteamGridDB primero (grids 600×900, heroes y logos HD)
                    </option>
                  </select>
                </div>

                <div>
                  <label class="field-label" for="hash-limit">
                    Límite para hash CRC32/MD5 (MiB)
                  </label>
                  <input
                    id="hash-limit"
                    class="input"
                    type="number"
                    min="0"
                    max="8192"
                    bind:value={settings.md5_hash_limit_mb}
                  />
                  <p class="mono-meta mt-1 text-[11px]">
                    ROMs mayores a este tamaño se buscan por nombre y peso. Usa 0 para desactivar
                    el hashing.
                  </p>
                </div>

                <label class="flex cursor-pointer items-start gap-3 rounded-[var(--radius-sm)] border border-[var(--hairline)] p-3">
                  <input
                    type="checkbox"
                    class="mt-0.5 h-4 w-4 accent-[var(--pill-coral-bg)]"
                    bind:checked={settings.auto_scrape_on_scan}
                  />
                  <span>
                    <span class="block text-sm font-medium text-[var(--ink)]">
                      Auto-scrape al terminar un escaneo
                    </span>
                    <span class="mono-meta mt-0.5 block text-[11px]">
                      Rellena en segundo plano carátulas y metadatos de juegos nuevos tras escanear
                      carpetas.
                    </span>
                  </span>
                </label>
              </div>
            </div>
          </div>

          <!-- Acciones rápidas de metadatos y caché -->
          <div class="well p-5 lg:col-span-2">
            <div class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
              <div>
                <h2 class="kicker">Caché local de metadatos y carátulas</h2>
                <p class="mono-meta mt-1.5">
                  {#if stats}
                    {stats.scraped} de {stats.total_games} juegos con metadatos · {stats.with_cover}
                    con carátula local
                  {:else}
                    Descarga y gestiona la caché de imágenes locales.
                  {/if}
                </p>
              </div>

              <div class="flex flex-wrap gap-2">
                <button
                  type="button"
                  class="btn-primary"
                  on:click={() => runScrapeAll(false)}
                  disabled={scrapingMode !== null || clearingCache}
                >
                  {#if scrapingMode === "missing"}
                    <span class="spinner" aria-hidden="true"></span>
                    Descargando…
                  {:else}
                    Rellenar faltantes
                  {/if}
                </button>
                <button
                  type="button"
                  class="btn"
                  on:click={() => runScrapeAll(true)}
                  disabled={scrapingMode !== null || clearingCache}
                >
                  {#if scrapingMode === "force"}
                    <span class="spinner" aria-hidden="true"></span>
                    Actualizando…
                  {:else}
                    Re-scrapear todos
                  {/if}
                </button>
                <button
                  type="button"
                  class="btn-danger"
                  on:click={runClearCache}
                  disabled={scrapingMode !== null || clearingCache}
                >
                  {clearingCache ? "Limpiando…" : "Limpiar caché"}
                </button>
              </div>
            </div>
          </div>
        </div>
      {:else if activeTab === "mods"}
        <!-- TAB 02: MODS Y ESCANEO -->
        <div class="grid grid-cols-1 gap-5 lg:grid-cols-2">
          <div class="well p-5">
            <div class="flex items-center justify-between">
              <h2 class="kicker">Separación Mods / Videojuegos</h2>
              <span class="pill pill-violet">SCANNER</span>
            </div>

            <div class="mt-4 space-y-3.5">
              <label class="flex cursor-pointer items-start gap-3 rounded-[var(--radius-sm)] border border-[var(--hairline)] p-3.5">
                <input
                  type="checkbox"
                  class="mt-0.5 h-4 w-4 accent-[var(--pill-coral-bg)]"
                  bind:checked={settings.mods_auto_detect}
                />
                <span>
                  <span class="block text-sm font-medium text-[var(--ink)]">
                    Detección automática de mods al escanear
                  </span>
                  <span class="mono-meta mt-0.5 block text-[11px]">
                    Clasifica automáticamente parches (.ips, .bps, .ups, .xdelta, .ppf), ROM hacks y
                    traducciones fuera del listado principal de videojuegos.
                  </span>
                </span>
              </label>

              <label class="flex cursor-pointer items-start gap-3 rounded-[var(--radius-sm)] border border-[var(--hairline)] p-3.5">
                <input
                  type="checkbox"
                  class="mt-0.5 h-4 w-4 accent-[var(--pill-coral-bg)]"
                  bind:checked={settings.mods_auto_link}
                />
                <span>
                  <span class="block text-sm font-medium text-[var(--ink)]">
                    Enlazado automático al videojuego base
                  </span>
                  <span class="mono-meta mt-0.5 block text-[11px]">
                    Asocia cada mod a su juego padre para mostrarlo en «Available Mods». Nunca
                    sobrescribe vínculos que hayas editado manualmente.
                  </span>
                </span>
              </label>

              <div>
                <label class="field-label" for="mod-folders">
                  Carpetas personalizadas de mods (separadas por comas)
                </label>
                <input
                  id="mod-folders"
                  class="input"
                  bind:value={settings.mods_folder_keywords}
                  placeholder="fan-games, parches, romhacks-es"
                />
                <p class="mono-meta mt-1.5 text-[11px]">
                  Integrado por defecto: mods, mod, romhacks, hacks, patches, translations,
                  randomizers, dlc.
                </p>
              </div>
            </div>
          </div>

          <div class="well flex flex-col justify-between p-5">
            <div>
              <div class="flex items-center justify-between">
                <h2 class="kicker">Mantenimiento de enlaces</h2>
                <span class="pill pill-teal">AUTO-LINK</span>
              </div>
              <p class="lead-copy mt-2">
                Ejecuta de nuevo el algoritmo de enlazado entre mods y videojuegos base sin tener
                que re-escanear todos los archivos del disco.
              </p>

              {#if stats}
                <div class="mt-5 grid grid-cols-2 gap-3">
                  <div class="rounded-[var(--radius-sm)] border border-[var(--hairline)] bg-[var(--band-bg)] px-4 py-3">
                    <div class="kicker">Videojuegos</div>
                    <div class="index-num mt-1 text-2xl text-[var(--ink)]">{stats.total_games}</div>
                  </div>
                  <div class="rounded-[var(--radius-sm)] border border-[var(--hairline)] bg-[var(--band-bg)] px-4 py-3">
                    <div class="kicker">Mods indexados</div>
                    <div class="index-num mt-1 text-2xl text-[var(--ink)]">{stats.total_mods}</div>
                  </div>
                </div>
              {/if}
            </div>

            <div class="mt-6">
              <button
                type="button"
                class="btn-primary"
                on:click={runRelinkMods}
                disabled={relinking || saving}
              >
                {#if relinking}
                  <span class="spinner" aria-hidden="true"></span>
                  Enlazando…
                {:else}
                  Re-enlazar mods ahora
                {/if}
              </button>
            </div>
          </div>
        </div>
      {:else if activeTab === "system"}
        <!-- TAB 04: ACCESO, ANDROID / TAILSCALE / DNS Y SISTEMA -->
        <div class="grid grid-cols-1 gap-5 lg:grid-cols-2">
          <!-- Android / LAN / Tailscale / Public DNS Pairing -->
          <div class="well p-5">
            <div class="flex items-center justify-between">
              <h2 class="kicker">Android · LAN / Tailscale / DNS</h2>
              <span class="pill pill-teal">DISCOVERY</span>
            </div>
            <p class="lead-copy mt-2">
              Anuncio automático en LAN por mDNS (<code>_kivotos._tcp</code>) y UDP
              <code>:7301</code>. Configura aquí las URLs externas para cambio automático fuera de
              casa.
            </p>

            <div class="mt-4 space-y-3">
              <div>
                <label class="field-label" for="vault-name">Nombre del Vault</label>
                <input
                  id="vault-name"
                  class="input"
                  bind:value={settings.vault_name}
                  placeholder="kivotos"
                />
              </div>
              <div>
                <label class="field-label" for="ts-url">URL Tailscale (opcional)</label>
                <input
                  id="ts-url"
                  class="input"
                  bind:value={settings.tailscale_url}
                  placeholder="http://pc-alex.tailnet.ts.net:7300"
                />
              </div>
              <div>
                <label class="field-label" for="pub-url">URL DNS público (opcional)</label>
                <input
                  id="pub-url"
                  class="input"
                  bind:value={settings.public_url}
                  placeholder="https://kivotos.alpefe.me"
                />
              </div>
            </div>

            {#if qrInfo}
              <div class="mt-5 flex flex-col items-center gap-3 rounded-[12px] border border-[var(--bezel)] bg-[var(--band-bg)] p-4 sm:flex-row">
                <div class="h-36 w-36 shrink-0 overflow-hidden rounded-[10px] border border-[var(--bezel)] bg-[#f6f6f2] p-1.5">
                  {@html qrInfo.svg}
                </div>
                <div class="min-w-0 flex-1 text-center sm:text-left">
                  <div class="kicker">QR de emparejamiento Android</div>
                  <p class="mono-meta mt-1 text-[11px]">
                    Escanea o copia el enlace en la app Android para cargar LAN + Tailscale + DNS
                    de golpe.
                  </p>
                  <button
                    type="button"
                    class="btn btn-sm mt-3"
                    on:click={() => copyText("connect_uri", qrInfo?.connect_uri)}
                  >
                    {copiedField === "connect_uri" ? "Enlace copiado ✓" : "Copiar kivotos://connect"}
                  </button>
                </div>
              </div>
            {/if}
          </div>

          <!-- Vault Access Password & Connected Devices -->
          <div class="well p-5">
            <div class="flex items-center justify-between">
              <h2 class="kicker">Contraseña de acceso remoto</h2>
              {#if settings.access_password_set}
                <span class="pill pill-lime">PROTEGIDO</span>
              {:else}
                <span class="pill pill-muted">SIN CLAVE</span>
              {/if}
            </div>
            <p class="lead-copy mt-2">
              Protege el catálogo, carátulas y descargas al exponer Kivotos por DNS o Tailscale.
              Los clientes reciben un token Bearer revocable (almacenado solo como SHA-256).
            </p>

            <div class="mt-4 space-y-3">
              <div>
                <label class="field-label" for="access-pw">
                  {settings.access_password_set ? "Cambiar contraseña de acceso" : "Nueva contraseña de acceso"}
                </label>
                <div class="flex gap-2">
                  <input
                    id="access-pw"
                    class="input"
                    type="password"
                    bind:value={newAccessPassword}
                    placeholder={settings.access_password_set ? "•••••••• (dejar vacío para mantener)" : "Contraseña para Android / DNS…"}
                  />
                  {#if settings.access_password_set}
                    <button
                      type="button"
                      class="btn-danger shrink-0"
                      on:click={clearAccessPassword}
                      disabled={saving}
                    >
                      Quitar
                    </button>
                  {/if}
                </div>
              </div>

              <label class="flex cursor-pointer items-start gap-3 rounded-[var(--radius-sm)] border border-[var(--hairline)] p-3">
                <input
                  type="checkbox"
                  class="mt-0.5 h-4 w-4 accent-[var(--accent)]"
                  bind:checked={settings.require_auth_on_lan}
                />
                <span>
                  <span class="block text-sm font-medium text-[var(--ink)]">
                    Exigir contraseña también en la LAN local
                  </span>
                  <span class="mono-meta mt-0.5 block text-[11px]">
                    Desactivado = Wi-Fi de casa sin login; Tailscale y DNS siempre protegidos.
                  </span>
                </span>
              </label>
            </div>

            {#if accessTokens.length > 0}
              <div class="mt-4 border-t border-[var(--hairline)] pt-3">
                <div class="kicker mb-2">Dispositivos conectados ({accessTokens.length})</div>
                <div class="flex flex-col gap-2">
                  {#each accessTokens as tok (tok.id)}
                    <div class="row-item justify-between py-2">
                      <div class="min-w-0">
                        <div class="truncate text-xs font-bold text-[var(--ink)]">{tok.name}</div>
                        <div class="mono-meta text-[11px]">
                          Último uso: {relativeTime(tok.last_used_at)}
                        </div>
                      </div>
                      <button
                        type="button"
                        class="btn-danger btn-sm shrink-0"
                        on:click={() => revokeDevice(tok.id)}
                      >
                        Revocar
                      </button>
                    </div>
                  {/each}
                </div>
              </div>
            {/if}
          </div>

          <!-- Remote Admin Token -->
          <div class="well p-5">
            <div class="flex items-center justify-between">
              <h2 class="kicker">Token de administrador remoto</h2>
              {#if settings.admin_token_from_env}
                <span class="pill pill-amber">ENV OVERRIDE</span>
              {:else if settings.admin_token_set}
                <span class="pill pill-lime">ACTIVO</span>
              {:else}
                <span class="pill pill-muted">SOLO LOCALHOST</span>
              {/if}
            </div>

            <p class="lead-copy mt-2">
              Permite administrar fuentes, escaneos, clasificación de mods y metadatos desde el
              móvil u otros dispositivos de tu LAN mediante la cabecera <code>X-Admin-Token</code>.
            </p>

            {#if settings.admin_token_from_env}
              <div class="notice-ok mt-3 text-xs">
                La variable de entorno <code>KIVOTOS_ADMIN_TOKEN</code> está activa y tiene
                prioridad sobre el token almacenado en SQLite.
              </div>
            {/if}

            <div class="mt-4">
              <label class="field-label" for="admin-token">Token</label>
              <div class="flex gap-2">
                {#if showToken}
                  <input
                    id="admin-token"
                    class="input"
                    type="text"
                    bind:value={settings.admin_token}
                    placeholder="Déjalo vacío para modo solo-localhost"
                  />
                {:else}
                  <input
                    id="admin-token"
                    class="input"
                    type="password"
                    bind:value={settings.admin_token}
                    placeholder={settings.admin_token_set ? "•••••••• (configurado)" : "Nuevo token…"}
                  />
                {/if}
                <button
                  type="button"
                  class="btn shrink-0"
                  on:click={() => (showToken = !showToken)}
                >
                  {showToken ? "Ocultar" : "Ver"}
                </button>
              </div>
            </div>

            <div class="mt-4 flex flex-wrap gap-2">
              <button type="button" class="btn" on:click={generateRandomToken}>
                Generar token
              </button>
              {#if settings.admin_token}
                <button
                  type="button"
                  class="btn"
                  on:click={() => copyText("token", settings?.admin_token)}
                >
                  {copiedField === "token" ? "Copiado ✓" : "Copiar token"}
                </button>
              {/if}
              {#if getAdminToken()}
                <button type="button" class="btn-danger" on:click={clearToken}>
                  Olvidar en este dispositivo
                </button>
              {/if}
            </div>
          </div>

          <!-- Server & System Diagnostics -->
          <div class="well p-5">
            <div class="flex items-center justify-between">
              <h2 class="kicker">Diagnóstico y rutas</h2>
              <span class="pill pill-coral">ARC / RUNTIME</span>
            </div>

            {#if sysInfo}
              <dl class="mt-4 divide-y divide-[var(--hairline)] font-mono text-xs">
                <div class="flex items-center justify-between gap-4 py-2.5">
                  <dt class="text-[var(--muted)]">Puerto HTTP</dt>
                  <dd class="text-[var(--ink)]">{sysInfo.port}</dd>
                </div>
                <div class="flex items-center justify-between gap-4 py-2.5">
                  <dt class="text-[var(--muted)]">Nivel de log</dt>
                  <dd class="text-[var(--ink)]">{sysInfo.log_level}</dd>
                </div>
                <div class="flex items-center justify-between gap-4 py-2.5">
                  <dt class="text-[var(--muted)]">Endpoint MCP</dt>
                  <dd class="flex items-center gap-2 text-[var(--ink)]">
                    <span class="break-all">{sysInfo.mcp_endpoint}</span>
                    <button
                      type="button"
                      class="btn-ghost btn-sm"
                      on:click={() => copyText("mcp", sysInfo?.mcp_endpoint)}
                    >
                      {copiedField === "mcp" ? "✓" : "Copiar"}
                    </button>
                  </dd>
                </div>
                <div class="py-2.5">
                  <dt class="text-[var(--muted)]">Base de datos SQLite</dt>
                  <dd class="mt-1 break-all text-[var(--ink-soft)]">{sysInfo.db_path}</dd>
                </div>
                <div class="py-2.5">
                  <dt class="text-[var(--muted)]">Caché de carátulas</dt>
                  <dd class="mt-1 break-all text-[var(--ink-soft)]">{sysInfo.media_dir}</dd>
                </div>
                <div class="flex items-center justify-between gap-4 py-2.5">
                  <dt class="text-[var(--muted)]">Resumen</dt>
                  <dd class="text-[var(--ink)]">
                    {sysInfo.sources_count} fuentes · {sysInfo.games_count} juegos ·
                    {sysInfo.mods_count} mods · {sysInfo.with_cover_count} carátulas
                  </dd>
                </div>
              </dl>
            {:else}
              <p class="mono-meta mt-4">Información del servidor no disponible.</p>
            {/if}
          </div>
        </div>
      {/if}

      <!-- Bottom save bar -->
      <div class="mt-6 flex flex-wrap items-center justify-between gap-3 border-t border-[var(--hairline)] pt-5">
        <p class="mono-meta text-[11px]">
          Los cambios de configuración del servidor se persisten en SQLite local.
        </p>
        <button
          type="button"
          class="btn-accent"
          on:click={save}
          disabled={saving || testingProvider !== null}
        >
          {#if saving}
            <span class="spinner" aria-hidden="true"></span>
            Guardando…
          {:else}
            Guardar configuración
          {/if}
        </button>
      </div>
    {/if}
  </div>
</section>
