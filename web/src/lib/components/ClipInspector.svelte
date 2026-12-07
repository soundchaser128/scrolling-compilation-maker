<script lang="ts">
  import type { ClipCandidate } from "#lib/types.js";
  import { excerptRange, type Visibility } from "#lib/timing.js";

  let {
    clip,
    start,
    visibility,
    onStart,
  }: {
    clip: ClipCandidate;
    start: number;
    visibility?: Visibility;
    onStart: (start: number) => void;
  } = $props();

  let video: HTMLVideoElement;
  let currentTime = $state(0);
  let ready = $state(false);
  let looping = $state(false);
  let playbackError = $state("");
  let internalSeek = false;
  let frame: number;
  const isVideo = $derived(clip.file_type === "video");
  const segment = $derived(excerptRange(clip, start, visibility));
  const startMs = $derived(segment[0]);
  const endMs = $derived(segment[1]);
  const fmt = (ms: number) => `${(ms / 1000).toFixed(2)}s`;

  function registerVideo(player: HTMLVideoElement) {
    video = player;
    return () => cancelAnimationFrame(frame);
  }

  function seek(seconds: number) {
    if (video.currentTime === seconds) return;
    internalSeek = true;
    video.currentTime = seconds;
  }

  async function preview() {
    if (!ready) return;
    if (looping) {
      looping = false;
      video.pause();
      return;
    }
    looping = true;
    playbackError = "";
    seek(startMs / 1000);
    try {
      await video.play();
    } catch {
      looping = false;
      playbackError = "Playback could not start. Use the video controls to try again.";
    }
  }

  function setStart(seconds: number) {
    const [next] = excerptRange(clip, seconds * 1000, visibility);
    onStart(next);
    if (ready) seek(next / 1000);
    return next / 1000;
  }

  function changeStart(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const seconds = input.valueAsNumber;
    input.value = String(Number.isFinite(seconds) ? setStart(seconds) : startMs / 1000);
  }

  function checkBoundary() {
    if (!looping || video.seeking) return;
    if (video.currentTime * 1000 >= endMs || video.currentTime * 1000 < startMs) {
      seek(startMs / 1000);
      if (video.ended)
        void video.play().catch(() => {
          playbackError = "Use the video controls to resume playback.";
        });
    }
  }

  function onSeeking() {
    if (!internalSeek) looping = false;
    internalSeek = false;
  }

  function trackPlayback() {
    cancelAnimationFrame(frame);
    if (!looping || video.paused) return;
    checkBoundary();
    frame = requestAnimationFrame(trackPlayback);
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
        src={clip.content_url}
        preload="metadata"
        controls
        muted
        bind:currentTime
        playsinline
        aria-label="Source clip"
        class="h-full w-full object-contain"
        onloadedmetadata={() => {
          ready = true;
          seek(startMs / 1000);
        }}
        onseeking={onSeeking}
        onplaying={trackPlayback}
        onended={checkBoundary}
        onerror={() => {
          ready = false;
          looping = false;
          playbackError = "Could not load the source video.";
        }}
      ></video>
    {:else}
      <img src={clip.content_url} alt="" class="h-full w-full object-contain" />
    {/if}
  </div>

  {#if isVideo}
    <label class="field">
      <span>Source start (seconds)</span>
      <input
        class="input input-sm w-full"
        type="number"
        min="0"
        max={Math.max(0, clip.duration_ms - 1) / 1000}
        step="0.001"
        value={startMs / 1000}
        onchange={changeStart}
      />
    </label>
    <div class="flex flex-wrap gap-2">
      <button class="btn btn-sm" disabled={!ready} onclick={() => setStart(video.currentTime)}
        >Use playhead</button
      >
      <button class="btn btn-sm" disabled={!ready} onclick={preview} aria-pressed={looping}
        >{looping ? "Stop loop" : "Play loop"}</button
      >
    </div>
    <p class="text-base-content/70 text-xs tabular-nums">
      Playhead {fmt(currentTime * 1000)} · Excerpt {fmt(startMs)}–{fmt(endMs)}
    </p>
    {#if visibility && endMs - startMs < visibility.duration * 1000 - 1}
      <p class="text-base-content/70 text-xs">
        This excerpt repeats to fill the clip’s screen time.
      </p>
    {/if}
    {#if playbackError}<p class="text-error text-xs" role="alert">{playbackError}</p>{/if}
  {/if}
  {#if visibility}
    <p class="border-base-300 text-base-content/70 border-t pt-3 text-xs tabular-nums">
      On screen {fmt(visibility.enter * 1000)}–{fmt(visibility.exit * 1000)}
    </p>
  {/if}
</div>
