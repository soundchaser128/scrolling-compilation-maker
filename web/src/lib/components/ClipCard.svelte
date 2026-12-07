<script lang="ts">
  import type { ClipCandidate } from "#lib/types.js";

  let {
    clip,
    selected,
    onToggle,
  }: {
    clip: ClipCandidate;
    selected: boolean;
    onToggle: () => void;
  } = $props();

  const title = $derived(clip.title || "Untitled clip");
</script>

<article
  class={[
    "card bg-base-100 overflow-hidden border",
    selected ? "border-neutral ring-neutral ring-1" : "border-base-300",
  ]}
>
  <div class="bg-neutral aspect-4/3">
    {#if clip.file_type === "video"}
      <video
        src={clip.content_url}
        preload="metadata"
        controls
        muted
        playsinline
        aria-label={title}
        class="h-full w-full object-contain"
      ></video>
    {:else}
      <img src={clip.content_url} alt="" loading="lazy" class="h-full w-full object-contain" />
    {/if}
  </div>
  <div class="card-body gap-2 p-3">
    <h3 class="truncate text-sm font-bold" {title}>{title}</h3>
    <p class="text-base-content/70 truncate text-xs">
      {clip.file_type === "video" ? `${(clip.duration_ms / 1000).toFixed(1)}s` : "Image"}
      {#if clip.performers.length}
        · {clip.performers.join(", ")}{/if}
    </p>
    <button
      class={["btn btn-sm", selected && "btn-neutral"]}
      aria-pressed={selected}
      aria-label={`Select ${title}`}
      onclick={onToggle}
    >
      {selected ? "Selected" : "Select clip"}
    </button>
  </div>
</article>
