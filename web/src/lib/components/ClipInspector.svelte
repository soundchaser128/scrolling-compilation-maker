<script lang="ts">
  import type { ClipCandidate } from '#lib/types.js';
  import { excerptRange, type Visibility } from '#lib/timing.js';

  let {
    clip,
    start,
    visibility,
    onStart
  }: {
    clip: ClipCandidate;
    start: number;
    visibility?: Visibility;
    onStart: (start: number) => void;
  } = $props();

  let video: HTMLVideoElement | undefined = $state();
  let currentTime = $state(0);
  let ready = $state(false);
  let looping = $state(false);
  let playbackError = $state('');
  let internalSeek = false;
  const isVideo = $derived(clip.file_type === 'video');
  const segment = $derived(excerptRange(clip, start, visibility));
  const startMs = $derived(segment[0]);
  const endMs = $derived(segment[1]);
  const fmt = (ms: number) => `${(ms / 1000).toFixed(2)}s`;

  function seekStart() {
    if (!video) return;
    if (video.currentTime === startMs / 1000) return;
    internalSeek = true;
    video.currentTime = startMs / 1000;
  }

  async function preview() {
    if (!video || !ready) return;
    if (looping) {
      looping = false;
      video.pause();
      return;
    }
    looping = true;
    playbackError = '';
    seekStart();
    try {
      await video.play();
    } catch {
      looping = false;
      playbackError = 'Playback could not start. Use the video controls to try again.';
    }
  }

  function setStart(seconds: number) {
    const [next] = excerptRange(clip, seconds * 1000, visibility);
    onStart(next);
    if (video && ready && video.currentTime !== next / 1000) {
      internalSeek = true;
      video.currentTime = next / 1000;
    }
    return next / 1000;
  }

  function changeStart(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const seconds = input.valueAsNumber;
    input.value = String(Number.isFinite(seconds) ? setStart(seconds) : startMs / 1000);
  }

  function checkBoundary() {
    if (!video || !looping || video.seeking) return;
    if (video.currentTime * 1000 >= endMs || video.currentTime * 1000 < startMs) {
      seekStart();
      if (video.ended)
        void video.play().catch(() => {
          playbackError = 'Use the video controls to resume playback.';
        });
    }
  }

  function onSeeking() {
    if (!internalSeek) looping = false;
    internalSeek = false;
  }

  // Restart when selection/settings change the excerpt, including while paused.
  $effect(() => {
    const start = startMs;
    const end = endMs;
    if (looping && video && ready && end > start) {
      seekStart();
    }
  });

  $effect(() => {
    if (!looping) return;
    let frame: number;
    const tick = () => {
      checkBoundary();
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  });
</script>

<div class="space-y-4">
  <div>
    <p class="text-xs font-medium text-base-content/70">Selected clip</p>
    <h3 class="text-base font-bold wrap-break-word">{clip.title || 'Untitled clip'}</h3>
  </div>
  <div class="aspect-video overflow-hidden rounded-field bg-neutral">
    {#if isVideo}
      <video
        bind:this={video}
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
          seekStart();
        }}
        onseeking={onSeeking}
        ontimeupdate={checkBoundary}
        onended={checkBoundary}
        onerror={() => {
          ready = false;
          looping = false;
          playbackError = 'Could not load the source video.';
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
        class="input w-full input-sm"
        type="number"
        min="0"
        max={Math.max(0, clip.duration_ms - 1) / 1000}
        step="0.001"
        value={startMs / 1000}
        onchange={changeStart}
      />
    </label>
    <div class="flex flex-wrap gap-2">
      <button class="btn btn-sm" disabled={!ready} onclick={() => setStart(currentTime)}
        >Use playhead</button
      >
      <button class="btn btn-sm" disabled={!ready} onclick={preview} aria-pressed={looping}
        >{looping ? 'Stop loop' : 'Play loop'}</button
      >
    </div>
    <p class="text-xs text-base-content/70 tabular-nums">
      Playhead {fmt(currentTime * 1000)} · Excerpt {fmt(startMs)}–{fmt(endMs)}
    </p>
    {#if visibility && endMs - startMs < visibility.duration * 1000 - 1}
      <p class="text-xs text-base-content/70">
        This excerpt repeats to fill the clip’s screen time.
      </p>
    {/if}
    {#if playbackError}<p class="text-xs text-error" role="alert">{playbackError}</p>{/if}
  {/if}
  {#if visibility}
    <p class="border-t border-base-300 pt-3 text-xs text-base-content/70 tabular-nums">
      On screen {fmt(visibility.enter * 1000)}–{fmt(visibility.exit * 1000)}
    </p>
  {/if}
</div>
