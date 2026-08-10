<script lang="ts">
  import { createEventDispatcher, onMount } from "svelte";
  import { api, formatSize, relativeTime, type Game, type Platform } from "../api";
  import { platformDisplayName, platformGlyph } from "../platformVisuals";

  export let id: number;
  export let from: string | undefined;
  const dispatch = createEventDispatcher<{ navigate: string }>();

  let game: Game | null = null;
  let allPlatforms: Platform[] = [];
  let loading = true;
  let error: string | null = null;
  let session: { is_admin: boolean } = { is_admin: false };

  async function load() {
    loading = true;
    error = null;
    try {
      const [g, s] = await Promise.all([api.game(id), api.session()]);
      game = g;
      session = s;
      if (s.is_admin) allPlatforms = await api.platforms();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      loading = false;
    }
  }

  onMount(load);

  let savingPlatform = false;
  let scraping = false;

  async function scrape() {
    if (!game) return;
    scraping = true;
    error = null;
    try {
      await api.scrape.game(game.id);
      await load();
    } catch (err) {
      error = (err as Error).message;
    } finally {
      scraping = false;
    }
  }
  async function reclassify(e: Event) {
    const sel = e.target as HTMLSelectElement;
    const val = sel.value ? Number(sel.value) : null;
    if (!game) return;
    savingPlatform = true;
    try {
      await api.games_admin.setPlatform(game.id, val);
      await load();
    } catch (err) {
      error = (err as Error).message;
    } finally {
      savingPlatform = false;
    }
  }
</script>

<section>
  <button
    class="btn-ghost mb-4 px-2 text-xs"
    on:click={() => dispatch("navigate", from ? `/platforms/${encodeURIComponent(from)}` : `/platforms/${game?.platform.key ?? ""}`)}
  >
    ← Back
  </button>

  {#if loading}
    <div class="bento mt-4">
      <div class="cell span-6"><div class="cell-title">Loading…</div></div>
    </div>
  {:else if error}
    <p class="mt-8 text-rose-400">{error}</p>
  {:else if game}
    <div class="bento mt-4">
      <div class="hero-cell span-2 row-2 flex items-center justify-center text-center">
        <div>
          <div
            class="mx-auto mb-4 flex h-16 w-16 items-center justify-center rounded-2xl border text-base font-semibold"
            style={`color: ${game.platform.color}; border-color: ${game.platform.color}33; background: ${game.platform.color}1a`}
          >
            {platformGlyph(game.platform.key, game.platform.display_name)}
          </div>
          <p class="cell-eyebrow">{platformDisplayName(game.platform.key, game.platform.display_name)}</p>
        </div>
      </div>

      <div class="span-4">
        <p class="cell-eyebrow">Title</p>
        <h2 class="text-xl font-semibold tracking-tight">
          {game.metadata?.title ?? game.display_title}
        </h2>
        {#if game.metadata?.synopsis}
          <p class="mt-3 text-sm leading-relaxed text-zinc-300">{game.metadata.synopsis}</p>
        {/if}
        {#if game.metadata}
          <div class="mt-4 flex flex-wrap gap-x-6 gap-y-1 text-xs text-zinc-400">
            {#if game.metadata.developer}<span>Dev: <span class="text-zinc-200">{game.metadata.developer}</span></span>{/if}
            {#if game.metadata.publisher}<span>Pub: <span class="text-zinc-200">{game.metadata.publisher}</span></span>{/if}
            {#if game.metadata.release_date}<span>{game.metadata.release_date}</span>{/if}
            {#if game.metadata.rating}<span>★ {game.metadata.rating.toFixed(1)}</span>{/if}
            {#if game.metadata.players}<span>{game.metadata.players} players</span>{/if}
          </div>
          {#if game.metadata.genres}
            <p class="mt-2 text-xs text-cyan-400">{game.metadata.genres}</p>
          {/if}
        {/if}
        <div class="mt-6 flex items-center gap-3">
          <a class="btn-primary" href={api.downloadUrl(game.id)} download>
            Download
          </a>
          {#if session.is_admin}
            <button class="btn" on:click={scrape} disabled={scraping}>
              {scraping ? "Scraping…" : game.metadata ? "Re-scrape" : "Scrape metadata"}
            </button>
          {/if}
        </div>
      </div>

      {#if game.metadata?.cover_url}
        <div class="hero-cell span-2 flex items-center justify-center">
          <img
            src={game.metadata.cover_url}
            alt={game.display_title}
            class="max-h-72 rounded border border-[var(--hairline)] object-contain"
            loading="lazy"
          />
        </div>
      {/if}

      <div class="cell span-2">
        <p class="cell-eyebrow">File</p>
        <p class="break-all font-mono text-xs text-zinc-300">{game.file_name}</p>
      </div>

      <div class="cell span-2">
        <p class="cell-eyebrow">Size</p>
        <p class="cell-title">{formatSize(game.size_bytes)}</p>
      </div>

      <div class="cell span-2">
        <p class="cell-eyebrow">Last download</p>
        <p class="cell-title">{relativeTime(game.last_downloaded_at)}</p>
      </div>

      {#if session.is_admin}
        <div class="cell span-6">
          <p class="cell-eyebrow">Reclassify platform</p>
          <select
            class="input mt-2 max-w-md"
            value={game.platform.id}
            on:change={reclassify}
            disabled={savingPlatform}
          >
            {#each allPlatforms.filter((p) => !p.is_collection) as p (p.id)}
              <option value={p.id}>{p.display_name}</option>
            {/each}
            <option value="">(clear override)</option>
          </select>
        </div>
      {/if}
    </div>
  {/if}
</section>
