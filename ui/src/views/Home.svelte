<script lang="ts">
  import { createEventDispatcher, onMount } from "svelte";
  import { api, type Platform } from "../api";
  import ViewModeToggle from "../components/ViewModeToggle.svelte";
  import { platformDisplayName, platformGlyph } from "../platformVisuals";

  const dispatch = createEventDispatcher<{ navigate: string }>();

  let platforms: Platform[] = [];
  let loading = true;
  let error: string | null = null;
  let mode: "grid" | "list" = "grid";

  const modeStorageKey = "kivotos.home.view-mode";

  onMount(async () => {
    const saved = window.localStorage.getItem(modeStorageKey);
    if (saved === "grid" || saved === "list") mode = saved;
    try {
      platforms = await api.platforms();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      loading = false;
    }
  });

  function setMode(next: "grid" | "list") {
    mode = next;
    window.localStorage.setItem(modeStorageKey, next);
  }

  function idx(n: number): string {
    return String(n + 1).padStart(3, "0");
  }
</script>

<section>
  <div class="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
    <div>
      <p class="eyebrow">Library</p>
      <h1 class="section-title mt-1">Your collection</h1>
      <p class="section-subtitle">{platforms.length} platforms indexed</p>
    </div>
    <ViewModeToggle {mode} onChange={setMode} />
  </div>

  {#if loading}
    <div class="bento mt-6">
      {#each Array(6) as _, i}
        <div class="cell" style={`--delay:${i * 40}ms`}>
          <div class="cell-accent">···</div>
          <div class="cell-title">Loading</div>
        </div>
      {/each}
    </div>
  {:else if error}
    <p class="mt-8 text-rose-400">Failed to load: {error}</p>
  {:else if platforms.length === 0}
    <div class="empty-state mt-6">
      <p class="text-sm">No ROMs indexed yet.</p>
      <p class="mt-1 text-xs">Add a folder from Sources and scan it.</p>
    </div>
  {:else if mode === "grid"}
    <div class="bento mt-6">
      {#each platforms as p, i (p.key)}
        <button
          class="cell is-interactive span-2 {p.is_collection ? 'cell-pokemon' : ''}"
          style={`--delay:${Math.min(i, 12) * 36}ms`}
          on:click={() => dispatch("navigate", `/platforms/${p.key}`)}
        >
          <span class="cell-idx">{idx(i)}</span>
          <div class="cell-accent" style={`color: ${p.color}; border-color: ${p.color}33; background: ${p.color}1a`}>
            {platformGlyph(p.key, p.display_name)}
          </div>
          <div class="cell-title">{platformDisplayName(p.key, p.display_name)}</div>
          <div class="cell-meta">
            {#if p.is_collection}<span class="cell-tag">collection</span>{/if}
            {p.game_count} games
          </div>
        </button>
      {/each}
    </div>
  {:else}
    <div class="mt-6 flex flex-col gap-2">
      {#each platforms as p, i (p.key)}
        <button
          class="row-list is-interactive {p.is_collection ? 'row-pokemon' : ''}"
          style={`animation: cell-in 280ms cubic-bezier(0.2, 0.85, 0.2, 1) ${Math.min(i, 12) * 24}ms both`}
          on:click={() => dispatch("navigate", `/platforms/${p.key}`)}
        >
          <span class="font-mono text-[11px] text-zinc-500">{idx(i)}</span>
          <span
            class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border text-[10px] font-semibold"
            style={`color: ${p.color}; border-color: ${p.color}33; background: ${p.color}1a`}
          >
            {platformGlyph(p.key, p.display_name)}
          </span>
          <span class="flex-1 truncate text-sm font-semibold">{platformDisplayName(p.key, p.display_name)}</span>
          <span class="text-xs text-zinc-400">
            {#if p.is_collection}<span class="cell-tag">collection</span>{/if}
            {p.game_count} games
          </span>
        </button>
      {/each}
    </div>
  {/if}
</section>
