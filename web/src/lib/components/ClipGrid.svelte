<script lang="ts">
  import type { ClipCandidate } from "#lib/types.js";
  import ClipCard from "./ClipCard.svelte";

  let {
    clips,
    selected,
    toggle,
  }: {
    clips: ClipCandidate[];
    selected: Set<string>;
    toggle: (id: string) => void;
  } = $props();
</script>

<div class="grid grid-cols-1 gap-4 sm:grid-cols-2 md:grid-cols-3 xl:grid-cols-5">
  {#each clips as clip (clip.id)}
    <ClipCard {clip} selected={selected.has(clip.id)} onToggle={() => toggle(clip.id)} />
  {/each}
</div>
