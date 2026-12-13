<script lang="ts">
  import { createEventDispatcher, onMount } from "svelte";
  import ViewModeToggle from "../components/ViewModeToggle.svelte";
  import { api, formatSize, type Game, type Platform } from "../api";
  import {
    isCollection,
    modTypeLabel,
    modTypeTone,
    platformDisplayName,
    platformGlyph,
    platformPillTone,
  } from "../platformVisuals";

  const dispatch = createEventDispatcher<{ navigate: string }>();

  let mods: Game[] = [];
  let total = 0;
  let platforms: Platform[] = [];
  let loading = true;
  let error: string | null = null;

  let q = "";
  let platformFilter = "";
  let debounce: number | undefined;
  let lastSearch = "";
  let mode: "grid" | "list" = "grid";

  const modeStorageKey = "kivotos.mods.view-mode";

  async function loadMods() {
    loading = true;
    error = null;
    try {
      const page = await api.mods({
        platform: platformFilter || undefined,
        q: q.trim() || undefined,
        pageSize: 250,
      });
      mods = page.items;
      total = page.total;
    } catch (e) {
      error = (e as Error).message;
    } finally {
      loading = false;
    }
  }

  onMount(async () => {
    const saved = window.localStorage.getItem(modeStorageKey);
    if (saved === "grid" || saved === "list") mode = saved;
    const [plats] = await Promise.all([
      api.platforms().catch(() => [] as Platform[]),
      loadMods(),
    ]);
    platforms = plats.filter((p) => !p.is_collection && !isCollection(p.key));
  });

  $: if (q !== lastSearch) {
    lastSearch = q;
    window.clearTimeout(debounce);
    debounce = window.setTimeout(loadMods, 200);
  }

  function onPlatformChange() {
    loadMods();
  }

  function setMode(next: "grid" | "list") {
    mode = next;
    window.localStorage.setItem(modeStorageKey, next);
  }

  function idx(n: number): string {
    return String(n + 1).padStart(2, "0");
  }
</script>

<section>
  <div class="grid-band py-6 sm:py-8">
    <div class="container-arc">
      <div class="ds-top-screen px-5 py-5 sm:px-6 sm:py-6">
        <div class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
          <div class="flex items-center gap-4">
            <div class="ds-cart-badge ds-float-icon pill-violet h-14 w-14" style="border-radius: 14px;">
              MOD
            </div>
            <div>
              <div class="flex items-center gap-2">
                <span class="pill pill-violet">ADD-ON</span>
                <span class="kicker">PATCHES &amp; ROM HACKS</span>
              </div>
              <h1 class="display-h1 mt-1">Mods catalog</h1>
              <p class="mono-meta mt-0.5">
                {total || mods.length} {mods.length === 1 ? "item" : "items"} indexed
              </p>
            </div>
          </div>
          <ViewModeToggle {mode} onChange={setMode} />
        </div>
      </div>
    </div>
  </div>

  <div class="ds-hinge">
    <span class="ds-lr" aria-hidden="true">L</span>
    <span class="ds-hinge-line" aria-hidden="true"></span>
    <span class="ds-hinge-pill">▼ Touch Deck · Add-On Patches</span>
    <span class="ds-hinge-line" aria-hidden="true"></span>
    <span class="ds-lr" aria-hidden="true">R</span>
  </div>

  <div class="container-arc pt-6">
    <div class="flex flex-col gap-3 sm:flex-row sm:items-center">
      <input
        class="input sm:max-w-md"
        type="search"
        placeholder="Search mods, patches, translations…"
        bind:value={q}
      />
      <select
        class="input sm:w-56"
        bind:value={platformFilter}
        on:change={onPlatformChange}
        aria-label="Filter by platform"
      >
        <option value="">All platforms</option>
        {#each platforms as p (p.key)}
          <option value={p.key}>
            {platformDisplayName(p.key, p.display_name)}
          </option>
        {/each}
      </select>
    </div>
  </div>

  <div class="container-arc py-8">
    {#if loading}
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
        {#each Array(6) as _, i}
          <div class="well p-5" style={`--delay:${i * 25}ms`}>
            <div class="kicker">Loading</div>
            <div class="mt-3 h-5 w-40 rounded bg-[var(--band-bg)]"></div>
          </div>
        {/each}
      </div>
    {:else if error}
      <div class="notice-err">Failed to load mods: {error}</div>
    {:else if mods.length === 0}
      <div class="empty-state">
        <p class="font-mono text-sm text-[var(--ink)]">No mods found.</p>
        <p class="mt-1 text-xs">
          Patch files (.ips, .bps, .xdelta, .ups) and ROM hacks appear here automatically,
          or reclassify any title as a mod from its detail page.
        </p>
      </div>
    {:else if mode === "grid"}
      <div class="grid grid-cols-1 gap-3.5 sm:grid-cols-2 lg:grid-cols-3">
        {#each mods as m, i (m.id)}
          <div
            class="well flex flex-col justify-between p-4"
            style={`--delay:${Math.min(i, 12) * 24}ms`}
          >
            <div>
              <div class="flex items-center justify-between gap-2">
                <div class="flex flex-wrap items-center gap-1.5">
                  <span class={`pill pill-${modTypeTone(m.mod_type)}`}>
                    {modTypeLabel(m.mod_type)}
                  </span>
                  <span class={`pill pill-${platformPillTone(m.platform.key)}`}>
                    {platformGlyph(m.platform.key, m.platform.display_name)}
                  </span>
                </div>
                <span class="index-num text-xs">{idx(i)}</span>
              </div>

              <button
                type="button"
                class="mt-3 block w-full text-left"
                on:click={() => dispatch("navigate", `/games/${m.id}?from=mods`)}
              >
                <div class="line-clamp-2 text-[15px] font-medium leading-snug text-[var(--ink)] hover:underline">
                  {m.metadata?.title ?? m.display_title}
                </div>
                <div class="mt-1 truncate mono-meta text-[11px]">{m.file_name}</div>
              </button>

              {#if m.parent_game}
                <div class="mt-3">
                  <button
                    type="button"
                    class="inline-flex max-w-full items-center gap-1.5 rounded border border-[var(--hairline)] bg-[var(--band-bg)] px-2 py-1 text-left font-mono text-[11px] text-[var(--ink-soft)] transition hover:border-[var(--hairline-strong)] hover:text-[var(--ink)]"
                    on:click={() =>
                      dispatch("navigate", `/games/${m.parent_game?.id}?from=mods`)}
                    title={`Base game: ${m.parent_game.display_title}`}
                  >
                    <span class="kicker" style="font-size: 9px;">BASE</span>
                    <span class="truncate">{m.parent_game.display_title}</span>
                  </button>
                </div>
              {/if}
            </div>

            <div class="mt-4 flex items-center justify-between gap-2 border-t border-[var(--hairline)] pt-3">
              <span class="mono-meta text-[11px]">{formatSize(m.size_bytes)}</span>
              <div class="flex items-center gap-1.5">
                <button
                  type="button"
                  class="btn btn-sm"
                  on:click={() => dispatch("navigate", `/games/${m.id}?from=mods`)}
                >
                  Details
                </button>
                <a class="btn-primary btn-sm" href={api.downloadUrl(m.id)} download>
                  Download
                </a>
              </div>
            </div>
          </div>
        {/each}
      </div>
    {:else}
      <div class="flex flex-col gap-2">
        {#each mods as m, i (m.id)}
          <div class="row-item flex-wrap sm:flex-nowrap">
            <span class="index-num w-6 text-sm">{idx(i)}</span>
            <span class={`pill pill-${modTypeTone(m.mod_type)} shrink-0`}>
              {modTypeLabel(m.mod_type)}
            </span>
            <span class={`pill pill-${platformPillTone(m.platform.key)} w-12 shrink-0`}>
              {platformGlyph(m.platform.key, m.platform.display_name)}
            </span>

            <button
              type="button"
              class="min-w-0 flex-1 text-left"
              on:click={() => dispatch("navigate", `/games/${m.id}?from=mods`)}
            >
              <div class="truncate text-sm font-medium text-[var(--ink)] hover:underline">
                {m.metadata?.title ?? m.display_title}
              </div>
              <div class="truncate mono-meta text-[11px]">{m.file_name}</div>
            </button>

            {#if m.parent_game}
              <button
                type="button"
                class="pill pill-muted max-w-[180px] truncate hover:border-[var(--ink-soft)] hover:text-[var(--ink)]"
                on:click={() =>
                  dispatch("navigate", `/games/${m.parent_game?.id}?from=mods`)}
                title={`Base game: ${m.parent_game.display_title}`}
              >
                ↳ {m.parent_game.display_title}
              </button>
            {/if}

            <span class="mono-meta w-20 text-right">{formatSize(m.size_bytes)}</span>
            <a class="btn-primary btn-sm shrink-0" href={api.downloadUrl(m.id)} download>
              Download
            </a>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</section>
