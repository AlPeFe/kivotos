<script lang="ts">
  import { createEventDispatcher, onMount } from "svelte";
  import { api, type MetadataStats, type Platform } from "../api";
  import {
    isCollection,
    platformDisplayName,
    platformGlyph,
    platformPillTone,
  } from "../platformVisuals";

  const dispatch = createEventDispatcher<{ navigate: string }>();

  type ZoomMode = "large" | "compact" | "list";

  interface PreviewItem {
    title: string;
    glyph: string;
    tone: string;
    subtitle: string;
    badge: string;
    route: string;
  }

  let platforms: Platform[] = [];
  let stats: MetadataStats | null = null;
  let loading = true;
  let error: string | null = null;
  let zoom: ZoomMode = "large";
  let focused: PreviewItem | null = null;

  const modeStorageKey = "kivotos.home.view-mode";

  onMount(async () => {
    const saved = window.localStorage.getItem(modeStorageKey);
    if (saved === "list") zoom = "list";
    else if (saved === "compact") zoom = "compact";
    else zoom = "large";

    try {
      const [list, st] = await Promise.all([
        api.platforms(),
        api.metadataStats().catch(() => null),
      ]);
      platforms = list;
      stats = st;
    } catch (e) {
      error = (e as Error).message;
    } finally {
      loading = false;
    }
  });

  function setZoom(next: ZoomMode) {
    zoom = next;
    window.localStorage.setItem(modeStorageKey, next === "large" ? "grid" : next);
  }

  function idx(n: number): string {
    return String(n + 1).padStart(2, "0");
  }

  function previewPlatform(p: Platform) {
    focused = {
      title: platformDisplayName(p.key, p.display_name),
      glyph: platformGlyph(p.key, p.display_name),
      tone: platformPillTone(p.key),
      subtitle: `${p.game_count} ${p.game_count === 1 ? "game" : "games"}${
        (p.mod_count ?? 0) > 0 ? ` · ${p.mod_count} mods` : ""
      }`,
      badge: p.is_collection ? "FOLDER" : "SYSTEM",
      route: `/platforms/${encodeURIComponent(p.key)}`,
    };
  }

  function previewModsFolder() {
    focused = {
      title: "Mods & ROM Hacks",
      glyph: "MOD",
      tone: "violet",
      subtitle: `${totalMods} ${totalMods === 1 ? "patch or hack" : "patches & hacks"} indexed`,
      badge: "ADD-ON FOLDER",
      route: "/mods",
    };
  }

  $: regularPlatforms = platforms.filter((p) => !p.is_collection && !isCollection(p.key));
  $: collections = platforms.filter(
    (p) => (p.is_collection || isCollection(p.key)) && p.key !== "mods",
  );
  $: totalGames =
    stats?.total_games ?? regularPlatforms.reduce((acc, p) => acc + p.game_count, 0);
  $: totalMods =
    stats?.total_mods ?? regularPlatforms.reduce((acc, p) => acc + (p.mod_count ?? 0), 0);
</script>

<section>
  <!-- 3DS UPPER SCREEN STAGE -->
  <div class="grid-band py-7 sm:py-9">
    <div class="container-arc">
      <div class="ds-top-screen px-5 py-6 sm:px-7 sm:py-7">
        <div class="flex flex-col gap-6 md:flex-row md:items-center md:justify-between">
          {#if focused}
            <div class="flex items-center gap-5">
              <div
                class={`ds-cart-badge ds-float-icon h-16 w-16 text-base pill-${focused.tone}`}
                style="border-radius: 16px;"
              >
                {focused.glyph}
              </div>
              <div class="min-w-0">
                <div class="flex items-center gap-2">
                  <span class={`pill pill-${focused.tone}`}>{focused.badge}</span>
                  <span class="kicker">UPPER SCREEN</span>
                </div>
                <h1 class="display-h1 mt-1.5 truncate">{focused.title}</h1>
                <p class="mono-meta mt-1 text-[var(--ink-soft)]">{focused.subtitle}</p>
              </div>
            </div>

            <div class="flex items-center gap-2 md:shrink-0">
              <button
                type="button"
                class="btn-accent"
                on:click={() => focused && dispatch("navigate", focused.route)}
              >
                ▶ Open
              </button>
            </div>
          {:else}
            <div class="flex items-center gap-5">
              <div
                class="ds-cart-badge ds-float-icon pill-coral h-16 w-16 text-base"
                style="border-radius: 16px;"
              >
                KV
              </div>
              <div>
                <div class="flex items-center gap-2">
                  <span class="pill pill-coral">HOME MENU</span>
                  <span class="kicker">LOCAL ROM VAULT</span>
                </div>
                <h1 class="display-h1 mt-1.5">kivotos</h1>
                <p class="lead-copy mt-1 max-w-lg">
                  Select a system cartridge or folder below to browse games, covers, and mods.
                </p>
              </div>
            </div>

            <div class="grid grid-cols-4 gap-2 sm:gap-2.5 md:shrink-0">
              <div class="rounded-[12px] border border-[var(--hairline)] bg-[var(--tile-bg)] px-3 py-2 text-center">
                <div class="kicker text-[9px]">SYS</div>
                <div class="index-num mt-0.5 text-lg text-[var(--ink)]">{regularPlatforms.length}</div>
              </div>
              <div class="rounded-[12px] border border-[var(--hairline)] bg-[var(--tile-bg)] px-3 py-2 text-center">
                <div class="kicker text-[9px]">GAMES</div>
                <div class="index-num mt-0.5 text-lg text-[var(--ink)]">{totalGames}</div>
              </div>
              <div class="rounded-[12px] border border-[var(--hairline)] bg-[var(--tile-bg)] px-3 py-2 text-center">
                <div class="kicker text-[9px]">MODS</div>
                <div class="index-num mt-0.5 text-lg text-[var(--ink)]">{totalMods}</div>
              </div>
              <div class="rounded-[12px] border border-[var(--hairline)] bg-[var(--tile-bg)] px-3 py-2 text-center">
                <div class="kicker text-[9px]">ART</div>
                <div class="index-num mt-0.5 text-lg text-[var(--ink)]">
                  {stats ? stats.with_cover : "—"}
                </div>
              </div>
            </div>
          {/if}
        </div>
      </div>
    </div>
  </div>

  <!-- 3DS DUAL-SCREEN HINGE (L / R) -->
  <div class="ds-hinge">
    <span class="ds-lr" aria-hidden="true">L</span>
    <span class="ds-hinge-line" aria-hidden="true"></span>
    <span class="ds-hinge-pill">▼ Touch Deck · HOME Grid</span>
    <span class="ds-hinge-line" aria-hidden="true"></span>
    <span class="ds-lr" aria-hidden="true">R</span>
  </div>

  <!-- 3DS LOWER TOUCH SCREEN -->
  <div class="container-arc py-7">
    <div class="mb-5 flex flex-wrap items-center justify-between gap-3">
      <div class="flex items-center gap-2">
        <h2 class="kicker">Systems ({regularPlatforms.length})</h2>
        {#if focused}
          <button
            type="button"
            class="btn-ghost btn-sm"
            on:click={() => (focused = null)}
          >
            Reset preview
          </button>
        {/if}
      </div>

      <!-- 3DS Grid Zoom Switcher -->
      <div class="segmented" role="group" aria-label="3DS grid density">
        <button
          type="button"
          class="segmented-btn"
          class:is-active={zoom === "large"}
          on:click={() => setZoom("large")}
          title="Large tiles"
        >
          ■ L
        </button>
        <button
          type="button"
          class="segmented-btn"
          class:is-active={zoom === "compact"}
          on:click={() => setZoom("compact")}
          title="Compact 3DS tiles"
        >
          ⊞ S
        </button>
        <button
          type="button"
          class="segmented-btn"
          class:is-active={zoom === "list"}
          on:click={() => setZoom("list")}
          title="List view"
        >
          ☰ List
        </button>
      </div>
    </div>

    {#if loading}
      <div class="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-4">
        {#each Array(8) as _, i}
          <div class="ds-tile p-4" style={`--delay:${i * 25}ms`}>
            <div class="ds-cart-badge bg-[var(--band-bg)] text-[var(--muted)]">··</div>
            <div class="mt-4 h-4 w-24 rounded bg-[var(--band-bg)]"></div>
          </div>
        {/each}
      </div>
    {:else if error}
      <div class="notice-err">Failed to load library: {error}</div>
    {:else if platforms.length === 0}
      <div class="empty-state">
        <p class="font-mono text-sm text-[var(--ink)]">No ROMs indexed yet.</p>
        <p class="mt-1 text-xs">Add a folder in Sources and run a scan.</p>
        <button
          type="button"
          class="btn-accent mt-4"
          on:click={() => dispatch("navigate", "/sources")}
        >
          Open Sources
        </button>
      </div>
    {:else}
      {#if zoom === "large"}
        <div class="grid grid-cols-1 gap-3.5 sm:grid-cols-2 lg:grid-cols-3">
          {#each regularPlatforms as p, i (p.key)}
            <button
              type="button"
              class="ds-tile flex flex-col justify-between p-4"
              style={`--delay:${Math.min(i, 12) * 24}ms`}
              on:mouseenter={() => previewPlatform(p)}
              on:focus={() => previewPlatform(p)}
              on:click={() => dispatch("navigate", `/platforms/${encodeURIComponent(p.key)}`)}
            >
              <div class="flex w-full items-start justify-between gap-3">
                <span class={`ds-cart-badge pill-${platformPillTone(p.key)}`}>
                  {platformGlyph(p.key, p.display_name)}
                </span>
                <span class="index-num text-xs">{idx(i)}</span>
              </div>

              <div class="mt-5">
                <div class="cart-title truncate text-[15px]">
                  {platformDisplayName(p.key, p.display_name)}
                </div>
                <div class="mt-1.5 flex flex-wrap items-center gap-2 mono-meta">
                  <span>{p.game_count} {p.game_count === 1 ? "game" : "games"}</span>
                  {#if (p.mod_count ?? 0) > 0}
                    <span class="pill pill-violet">
                      {p.mod_count} {p.mod_count === 1 ? "mod" : "mods"}
                    </span>
                  {/if}
                </div>
              </div>
            </button>
          {/each}
        </div>
      {:else if zoom === "compact"}
        <div class="grid grid-cols-2 gap-3 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6">
          {#each regularPlatforms as p, i (p.key)}
            <button
              type="button"
              class="ds-tile flex flex-col items-center justify-center gap-2.5 p-3.5 text-center"
              style={`--delay:${Math.min(i, 16) * 18}ms`}
              on:mouseenter={() => previewPlatform(p)}
              on:focus={() => previewPlatform(p)}
              on:click={() => dispatch("navigate", `/platforms/${encodeURIComponent(p.key)}`)}
            >
              <span class={`ds-cart-badge pill-${platformPillTone(p.key)}`}>
                {platformGlyph(p.key, p.display_name)}
              </span>
              <div class="cart-title w-full truncate text-xs">
                {platformDisplayName(p.key, p.display_name)}
              </div>
              <div class="mono-meta text-[11px]">
                {p.game_count}{(p.mod_count ?? 0) > 0 ? ` + ${p.mod_count}m` : ""}
              </div>
            </button>
          {/each}
        </div>
      {:else}
        <div class="flex flex-col gap-2">
          {#each regularPlatforms as p, i (p.key)}
            <button
              type="button"
              class="row-item row-item-interactive"
              on:mouseenter={() => previewPlatform(p)}
              on:focus={() => previewPlatform(p)}
              on:click={() => dispatch("navigate", `/platforms/${encodeURIComponent(p.key)}`)}
            >
              <span class="index-num w-6 text-xs">{idx(i)}</span>
              <span class={`pill pill-${platformPillTone(p.key)} w-12`}>
                {platformGlyph(p.key, p.display_name)}
              </span>
              <span class="flex-1 truncate text-sm font-bold text-[var(--ink)]">
                {platformDisplayName(p.key, p.display_name)}
              </span>
              {#if (p.mod_count ?? 0) > 0}
                <span class="pill pill-violet">
                  {p.mod_count} {p.mod_count === 1 ? "mod" : "mods"}
                </span>
              {/if}
              <span class="mono-meta w-20 text-right">
                {p.game_count} {p.game_count === 1 ? "game" : "games"}
              </span>
            </button>
          {/each}
        </div>
      {/if}

      <!-- 3DS Folders: Virtual Collections & Mods Catalog -->
      <div class="mt-10">
        <div class="mb-4 flex items-baseline justify-between">
          <h2 class="kicker">Folders &amp; Add-On Catalogs</h2>
        </div>

        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {#each collections as c, i (c.key)}
            <button
              type="button"
              class="ds-folder flex flex-col justify-between p-4"
              style={`--delay:${i * 24}ms`}
              on:mouseenter={() => previewPlatform(c)}
              on:focus={() => previewPlatform(c)}
              on:click={() => dispatch("navigate", `/platforms/${encodeURIComponent(c.key)}`)}
            >
              <div class="flex w-full items-start justify-between gap-2">
                <span class={`ds-cart-badge pill-${platformPillTone(c.key)}`}>
                  {platformGlyph(c.key, c.display_name)}
                </span>
                <span class="pill pill-muted">FOLDER</span>
              </div>
              <div class="mt-4">
                <div class="cart-title truncate text-[15px]">
                  {platformDisplayName(c.key, c.display_name)}
                </div>
                <div class="mt-1 mono-meta">
                  {c.game_count} {c.game_count === 1 ? "title" : "titles"} across systems
                </div>
              </div>
            </button>
          {/each}

          <button
            type="button"
            class="ds-folder flex flex-col justify-between p-4"
            on:mouseenter={previewModsFolder}
            on:focus={previewModsFolder}
            on:click={() => dispatch("navigate", "/mods")}
          >
            <div class="flex w-full items-start justify-between gap-2">
              <span class="ds-cart-badge pill-violet">MOD</span>
              <span class="pill pill-muted">ADD-ON</span>
            </div>
            <div class="mt-4">
              <div class="cart-title text-[15px]">Mods &amp; ROM Hacks</div>
              <div class="mt-1 mono-meta">
                {totalMods} {totalMods === 1 ? "patch or hack" : "patches & hacks"} indexed
              </div>
            </div>
          </button>
        </div>
      </div>
    {/if}
  </div>
</section>
