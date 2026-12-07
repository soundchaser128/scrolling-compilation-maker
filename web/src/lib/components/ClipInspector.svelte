<script lang="ts">
  import type { ClipCandidate } from "#lib/types.js";
  import { clampClipStart } from "#lib/timing.js";
  import { formatDuration } from "#lib/time.ts";

  let {
    clip,
    start,
    onStart,
  }: {
    clip: ClipCandidate;
    start: number;
    onStart: (start: number) => void;
  } = $props();

  let video: HTMLVideoElement;
  let currentTime = $state(0);
  let ready = $state(false);
  let playbackError = $state("");
  const isVideo = $derived(clip.fileType === "video");
  const startMs = $derived(clampClipStart(clip, start));

  function registerVideo(player: HTMLVideoElement) {
    video = player;
  }

  function setStart(seconds: number) {
    const next = clampClipStart(clip, seconds * 1000);
    onStart(next);
    if (ready && video.currentTime !== next / 1000) video.currentTime = next / 1000;
    return next / 1000;
  }

  function changeStart(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const seconds = input.valueAsNumber;
    input.value = String(Number.isFinite(seconds) ? setStart(seconds) : startMs / 1000);
  }
</script>

<div class="space-y-4">
  <div>
    <p class="text-base-content/70 text-xs font-medium">Selected clip</p>
    <h3 class="text-base font-bold wrap-break-word">{clip.title || "Untitled clip"}</h3>
  </div>
  <div class="rounded-field bg-neutral aspect-video overflow-hidden">
    {#if isVideo}
      <video
        {@attach registerVideo}
        src={clip.contentUrl}
        preload="metadata"
        controls
        muted
        bind:currentTime
        playsinline
        aria-label="Source clip"
        class="h-full w-full object-contain"
        onloadedmetadata={() => {
          ready = true;
          video.currentTime = startMs / 1000;
        }}
        onerror={() => {
          ready = false;
          playbackError = "Could not load the source video.";
        }}
      ></video>
    {:else}
      <img src={clip.contentUrl} alt="" class="h-full w-full object-contain" />
    {/if}
  </div>

  {#if isVideo}
    <label class="field">
      <span>Source start (seconds)</span>
      <input
        class="input input-sm w-full"
        type="number"
        min="0"
        max={Math.max(0, clip.durationMs - 1) / 1000}
        step="0.001"
        value={startMs / 1000}
        onchange={changeStart}
      />
    </label>
    <div class="flex flex-wrap gap-2">
      <button class="btn btn-sm" disabled={!ready} onclick={() => setStart(video.currentTime)}
        >Use playhead</button
      >
    </div>
    <p class="text-base-content/70 text-xs tabular-nums">
      Playhead {formatDuration(currentTime * 1000)}
    </p>
    {#if playbackError}<p class="text-error text-xs" role="alert">{playbackError}</p>{/if}
  {/if}
</div>
