<script lang="ts">
  import { createEventDispatcher, onMount } from "svelte";
  import { api, formatSize, type Game } from "../api";
  import {
    modTypeLabel,
    modTypeTone,
    platformGlyph,
    platformPillTone,
  } from "../platformVisuals";

  export let key: string;
  const dispatch = createEventDispatcher<{ navigate: string }>();

  type ZoomMode = "large" | "compact" | "list";

  let games: Game[] = [];
  let total = 0;
  let loading = true;
  let error: string | null = null;
  let q = "";
  let kindFilter: "game" | "mod" | "all" = "game";
  let debounce: number | undefined;
  let lastSearch = "";
  let lastKey = "";
  let zoom: ZoomMode = "large";
  let focusedGame: Game | null = null;

  const modeStorageKey = "kivotos.platform.view-mode";

  async function load() {
    loading = true;
    error = null;
    try {
      const page = await api.games({
        platform: key,
        kind: kindFilter,
        q: q.trim() || undefined,
        pageSize: 250,
      });
      games = page.items;
      total = page.total;
      if (focusedGame && !games.some((g) => g.id === focusedGame?.id)) {
        focusedGame = null;
      }
    } catch (e) {
      error = (e as Error).message;
    } finally {
      loading = false;
    }
  }

  onMount(async () => {
    const saved = window.localStorage.getItem(modeStorageKey);
    if (saved === "list") zoom = "list";
    else if (saved === "compact") zoom = "compact";
    else zoom = "large";
    lastKey = key;
    await load();
  });

  $: if (key && lastKey && key !== lastKey) {
    lastKey = key;
    q = "";
    lastSearch = "";
    focusedGame = null;
    load();
  }

  $: if (q !== lastSearch) {
    lastSearch = q;
    window.clearTimeout(debounce);
    debounce = window.setTimeout(load, 200);
  }

  function setKind(next: "game" | "mod" | "all") {
    if (kindFilter === next) return;
    kindFilter = next;
    load();
  }

  function setZoom(next: ZoomMode) {
    zoom = next;
    window.localStorage.setItem(modeStorageKey, next === "large" ? "grid" : next);
  }

  function headingFromKey(v: string): string {
    if (v === "pokemon") return "Pokémon";
    if (v === "archive-unknown") return "Uncategorized";
    return v
      .replace(/-/g, " ")
      .replace(/\b\w/g, (m) => m.toUpperCase());
  }

  function eyebrowFromKey(v: string): string {
    return v === "pokemon" ? "FOLDER" : "SYSTEM";
  }

  function idx(n: number): string {
    return String(n + 1).padStart(2, "0");
  }
</script>

<section>
  <!-- 3DS UPPER SCREEN STAGE -->
  <div class="grid-band py-6 sm:py-8">
    <div class="container-arc">
      <div class="mb-3 flex items-center justify-between gap-2">
        <button
          type="button"
          class="btn btn-sm"
          on:click={() => dispatch("navigate", "/")}
        >
          ← HOME Menu
        </button>
        <span class="mono-meta text-[11px]">
          {total || games.length} {kindFilter === "mod" ? "mods" : kindFilter === "all" ? "items" : "games"}
        </span>
      </div>

      <div class="ds-top-screen px-5 py-5 sm:px-6 sm:py-6">
        {#if focusedGame}
          <div class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
            <div class="flex min-w-0 items-center gap-4">
              {#if focusedGame.metadata?.cover_url}
                <img
                  src={focusedGame.metadata.cover_url}
                  alt={focusedGame.metadata?.title ?? focusedGame.display_title}
                  class="ds-float-icon h-20 w-14 shrink-0 rounded-[8px] border border-[var(--hairline-strong)] object-cover shadow-sm"
                />
              {:else}
                <div
                  class={`ds-cart-badge ds-float-icon h-16 w-16 shrink-0 pill-${platformPillTone(focusedGame.platform.key)}`}
                >
                  {platformGlyph(focusedGame.platform.key, focusedGame.platform.display_name)}
                </div>
              {/if}
              <div class="min-w-0">
                <div class="flex flex-wrap items-center gap-1.5">
                  <span class={`pill pill-${platformPillTone(focusedGame.platform.key)}`}>
                    {platformGlyph(focusedGame.platform.key, focusedGame.platform.display_name)}
                  </span>
                  {#if (focusedGame.mod_count ?? 0) > 0}
                    <span class="pill pill-teal">
                      {focusedGame.mod_count} {focusedGame.mod_count === 1 ? "mod" : "mods"}
                    </span>
                  {/if}
                  {#if focusedGame.item_kind === "mod"}
                    <span class={`pill pill-${modTypeTone(focusedGame.mod_type)}`}>
                      {modTypeLabel(focusedGame.mod_type)}
                    </span>
                  {/if}
                </div>
                <h1 class="display-h2 mt-1.5 truncate">
                  {focusedGame.metadata?.title ?? focusedGame.display_title}
                </h1>
                <p class="mono-meta mt-0.5 truncate">
                  {formatSize(focusedGame.size_bytes)}
                  {#if focusedGame.metadata?.developer} · {focusedGame.metadata.developer}{/if}
                  {#if focusedGame.metadata?.release_date} · {focusedGame.metadata.release_date}{/if}
                </p>
              </div>
            </div>

            <div class="flex shrink-0 items-center gap-2">
              <button
                type="button"
                class="btn btn-sm"
                on:click={() =>
                  focusedGame &&
                  dispatch("navigate", `/games/${focusedGame.id}?from=${encodeURIComponent(key)}`)}
              >
                Details
              </button>
              <a
                class="btn-accent btn-sm"
                href={api.downloadUrl(focusedGame.id)}
                download
              >
                ▶ Download
              </a>
            </div>
          </div>
        {:else}
          <div class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
            <div class="flex items-center gap-4">
              <div
                class={`ds-cart-badge ds-float-icon h-14 w-14 pill-${platformPillTone(key)}`}
                style="border-radius: 14px;"
              >
                {platformGlyph(key, headingFromKey(key))}
              </div>
              <div>
                <div class="flex items-center gap-2">
                  <span class={`pill pill-${platformPillTone(key)}`}>{eyebrowFromKey(key)}</span>
                  <span class="kicker">UPPER SCREEN</span>
                </div>
                <h1 class="display-h1 mt-1">{headingFromKey(key)}</h1>
              </div>
            </div>
            <p class="mono-meta max-w-xs text-[11px] sm:text-right">
              Hover or select any cartridge below to preview artwork and specs on the upper screen.
            </p>
          </div>
        {/if}
      </div>
    </div>
  </div>

  <!-- 3DS DUAL-SCREEN HINGE (L / R) -->
  <div class="ds-hinge">
    <span class="ds-lr" aria-hidden="true">L</span>
    <span class="ds-hinge-line" aria-hidden="true"></span>
    <span class="ds-hinge-pill">▼ Touch Deck · Cartridges</span>
    <span class="ds-hinge-line" aria-hidden="true"></span>
    <span class="ds-lr" aria-hidden="true">R</span>
  </div>

  <!-- 3DS LOWER TOUCH SCREEN -->
  <div class="container-arc py-7">
    <div class="mb-5 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
      <div class="w-full sm:max-w-sm">
        <input
          class="input"
          type="search"
          placeholder="Search title or filename…"
          bind:value={q}
        />
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <div class="segmented" role="group" aria-label="Filter item kind">
          <button
            type="button"
            class="segmented-btn"
            class:is-active={kindFilter === "game"}
            on:click={() => setKind("game")}
          >
            Games
          </button>
          <button
            type="button"
            class="segmented-btn"
            class:is-active={kindFilter === "mod"}
            on:click={() => setKind("mod")}
          >
            Mods
          </button>
          <button
            type="button"
            class="segmented-btn"
            class:is-active={kindFilter === "all"}
            on:click={() => setKind("all")}
          >
            All
          </button>
        </div>

        <div class="segmented" role="group" aria-label="3DS grid zoom">
          <button
            type="button"
            class="segmented-btn"
            class:is-active={zoom === "large"}
            on:click={() => setZoom("large")}
          >
            ■ L
          </button>
          <button
            type="button"
            class="segmented-btn"
            class:is-active={zoom === "compact"}
            on:click={() => setZoom("compact")}
          >
            ⊞ S
          </button>
          <button
            type="button"
            class="segmented-btn"
            class:is-active={zoom === "list"}
            on:click={() => setZoom("list")}
          >
            ☰ List
          </button>
        </div>
      </div>
    </div>

    {#if loading}
      <div class="grid grid-cols-2 gap-3.5 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5">
        {#each Array(10) as _, i}
          <div class="ds-tile p-2.5" style={`--delay:${i * 20}ms`}>
            <div class="cover-frame"></div>
            <div class="mt-3 h-4 w-3/4 rounded bg-[var(--band-bg)]"></div>
          </div>
        {/each}
      </div>
    {:else if error}
      <div class="notice-err">Failed to load items: {error}</div>
    {:else if games.length === 0}
      <div class="empty-state">
        <p class="font-mono text-sm text-[var(--ink)]">No matching items.</p>
        {#if kindFilter !== "all" || q.trim()}
          <button
            type="button"
            class="btn btn-sm mt-3"
            on:click={() => {
              q = "";
              kindFilter = "all";
              load();
            }}
          >
            Reset filters
          </button>
        {/if}
      </div>
    {:else if zoom === "large" || zoom === "compact"}
      <div
        class={zoom === "compact"
          ? "grid grid-cols-3 gap-2.5 sm:grid-cols-4 md:grid-cols-6 lg:grid-cols-7"
          : "grid grid-cols-2 gap-3.5 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5"}
      >
        {#each games as g, i (g.id)}
          <button
            type="button"
            class="ds-tile flex flex-col p-2"
            class:is-selected={focusedGame?.id === g.id}
            style={`--delay:${Math.min(i, 16) * 18}ms`}
            on:mouseenter={() => (focusedGame = g)}
            on:focus={() => (focusedGame = g)}
            on:click={() =>
              dispatch("navigate", `/games/${g.id}?from=${encodeURIComponent(key)}`)}
          >
            <div class="cover-frame">
              {#if g.metadata?.cover_url}
                <img
                  src={g.metadata.cover_url}
                  alt={g.metadata?.title ?? g.display_title}
                  loading="lazy"
                />
              {:else}
                <div class="flex h-full w-full flex-col justify-between p-3">
                  <div class="flex items-center justify-between gap-1">
                    <span class={`pill pill-${platformPillTone(g.platform.key)}`}>
                      {platformGlyph(g.platform.key, g.platform.display_name)}
                    </span>
                    <span class="index-num text-[10px]">{idx(i)}</span>
                  </div>
                  <div class="cart-title line-clamp-4 text-[13px] leading-snug">
                    {g.metadata?.title ?? g.display_title}
                  </div>
                  <div class="mono-meta truncate text-[10px]">
                    {g.extension}
                  </div>
                </div>
              {/if}

              {#if (g.mod_count ?? 0) > 0}
                <span class="pill pill-teal absolute right-1.5 top-1.5 shadow-sm">
                  {g.mod_count}m
                </span>
              {:else if g.item_kind === "mod"}
                <span class={`pill pill-${modTypeTone(g.mod_type)} absolute right-1.5 top-1.5 shadow-sm`}>
                  {modTypeLabel(g.mod_type)}
                </span>
              {/if}
            </div>

            {#if zoom === "large"}
              <div class="mt-2.5 flex flex-1 flex-col justify-between px-0.5">
                <div
                  class="cart-title line-clamp-2 text-[12px] leading-snug"
                  title={g.metadata?.title ?? g.display_title}
                >
                  {g.metadata?.title ?? g.display_title}
                </div>
                <div class="mt-1.5 flex items-center justify-between gap-2 mono-meta text-[11px]">
                  <span>{formatSize(g.size_bytes)}</span>
                  {#if g.last_downloaded_at}
                    <span class="pill pill-lime" title="Downloaded">DL</span>
                  {/if}
                </div>
              </div>
            {:else}
              <div
                class="cart-title mt-1.5 w-full truncate px-0.5 text-[11px]"
                title={g.metadata?.title ?? g.display_title}
              >
                {g.metadata?.title ?? g.display_title}
              </div>
            {/if}
          </button>
        {/each}
      </div>
    {:else}
      <div class="flex flex-col gap-2">
        {#each games as g, i (g.id)}
          <button
            type="button"
            class="row-item row-item-interactive"
            on:mouseenter={() => (focusedGame = g)}
            on:focus={() => (focusedGame = g)}
            on:click={() =>
              dispatch("navigate", `/games/${g.id}?from=${encodeURIComponent(key)}`)}
          >
            <span class="index-num w-6 text-xs">{idx(i)}</span>

            {#if g.metadata?.cover_url}
              <img
                src={g.metadata.cover_url}
                alt=""
                class="h-10 w-7 shrink-0 rounded-[5px] border border-[var(--hairline)] object-cover"
                loading="lazy"
              />
            {:else}
              <span class={`pill pill-${platformPillTone(g.platform.key)} w-12 shrink-0`}>
                {platformGlyph(g.platform.key, g.platform.display_name)}
              </span>
            {/if}

            <div class="min-w-0 flex-1">
              <div class="truncate text-sm font-bold text-[var(--ink)]">
                {g.metadata?.title ?? g.display_title}
              </div>
              <div class="truncate mono-meta text-[11px]">{g.file_name}</div>
            </div>

            {#if g.item_kind === "mod"}
              <span class={`pill pill-${modTypeTone(g.mod_type)}`}>
                {modTypeLabel(g.mod_type)}
              </span>
            {/if}
            {#if (g.mod_count ?? 0) > 0}
              <span class="pill pill-teal">
                {g.mod_count} {g.mod_count === 1 ? "mod" : "mods"}
              </span>
            {/if}
            <span class="mono-meta w-20 text-right">{formatSize(g.size_bytes)}</span>
            {#if g.last_downloaded_at}
              <span class="pill pill-lime">DL</span>
            {/if}
          </button>
        {/each}
      </div>
    {/if}
  </div>
</section>
