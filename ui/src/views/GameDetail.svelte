<script lang="ts">
  import { createEventDispatcher, onMount } from "svelte";
  import {
    api,
    formatSize,
    relativeTime,
    type Game,
    type ItemKind,
    type Platform,
  } from "../api";
  import {
    isCollection,
    modTypeLabel,
    modTypeTone,
    platformDisplayName,
    platformGlyph,
    platformPillTone,
  } from "../platformVisuals";

  export let id: number;
  export let from: string | undefined;
  const dispatch = createEventDispatcher<{ navigate: string }>();

  let game: Game | null = null;
  let allPlatforms: Platform[] = [];
  let loading = true;
  let error: string | null = null;
  let notice: string | null = null;
  let session: { is_admin: boolean } = { is_admin: false };

  let loadedId: number | null = null;

  // Admin action states
  let savingPlatform = false;
  let savingClass = false;
  let scraping = false;
  let scrapeQuery = "";

  // Parent game linker (when item is a mod)
  let parentSearch = "";
  let parentCandidates: Game[] = [];
  let searchingParent = false;

  // Link existing mod to this game (when item is a game)
  let showLinkMod = false;
  let modSearch = "";
  let modCandidates: Game[] = [];
  let searchingMods = false;

  async function load(targetId: number) {
    loading = true;
    error = null;
    loadedId = targetId;
    try {
      const [g, s] = await Promise.all([api.game(targetId), api.session()]);
      game = g;
      session = s;
      scrapeQuery = "";
      if (s.is_admin && allPlatforms.length === 0) {
        allPlatforms = await api.platforms();
      }
    } catch (e) {
      error = (e as Error).message;
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    load(id);
  });

  $: if (loadedId !== null && id !== loadedId) {
    notice = null;
    showLinkMod = false;
    modSearch = "";
    modCandidates = [];
    parentSearch = "";
    parentCandidates = [];
    load(id);
  }

  async function scrape(force = false) {
    if (!game) return;
    scraping = true;
    error = null;
    notice = null;
    try {
      const customQuery = scrapeQuery.trim();
      const res = await api.scrape.game(game.id, {
        query: customQuery || undefined,
        force,
      });
      notice = res.scraped
        ? `Metadata updated${res.title ? `: ${res.title}` : ""}.`
        : res.message || "No metadata match found.";
      await load(game.id);
    } catch (err) {
      error = (err as Error).message;
    } finally {
      scraping = false;
    }
  }

  async function reclassifyPlatform(e: Event) {
    const sel = e.target as HTMLSelectElement;
    const val = sel.value ? Number(sel.value) : null;
    if (!game) return;
    savingPlatform = true;
    error = null;
    notice = null;
    try {
      await api.games_admin.setPlatform(game.id, val);
      notice = "Platform updated.";
      await load(game.id);
    } catch (err) {
      error = (err as Error).message;
    } finally {
      savingPlatform = false;
    }
  }

  async function setItemKind(kind: ItemKind) {
    if (!game) return;
    savingClass = true;
    error = null;
    notice = null;
    try {
      await api.games_admin.setClassification(game.id, {
        item_kind: kind,
        clear_parent: kind === "game",
      });
      notice = `Classified as ${kind}.`;
      await load(game.id);
    } catch (err) {
      error = (err as Error).message;
    } finally {
      savingClass = false;
    }
  }

  async function searchParentGames() {
    if (!parentSearch.trim()) {
      parentCandidates = [];
      return;
    }
    searchingParent = true;
    try {
      const page = await api.games({
        kind: "game",
        q: parentSearch.trim(),
        pageSize: 12,
      });
      parentCandidates = page.items.filter((g) => g.id !== game?.id);
    } catch (err) {
      error = (err as Error).message;
    } finally {
      searchingParent = false;
    }
  }

  async function linkParentGame(parentId: number) {
    if (!game) return;
    savingClass = true;
    error = null;
    notice = null;
    try {
      await api.games_admin.setClassification(game.id, {
        item_kind: "mod",
        parent_game_id: parentId,
      });
      parentSearch = "";
      parentCandidates = [];
      notice = "Linked to base game.";
      await load(game.id);
    } catch (err) {
      error = (err as Error).message;
    } finally {
      savingClass = false;
    }
  }

  async function clearParentGame() {
    if (!game) return;
    savingClass = true;
    error = null;
    notice = null;
    try {
      await api.games_admin.setClassification(game.id, {
        clear_parent: true,
      });
      notice = "Unlinked from base game.";
      await load(game.id);
    } catch (err) {
      error = (err as Error).message;
    } finally {
      savingClass = false;
    }
  }

  async function searchAvailableMods() {
    searchingMods = true;
    try {
      const page = await api.mods({
        q: modSearch.trim() || undefined,
        pageSize: 15,
      });
      const existingIds = new Set((game?.mods ?? []).map((m) => m.id));
      modCandidates = page.items.filter((m) => m.id !== game?.id && !existingIds.has(m.id));
    } catch (err) {
      error = (err as Error).message;
    } finally {
      searchingMods = false;
    }
  }

  async function linkExistingMod(modId: number) {
    if (!game) return;
    savingClass = true;
    error = null;
    notice = null;
    try {
      await api.games_admin.setClassification(modId, {
        item_kind: "mod",
        parent_game_id: game.id,
      });
      modSearch = "";
      modCandidates = [];
      showLinkMod = false;
      notice = "Mod linked to this game.";
      await load(game.id);
    } catch (err) {
      error = (err as Error).message;
    } finally {
      savingClass = false;
    }
  }

  async function unlinkMod(modId: number) {
    if (!game) return;
    savingClass = true;
    error = null;
    notice = null;
    try {
      await api.games_admin.setClassification(modId, {
        clear_parent: true,
      });
      notice = "Mod unlinked.";
      await load(game.id);
    } catch (err) {
      error = (err as Error).message;
    } finally {
      savingClass = false;
    }
  }

  function backTarget(): string {
    if (from === "mods") return "/mods";
    if (from) return `/platforms/${encodeURIComponent(from)}`;
    if (game?.item_kind === "mod") return "/mods";
    return `/platforms/${encodeURIComponent(game?.platform.key ?? "")}`;
  }

  function backLabel(): string {
    if (from === "mods") return "← Mods";
    if (from) return `← ${from.replace(/-/g, " ")}`;
    return "← Back";
  }

  $: isMod = game?.item_kind === "mod";
  $: attachedMods = game?.mods ?? [];
</script>

<section>
  {#if loading}
    <div class="grid-band py-10">
      <div class="container-arc">
        <div class="kicker">Loading entry…</div>
      </div>
    </div>
  {:else if error && !game}
    <div class="container-arc py-10">
      <button
        type="button"
        class="btn-ghost btn-sm -ml-2 mb-4"
        on:click={() => dispatch("navigate", "/")}
      >
        ← Library
      </button>
      <div class="notice-err">{error}</div>
    </div>
  {:else if game}
    <!-- 3DS Upper Screen Banner Stage -->
    <div class="grid-band py-6 sm:py-8">
      <div class="container-arc">
        <div class="mb-3 flex items-center justify-between gap-2">
          <button
            type="button"
            class="btn btn-sm"
            on:click={() => dispatch("navigate", backTarget())}
          >
            {backLabel()}
          </button>
          <span class="kicker">
            {isMod ? "ADD-ON / MOD CARTRIDGE" : "SOFTWARE CARTRIDGE"}
          </span>
        </div>

        <div class="ds-top-screen relative px-5 py-6 sm:px-7 sm:py-7">
          {#if game.metadata?.background_url}
            <div
              class="pointer-events-none absolute inset-0 bg-cover bg-center opacity-[0.12] blur-[1px]"
              style={`background-image: url('${game.metadata.background_url}')`}
              aria-hidden="true"
            ></div>
          {/if}

          <div class="relative grid grid-cols-1 gap-7 md:grid-cols-[210px_1fr] lg:grid-cols-[235px_1fr]">
            <!-- Cover art cartridge frame -->
            <div>
              <div class="well p-2">
                <div class="cover-frame">
                  {#if game.metadata?.cover_url}
                    <img
                      src={game.metadata.cover_url}
                      alt={game.metadata?.title ?? game.display_title}
                    />
                  {:else}
                    <div class="flex h-full w-full flex-col justify-between p-4">
                      <div class="flex items-center justify-between">
                        <span class={`pill pill-${platformPillTone(game.platform.key)}`}>
                          {platformGlyph(game.platform.key, game.platform.display_name)}
                        </span>
                        {#if isMod}
                          <span class={`pill pill-${modTypeTone(game.mod_type)}`}>
                            {modTypeLabel(game.mod_type)}
                          </span>
                        {/if}
                      </div>
                      <div class="text-lg font-bold leading-snug text-[var(--ink)]">
                        {game.metadata?.title ?? game.display_title}
                      </div>
                      <div class="mono-meta text-[11px]">
                        {game.extension} · {formatSize(game.size_bytes)}
                      </div>
                    </div>
                  {/if}
                </div>
              </div>
            </div>

            <!-- Upper screen title, synopsis & 3DS Launch Bar -->
            <div class="flex flex-col justify-between">
              <div>
                <div class="flex flex-wrap items-center gap-2">
                  <span class={`pill pill-${platformPillTone(game.platform.key)}`}>
                    {platformGlyph(game.platform.key, game.platform.display_name)}
                  </span>
                  <span class="kicker">
                    {platformDisplayName(game.platform.key, game.platform.display_name)}
                  </span>
                  {#if isMod}
                    <span class={`pill pill-${modTypeTone(game.mod_type)}`}>
                      {modTypeLabel(game.mod_type)}
                    </span>
                  {:else if attachedMods.length > 0}
                    <span class="pill pill-teal">
                      {attachedMods.length} {attachedMods.length === 1 ? "mod" : "mods"}
                    </span>
                  {/if}
                </div>

                {#if game.metadata?.logo_url}
                  <img
                    src={game.metadata.logo_url}
                    alt={game.metadata?.title ?? game.display_title}
                    class="mt-3 max-h-14 max-w-xs object-contain"
                  />
                {/if}

                <h1 class="display-h1 mt-2.5">
                  {game.metadata?.title ?? game.display_title}
                </h1>

                {#if game.metadata?.genres}
                  <div class="mt-3 flex flex-wrap gap-1.5">
                    {#each game.metadata.genres.split(/[,/]/).map((s) => s.trim()).filter(Boolean) as genre}
                      <span class="pill pill-muted">{genre}</span>
                    {/each}
                  </div>
                {/if}

                {#if game.metadata?.synopsis}
                  <p class="lead-copy mt-3.5 max-w-2xl whitespace-pre-line">
                    {game.metadata.synopsis}
                  </p>
                {/if}
              </div>

              <div class="ds-launch-bar mt-6">
                <a class="btn-accent w-full" href={api.downloadUrl(game.id)} download>
                  ▶ Download ({formatSize(game.size_bytes)})
                </a>
                {#if session.is_admin}
                  <button
                    type="button"
                    class="btn w-full"
                    on:click={() => scrape(Boolean(game?.metadata))}
                    disabled={scraping}
                  >
                    {#if scraping}
                      <span class="spinner" aria-hidden="true"></span>
                      Scraping…
                    {:else}
                      ↻ {game.metadata ? "Re-scrape metadata" : "Scrape metadata"}
                    {/if}
                  </button>
                {/if}
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- 3DS Dual-Screen Hinge (L / R) -->
    <div class="ds-hinge">
      <span class="ds-lr" aria-hidden="true">L</span>
      <span class="ds-hinge-line" aria-hidden="true"></span>
      <span class="ds-hinge-pill">
        ▼ Touch Deck · {isMod ? "Base Game & Details" : "Available Mods & Specs"}
      </span>
      <span class="ds-hinge-line" aria-hidden="true"></span>
      <span class="ds-lr" aria-hidden="true">R</span>
    </div>

    <!-- Body sections -->
    <div class="container-arc py-8">
      {#if error}
        <div class="notice-err mb-6">{error}</div>
      {/if}
      {#if notice}
        <div class="notice-ok mb-6">{notice}</div>
      {/if}

      <div class="grid grid-cols-1 gap-6 lg:grid-cols-3">
        <!-- Left 2 columns: Base Game (if mod) or Available Mods (if game) + Admin -->
        <div class="flex flex-col gap-6 lg:col-span-2">
          {#if isMod}
            <!-- Base Game card -->
            <div class="well p-5">
              <div class="flex items-center justify-between gap-2">
                <h2 class="kicker">Base Game</h2>
                {#if game.parent_game}
                  <span class="pill pill-lime">LINKED</span>
                {:else}
                  <span class="pill pill-muted">UNLINKED</span>
                {/if}
              </div>

              {#if game.parent_game}
                <button
                  type="button"
                  class="row-item row-item-interactive mt-4 w-full"
                  on:click={() =>
                    dispatch("navigate", `/games/${game?.parent_game?.id}`)}
                >
                  {#if game.parent_game.cover_url}
                    <img
                      src={game.parent_game.cover_url}
                      alt=""
                      class="h-12 w-8 shrink-0 rounded-[4px] border border-[var(--hairline)] object-cover"
                    />
                  {:else}
                    <span class={`pill pill-${platformPillTone(game.parent_game.platform_key)}`}>
                      {platformGlyph(game.parent_game.platform_key, game.parent_game.platform_name)}
                    </span>
                  {/if}
                  <div class="min-w-0 flex-1">
                    <div class="truncate text-sm font-medium text-[var(--ink)]">
                      {game.parent_game.display_title}
                    </div>
                    <div class="truncate mono-meta text-[11px]">
                      {game.parent_game.platform_name} · {game.parent_game.file_name}
                    </div>
                  </div>
                  <span class="mono-meta text-xs">Open →</span>
                </button>
              {:else}
                <p class="mt-3 text-sm text-[var(--muted)]">
                  This mod is not linked to a base game yet.
                </p>
              {/if}
            </div>
          {:else}
            <!-- Available Mods section -->
            <div class="well p-5">
              <div class="flex flex-wrap items-center justify-between gap-3">
                <div class="flex items-center gap-2">
                  <h2 class="kicker">Available Mods</h2>
                  <span class="index-num text-sm">{String(attachedMods.length).padStart(2, "0")}</span>
                </div>
                {#if session.is_admin}
                  <button
                    type="button"
                    class="btn btn-sm"
                    on:click={() => {
                      showLinkMod = !showLinkMod;
                      if (showLinkMod && modCandidates.length === 0) searchAvailableMods();
                    }}
                  >
                    {showLinkMod ? "Close" : "+ Link mod"}
                  </button>
                {/if}
              </div>

              {#if session.is_admin && showLinkMod}
                <div class="mt-4 rounded-md border border-[var(--hairline)] bg-[var(--band-bg)] p-3.5">
                  <label class="field-label" for="link-mod-search">Search existing mods</label>
                  <div class="flex gap-2">
                    <input
                      id="link-mod-search"
                      class="input"
                      placeholder="Filter by mod title…"
                      bind:value={modSearch}
                      on:keydown={(e) => e.key === "Enter" && searchAvailableMods()}
                    />
                    <button
                      type="button"
                      class="btn shrink-0"
                      on:click={searchAvailableMods}
                      disabled={searchingMods}
                    >
                      {searchingMods ? "…" : "Search"}
                    </button>
                  </div>
                  {#if modCandidates.length > 0}
                    <div class="mt-3 flex max-h-56 flex-col gap-1.5 overflow-y-auto">
                      {#each modCandidates as mc (mc.id)}
                        <div class="row-item py-2">
                          <span class={`pill pill-${modTypeTone(mc.mod_type)}`}>
                            {modTypeLabel(mc.mod_type)}
                          </span>
                          <span class="min-w-0 flex-1 truncate text-xs text-[var(--ink)]">
                            {mc.display_title}
                          </span>
                          <button
                            type="button"
                            class="btn-primary btn-sm shrink-0"
                            on:click={() => linkExistingMod(mc.id)}
                            disabled={savingClass}
                          >
                            Link
                          </button>
                        </div>
                      {/each}
                    </div>
                  {:else if !searchingMods}
                    <p class="mt-2.5 mono-meta text-[11px]">No unlinked mods matching query.</p>
                  {/if}
                </div>
              {/if}

              {#if attachedMods.length === 0}
                <p class="mt-3 text-sm text-[var(--muted)]">
                  No mods or patches linked to this game.
                </p>
              {:else}
                <div class="mt-4 flex flex-col gap-2">
                  {#each attachedMods as m (m.id)}
                    <div class="row-item flex-wrap sm:flex-nowrap">
                      <span class={`pill pill-${modTypeTone(m.mod_type)} shrink-0`}>
                        {modTypeLabel(m.mod_type)}
                      </span>
                      <button
                        type="button"
                        class="min-w-0 flex-1 text-left"
                        on:click={() => dispatch("navigate", `/games/${m.id}`)}
                      >
                        <div class="truncate text-sm font-medium text-[var(--ink)] hover:underline">
                          {m.metadata?.title ?? m.display_title}
                        </div>
                        <div class="truncate mono-meta text-[11px]">{m.file_name}</div>
                      </button>
                      <span class="mono-meta text-xs">{formatSize(m.size_bytes)}</span>
                      <div class="flex items-center gap-1.5">
                        <a class="btn-primary btn-sm" href={api.downloadUrl(m.id)} download>
                          Download
                        </a>
                        {#if session.is_admin}
                          <button
                            type="button"
                            class="btn-ghost btn-sm"
                            title="Unlink mod"
                            on:click={() => unlinkMod(m.id)}
                            disabled={savingClass}
                          >
                            Unlink
                          </button>
                        {/if}
                      </div>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}

          <!-- Admin controls -->
          {#if session.is_admin}
            <div class="well p-5">
              <div class="flex items-center justify-between">
                <h2 class="kicker">Admin Controls</h2>
                <span class="pill pill-coral">ADMIN</span>
              </div>

              <!-- Custom Scrape -->
              <div class="mt-4 border-b border-[var(--hairline)] pb-5">
                <label class="field-label" for="scrape-query">
                  Metadata search query
                </label>
                <div class="flex flex-col gap-2 sm:flex-row">
                  <input
                    id="scrape-query"
                    class="input"
                    bind:value={scrapeQuery}
                    placeholder={`Override search title (blank = exact ROM match for "${game.display_title}")`}
                  />
                  <button
                    type="button"
                    class="btn-primary shrink-0"
                    on:click={() => scrape(true)}
                    disabled={scraping}
                  >
                    {#if scraping}
                      <span class="spinner" aria-hidden="true"></span>
                      Scraping…
                    {:else}
                      Scrape with query
                    {/if}
                  </button>
                </div>
              </div>

              <!-- Platform override & Item kind -->
              <div class="mt-5 grid grid-cols-1 gap-5 sm:grid-cols-2">
                <div>
                  <label class="field-label" for="platform-override">Platform override</label>
                  <select
                    id="platform-override"
                    class="input"
                    value={game.platform.id}
                    on:change={reclassifyPlatform}
                    disabled={savingPlatform}
                  >
                    {#each allPlatforms.filter((p) => !p.is_collection && !isCollection(p.key)) as p (p.id)}
                      <option value={p.id}>{p.display_name}</option>
                    {/each}
                    <option value="">(clear override)</option>
                  </select>
                </div>

                <div>
                  <span class="field-label">Classification</span>
                  <div class="segmented mt-0.5">
                    <button
                      type="button"
                      class="segmented-btn"
                      class:is-active={!isMod}
                      disabled={savingClass}
                      on:click={() => setItemKind("game")}
                    >
                      Game
                    </button>
                    <button
                      type="button"
                      class="segmented-btn"
                      class:is-active={isMod}
                      disabled={savingClass}
                      on:click={() => setItemKind("mod")}
                    >
                      Mod
                    </button>
                  </div>
                </div>
              </div>

              <!-- Parent Game linker when item is a mod -->
              {#if isMod}
                <div class="mt-5 border-t border-[var(--hairline)] pt-5">
                  <div class="flex items-center justify-between gap-2">
                    <label class="field-label mb-0" for="parent-game-search">
                      Link to base game
                    </label>
                    {#if game.parent_game}
                      <button
                        type="button"
                        class="btn-danger btn-sm"
                        on:click={clearParentGame}
                        disabled={savingClass}
                      >
                        Clear link
                      </button>
                    {/if}
                  </div>
                  <div class="mt-2 flex gap-2">
                    <input
                      id="parent-game-search"
                      class="input"
                      placeholder="Search base game title…"
                      bind:value={parentSearch}
                      on:keydown={(e) => e.key === "Enter" && searchParentGames()}
                    />
                    <button
                      type="button"
                      class="btn shrink-0"
                      on:click={searchParentGames}
                      disabled={searchingParent || !parentSearch.trim()}
                    >
                      {searchingParent ? "…" : "Find"}
                    </button>
                  </div>
                  {#if parentCandidates.length > 0}
                    <div class="mt-2.5 flex max-h-52 flex-col gap-1.5 overflow-y-auto">
                      {#each parentCandidates as cand (cand.id)}
                        <div class="row-item py-2">
                          <span class={`pill pill-${platformPillTone(cand.platform.key)}`}>
                            {platformGlyph(cand.platform.key, cand.platform.display_name)}
                          </span>
                          <span class="min-w-0 flex-1 truncate text-xs text-[var(--ink)]">
                            {cand.metadata?.title ?? cand.display_title}
                          </span>
                          <button
                            type="button"
                            class="btn-primary btn-sm shrink-0"
                            on:click={() => linkParentGame(cand.id)}
                            disabled={savingClass}
                          >
                            Select
                          </button>
                        </div>
                      {/each}
                    </div>
                  {/if}
                </div>
              {/if}
            </div>
          {/if}
        </div>

        <!-- Right column: Technical spec table -->
        <div>
          <div class="well p-5">
            <h2 class="kicker mb-3">Technical Specs</h2>
            <div>
              <div class="spec-row">
                <span class="spec-key">Kind</span>
                <span class="spec-val">{isMod ? `mod (${modTypeLabel(game.mod_type)})` : "game"}</span>
              </div>
              <div class="spec-row">
                <span class="spec-key">File</span>
                <span class="spec-val">{game.file_name}</span>
              </div>
              <div class="spec-row">
                <span class="spec-key">Format</span>
                <span class="spec-val">.{game.extension}</span>
              </div>
              <div class="spec-row">
                <span class="spec-key">Size</span>
                <span class="spec-val">{formatSize(game.size_bytes)}</span>
              </div>
              <div class="spec-row">
                <span class="spec-key">Last download</span>
                <span class="spec-val">{relativeTime(game.last_downloaded_at)}</span>
              </div>

              {#if game.metadata?.developer}
                <div class="spec-row">
                  <span class="spec-key">Developer</span>
                  <span class="spec-val">{game.metadata.developer}</span>
                </div>
              {/if}
              {#if game.metadata?.publisher}
                <div class="spec-row">
                  <span class="spec-key">Publisher</span>
                  <span class="spec-val">{game.metadata.publisher}</span>
                </div>
              {/if}
              {#if game.metadata?.release_date}
                <div class="spec-row">
                  <span class="spec-key">Release</span>
                  <span class="spec-val">{game.metadata.release_date}</span>
                </div>
              {/if}
              {#if game.metadata?.rating !== null && game.metadata?.rating !== undefined}
                <div class="spec-row">
                  <span class="spec-key">Rating</span>
                  <span class="spec-val">{game.metadata.rating.toFixed(1)}</span>
                </div>
              {/if}
              {#if game.metadata?.players}
                <div class="spec-row">
                  <span class="spec-key">Players</span>
                  <span class="spec-val">{game.metadata.players}</span>
                </div>
              {/if}
              {#if game.metadata?.scraped_at}
                <div class="spec-row">
                  <span class="spec-key">Scraped</span>
                  <span class="spec-val">{relativeTime(game.metadata.scraped_at)}</span>
                </div>
              {/if}
            </div>
          </div>
        </div>
      </div>
    </div>
  {/if}
</section>
