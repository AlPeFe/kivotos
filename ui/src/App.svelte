<script lang="ts">
  import "./app.css";
  import logoUrl from "./assets/logo.svg";
  import Home from "./views/Home.svelte";
  import Platform from "./views/Platform.svelte";
  import GameDetail from "./views/GameDetail.svelte";
  import Admin from "./views/Admin.svelte";
  import Settings from "./views/Settings.svelte";

  type Route =
    | { name: "home" }
    | { name: "platform"; key: string }
    | { name: "game"; id: number; from?: string }
    | { name: "sources" }
    | { name: "settings" };

  let route: Route = parseHash();

  function parseHash(): Route {
    const h = window.location.hash.replace(/^#/, "");
    if (h.startsWith("/platforms/")) {
      return { name: "platform", key: decodeURIComponent(h.slice("/platforms/".length)) };
    }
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

  window.addEventListener("hashchange", () => {
    route = parseHash();
  });

  export function go(path: string) {
    window.location.hash = path;
  }
</script>

<div class="app-shell">
  <header class="app-nav">
    <div class="app-nav-inner">
      <button class="app-brand flex items-center gap-2" on:click={() => go("/")}>
        <img src={logoUrl} alt="kivotos" class="h-7 w-7 rounded-md" />
        <span>kivotos<span class="app-brand-dot">.vault</span></span>
      </button>
      <nav class="ml-auto flex items-center gap-1 text-sm">
        <button class="btn-ghost px-3" on:click={() => go("/")}>Library</button>
        <button class="btn-ghost px-3" on:click={() => go("/sources")}>Sources</button>
        <button class="btn-ghost px-3" on:click={() => go("/settings")}>Settings</button>
      </nav>
    </div>
  </header>

  <main class="app-main">
    {#if route.name === "home"}
      <Home on:navigate={(e) => go(e.detail)} />
    {:else if route.name === "platform"}
      <Platform key={route.key} on:navigate={(e) => go(e.detail)} />
    {:else if route.name === "game"}
      <GameDetail id={route.id} from={route.from} on:navigate={(e) => go(e.detail)} />
    {:else if route.name === "sources"}
      <Admin />
    {:else if route.name === "settings"}
      <Settings />
    {/if}
  </main>
</div>
