<script lang="ts">
  import { formatDuration } from "#lib/time.ts";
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

  function thumbnailUrl(clip: ClipCandidate) {
    // https://cdn.soundchaser128.com/thumbnail/ext/mp4/600/0/1/f45b0a49-8d96-41ab-9cd7-04a31a1ddcb5.webp
    return `https://cdn.soundchaser128.com/thumbnail/ext/${clip.fileType}/600/0/1/${clip.id}.webp`;
  }
</script>

<article
  class={[
    "card bg-base-100 overflow-hidden border",
    selected ? "border-neutral ring-neutral ring-1" : "border-base-300",
  ]}
>
  <div class="bg-neutral aspect-4/3">
    {#if clip.fileType === "video"}
      <video
        src={clip.contentUrl}
        preload="metadata"
        controls
        muted
        playsinline
        aria-label={title}
        class="h-full w-full object-contain"
        poster={thumbnailUrl(clip)}
      ></video>
    {:else}
      <img src={clip.contentUrl} alt="" loading="lazy" class="h-full w-full object-contain" />
    {/if}
  </div>
  <div class="card-body gap-2 p-3">
    <h3 class="truncate text-sm font-bold" {title}>{title}</h3>
    <p class="text-base-content/70 truncate text-xs">
      {clip.fileType === "video" ? formatDuration(clip.durationMs) : "Image"}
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
