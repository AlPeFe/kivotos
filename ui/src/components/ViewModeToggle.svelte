<script lang="ts">
  export let mode: "grid" | "list" = "grid";
  export let onChange: (mode: "grid" | "list") => void;
</script>

<div class="mode-toggle" role="group" aria-label="View mode">
  <button
    class={`mode-toggle-btn ${mode === "grid" ? "is-active" : ""}`}
    on:click={() => onChange?.("grid")}
    aria-pressed={mode === "grid"}
  >
    Grid
  </button>
  <button
    class={`mode-toggle-btn ${mode === "list" ? "is-active" : ""}`}
    on:click={() => onChange?.("list")}
    aria-pressed={mode === "list"}
  >
    List
  </button>
</div>
