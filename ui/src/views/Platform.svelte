<script lang="ts">
  import { createEventDispatcher, onMount } from "svelte";
  import ViewModeToggle from "../components/ViewModeToggle.svelte";
  import { api, formatSize, type Game } from "../api";
  import { platformDisplayName, platformGlyph } from "../platformVisuals";

  export let key: string;
  const dispatch = createEventDispatcher<{ navigate: string }>();

  let games: Game[] = [];
  let loading = true;
  let error: string | null = null;
  let q = "";
  let debounce: number | undefined;
  let lastSearch = "";
  let mode: "grid" | "list" = "grid";

  const modeStorageKey = "kivotos.platform.view-mode";

  async function load() {
    loading = true;
    error = null;
    try {
      const page = await api.games({ platform: key, q: q.trim() || undefined, pageSize: 200 });
      games = page.items;
    } catch (e) {
      error = (e as Error).message;
    } finally {
      loading = false;
    }
  }

  onMount(async () => {
    const saved = window.localStorage.getItem(modeStorageKey);
    if (saved === "grid" || saved === "list") mode = saved;
    await load();
  });

  $: if (q !== lastSearch) {
    lastSearch = q;
    window.clearTimeout(debounce);
    debounce = window.setTimeout(load, 220);
  }

  function setMode(next: "grid" | "list") {
    mode = next;
    window.localStorage.setItem(modeStorageKey, next);
  }

  function headingFromKey(v: string): string {
    if (v === "pokemon") return "Pokémon";
    if (v === "archive-unknown") return "Sin categoria";
    return v
      .replace(/-/g, " ")
      .replace(/\b\w/g, (m) => m.toUpperCase());
  }

  function eyebrowFromKey(v: string): string {
    return v === "pokemon" ? "Collection" : "Platform";
  }

  function idx(n: number): string {
    return String(n + 1).padStart(3, "0");
  }
</script>

<section>
  <button class="btn-ghost mb-4 px-2 text-xs" on:click={() => dispatch("navigate", "/")}>
    ← Library
  </button>

  <div class="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
    <div>
      <p class="eyebrow">{eyebrowFromKey(key)}</p>
      <h1 class="section-title mt-1">{headingFromKey(key)}</h1>
      <p class="section-subtitle">{games.length} games</p>
    </div>
    <ViewModeToggle {mode} onChange={setMode} />
  </div>

  <div class="mt-6">
    <input class="input max-w-md" placeholder="Search…" bind:value={q} />
  </div>

  {#if loading}
    <div class="bento mt-6">
      {#each Array(8) as _, i}
        <div class="cell span-2" style={`--delay:${i * 30}ms`}>
          <div class="cell-accent">···</div>
          <div class="cell-title">Loading</div>
        </div>
      {/each}
    </div>
  {:else if error}
    <p class="mt-8 text-rose-400">Failed to load: {error}</p>
  {:else if games.length === 0}
    <div class="empty-state mt-6">
      <p class="text-sm">No games match.</p>
    </div>
  {:else if mode === "grid"}
    <div class="bento mt-6">
      {#each games as g, i (g.id)}
        <button
          class="cell is-interactive span-2"
          style={`--delay:${Math.min(i, 16) * 26}ms`}
          on:click={() => dispatch("navigate", `/games/${g.id}?from=${encodeURIComponent(key)}`)}
        >
          <span class="cell-idx">{idx(i)}</span>
          <div
            class="cell-accent"
            style={`color: ${g.platform.color}; border-color: ${g.platform.color}33; background: ${g.platform.color}1a`}
          >
            {platformGlyph(g.platform.key, g.platform.display_name)}
          </div>
          <div class="cell-title" title={g.display_title}>{g.display_title}</div>
          <div class="cell-meta">
            {formatSize(g.size_bytes)}
            {#if g.last_downloaded_at}<span class="ml-1 text-cyan-400">●</span>{/if}
          </div>
        </button>
      {/each}
    </div>
  {:else}
    <div class="mt-6 flex flex-col gap-2">
      {#each games as g, i (g.id)}
        <button
          class="row-list is-interactive"
          style={`animation: cell-in 240ms cubic-bezier(0.2, 0.85, 0.2, 1) ${Math.min(i, 16) * 18}ms both`}
          on:click={() => dispatch("navigate", `/games/${g.id}?from=${encodeURIComponent(key)}`)}
        >
          <span class="font-mono text-[11px] text-zinc-500">{idx(i)}</span>
          <span
            class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border text-[10px] font-semibold"
            style={`color: ${g.platform.color}; border-color: ${g.platform.color}33; background: ${g.platform.color}1a`}
          >
            {platformGlyph(g.platform.key, g.platform.display_name)}
          </span>
          <span class="flex-1 truncate text-sm font-semibold" title={g.display_title}>{g.display_title}</span>
          <span class="text-xs text-zinc-400">{formatSize(g.size_bytes)}</span>
          {#if g.last_downloaded_at}<span class="text-cyan-400">●</span>{/if}
        </button>
      {/each}
    </div>
  {/if}
</section>
