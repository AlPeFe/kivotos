<script lang="ts">
  export let mode: "grid" | "list" = "grid";
  export let onChange: (mode: "grid" | "list") => void;
</script>

<div class="segmented" role="group" aria-label="View mode">
  <button
    type="button"
    class="segmented-btn"
    class:is-active={mode === "grid"}
    on:click={() => onChange?.("grid")}
    aria-pressed={mode === "grid"}
  >
    Grid
  </button>
  <button
    type="button"
    class="segmented-btn"
    class:is-active={mode === "list"}
    on:click={() => onChange?.("list")}
    aria-pressed={mode === "list"}
  >
    List
  </button>
</div>
