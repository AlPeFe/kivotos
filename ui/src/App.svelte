<script lang="ts">
  import "./app.css";
  import { onMount } from "svelte";
  import logoUrl from "./assets/logo.svg";
  import Home from "./views/Home.svelte";
  import Platform from "./views/Platform.svelte";
  import Mods from "./views/Mods.svelte";
  import GameDetail from "./views/GameDetail.svelte";
  import Admin from "./views/Admin.svelte";
  import Settings from "./views/Settings.svelte";

  type Route =
    | { name: "home" }
    | { name: "platform"; key: string }
    | { name: "mods" }
    | { name: "game"; id: number; from?: string }
    | { name: "sources" }
    | { name: "settings" };

  type ThemePref = "auto" | "light" | "dark";
  const THEME_KEY = "kivotos.theme";

  let route: Route = parseHash();
  let theme: ThemePref = "auto";
  let clockStr = formatClock(new Date());
  let dateStr = formatDate(new Date());

  function formatClock(d: Date): string {
    return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  }

  function formatDate(d: Date): string {
    return `${String(d.getDate()).padStart(2, "0")}/${String(d.getMonth() + 1).padStart(2, "0")}`;
  }

  function parseHash(): Route {
    const h = window.location.hash.replace(/^#/, "");
    if (h.startsWith("/platforms/")) {
      return { name: "platform", key: decodeURIComponent(h.slice("/platforms/".length)) };
    }
    if (h === "/mods") return { name: "mods" };
    if (h.startsWith("/games/")) {
      const [idPart, query] = h.slice("/games/".length).split("?");
      const id = Number(idPart);
      if (!Number.isNaN(id)) {
        const from = query?.startsWith("from=") ? decodeURIComponent(query.slice(5)) : undefined;
        return { name: "game", id, from };
      }
    }
    if (h === "/sources" || h === "/admin") return { name: "sources" };
    if (h === "/settings") return { name: "settings" };
    return { name: "home" };
  }

  function applyTheme(next: ThemePref) {
    theme = next;
    try {
      if (next === "auto") {
        window.localStorage.removeItem(THEME_KEY);
        document.documentElement.removeAttribute("data-theme");
      } else {
        window.localStorage.setItem(THEME_KEY, next);
        document.documentElement.setAttribute("data-theme", next);
      }
    } catch {
      // ignore storage errors
    }
  }

  function cycleTheme() {
    const order: ThemePref[] = ["auto", "light", "dark"];
    const next = order[(order.indexOf(theme) + 1) % order.length];
    applyTheme(next);
  }

  onMount(() => {
    try {
      const saved = window.localStorage.getItem(THEME_KEY);
      if (saved === "light" || saved === "dark") {
        theme = saved;
        document.documentElement.setAttribute("data-theme", saved);
      }
    } catch {
      // ignore
    }

    const onHash = () => {
      route = parseHash();
      window.scrollTo({ top: 0 });
    };
    const onThemeEvent = (e: Event) => {
      const next = (e as CustomEvent<ThemePref>).detail;
      if (next === "auto" || next === "light" || next === "dark") {
        applyTheme(next);
      }
    };
    const timer = window.setInterval(() => {
      const now = new Date();
      clockStr = formatClock(now);
      dateStr = formatDate(now);
    }, 15000);

    window.addEventListener("hashchange", onHash);
    window.addEventListener("kivotos-theme-change", onThemeEvent);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("hashchange", onHash);
      window.removeEventListener("kivotos-theme-change", onThemeEvent);
    };
  });

  export function go(path: string) {
    window.location.hash = path;
  }

  $: navActive =
    route.name === "home" || route.name === "platform" || (route.name === "game" && route.from !== "mods")
      ? "library"
      : route.name === "mods" || (route.name === "game" && route.from === "mods")
        ? "mods"
        : route.name;
</script>

<div class="app-shell">
  <!-- 3DS Top System Status Bar -->
  <header class="app-nav">
    <div class="app-nav-inner">
      <button type="button" class="brand-lockup" on:click={() => go("/")}>
        <img src={logoUrl} alt="kivotos" class="h-7 w-7 shrink-0 rounded-[7px]" />
        <span class="brand-wordmark">
          KIVOTOS<span class="brand-slash">/</span>3DS
        </span>
      </button>

      <!-- 3DS LAN Signal & LED Pill -->
      <span class="ds-status-pill hidden lg:inline-flex" title="Local Network Vault">
        <span class="ds-led" aria-hidden="true"></span>
        <span class="ds-signal-bars" aria-hidden="true">
          <span style="height: 4px"></span>
          <span style="height: 7px"></span>
          <span style="height: 10px"></span>
        </span>
        <span>LAN</span>
      </span>

      <!-- Primary Desktop Navigation -->
      <nav class="ml-auto hidden items-center gap-1 md:flex" aria-label="Primary">
        <button
          type="button"
          class="nav-link"
          class:is-active={navActive === "library"}
          on:click={() => go("/")}
        >
          HOME
        </button>
        <button
          type="button"
          class="nav-link"
          class:is-active={navActive === "mods"}
          on:click={() => go("/mods")}
        >
          Mods
        </button>
        <button
          type="button"
          class="nav-link"
          class:is-active={navActive === "sources"}
          on:click={() => go("/sources")}
        >
          Sources
        </button>
        <button
          type="button"
          class="nav-link"
          class:is-active={navActive === "settings"}
          on:click={() => go("/settings")}
        >
          Config
        </button>
      </nav>

      <!-- 3DS Clock + Theme Pill -->
      <div class="ml-auto flex items-center gap-2 md:ml-2">
        <span class="ds-status-pill tabular-nums" aria-label="System clock">
          <span>{dateStr}</span>
          <span class="opacity-40">·</span>
          <span class="text-[var(--ink)]">{clockStr}</span>
        </span>
        <button
          type="button"
          class="btn btn-sm"
          on:click={cycleTheme}
          title="Switch color theme (Auto / Light / Dark)"
          aria-label={`Theme: ${theme}`}
        >
          {theme === "auto" ? "AUTO" : theme === "light" ? "LIGHT" : "DARK"}
        </button>
      </div>
    </div>
  </header>

  <main class="flex-1">
    {#if route.name === "home"}
      <Home on:navigate={(e) => go(e.detail)} />
    {:else if route.name === "platform"}
      <Platform key={route.key} on:navigate={(e) => go(e.detail)} />
    {:else if route.name === "mods"}
      <Mods on:navigate={(e) => go(e.detail)} />
    {:else if route.name === "game"}
      <GameDetail id={route.id} from={route.from} on:navigate={(e) => go(e.detail)} />
    {:else if route.name === "sources"}
      <Admin />
    {:else if route.name === "settings"}
      <Settings {theme} on:theme={(e) => applyTheme(e.detail)} />
    {/if}
  </main>

  <footer class="mt-14 border-t border-[var(--hairline)] py-6">
    <div class="container-arc flex flex-wrap items-center justify-between gap-3">
      <div class="flex items-center gap-2.5">
        <span class="pill pill-coral">ARC</span>
        <span class="mono-meta">kivotos · 3DS-inspired ROM vault · Ark Pixel</span>
      </div>
      <span class="mono-meta">alpefe / polaper</span>
    </div>
  </footer>

  <!-- 3DS Bottom Touch-Screen Navigation Dock (mobile / handheld) -->
  <nav class="ds-dock" aria-label="Touch menu">
    <button
      type="button"
      class="ds-dock-btn"
      class:is-active={navActive === "library"}
      on:click={() => go("/")}
    >
      <span class="text-sm leading-none">⌂</span>
      <span>HOME</span>
    </button>
    <button
      type="button"
      class="ds-dock-btn"
      class:is-active={navActive === "mods"}
      on:click={() => go("/mods")}
    >
      <span class="text-sm leading-none">◈</span>
      <span>Mods</span>
    </button>
    <button
      type="button"
      class="ds-dock-btn"
      class:is-active={navActive === "sources"}
      on:click={() => go("/sources")}
    >
      <span class="text-sm leading-none">▤</span>
      <span>Sources</span>
    </button>
    <button
      type="button"
      class="ds-dock-btn"
      class:is-active={navActive === "settings"}
      on:click={() => go("/settings")}
    >
      <span class="text-sm leading-none">⚙</span>
      <span>Config</span>
    </button>
  </nav>
</div>
