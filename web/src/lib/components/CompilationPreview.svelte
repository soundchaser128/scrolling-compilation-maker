<script lang="ts">
  import { onDestroy } from "svelte";
  import { api } from "#lib/api.js";
  import { getProjectWorkflow } from "#lib/workflow.svelte.js";
  import type { CompilationRequest } from "#lib/types.js";

  let { request, issue }: { request: CompilationRequest; issue: string | null } = $props();
  const project = getProjectWorkflow();
  let aspect = $derived(request.viewportWidth / request.viewportHeight);
  let job = $state<string | null>(null);
  let url = $state<string | null>(null);
  let pending = $state(false);
  let error = $state<string | null>(null);
  let revision = 0;
  let controller: AbortController | undefined;
  let timer: ReturnType<typeof setTimeout>;
  let videoElement = $state<HTMLVideoElement>();

  function discard() {
    revision += 1;
    controller?.abort();
    clearTimeout(timer);
    if (job) void api.cancelPreview(job).catch(() => undefined);
    job = null;
    url = null;
    pending = false;
    error = null;
  }

  onDestroy(discard);

  async function start() {
    discard();
    const current = revision;
    pending = true;
    try {
      const { id } = await api.preview(project.project.id, request);
      if (current !== revision) {
        void api.cancelPreview(id).catch(() => undefined);
        return;
      }
      job = id;
      controller = new AbortController();
      void poll(id, controller.signal);
    } catch (reason) {
      if (current === revision) {
        pending = false;
        error = String(reason);
      }
    }
  }

  async function poll(id: string, signal: AbortSignal) {
    try {
      const status = await api.previewStatus(id, signal);
      if (signal.aborted) return;
      if (status.state === "failed") {
        error = status.error ?? "Preview generation failed.";
        pending = false;
        url = null;
        return;
      }
      if (status.previewUrl) {
        url = status.previewUrl;
        pending = false;
        videoElement?.play().catch(() => undefined);
      }
      if (status.state !== "done") timer = setTimeout(() => void poll(id, signal), 500);
      else if (!status.previewUrl) {
        error = "The preview finished without playable media.";
        pending = false;
      }
    } catch (reason) {
      if (!signal.aborted) {
        error = String(reason);
        pending = false;
      }
    }
  }

  function playPreview(source: string) {
    return (player: HTMLVideoElement) => {
      let active = true;
      let dispose: (() => void) | undefined;

      void import("hls.js")
        .then(({ default: Hls }) => {
          if (!active) return;
          if (Hls.isSupported()) {
            const hls = new Hls({ startPosition: 0 });
            dispose = () => hls.destroy();
            hls.on(Hls.Events.ERROR, (_, detail) => {
              if (detail.fatal)
                error = "Preview playback stopped. Generate a new preview to try again.";
            });
            hls.loadSource(source);
            hls.attachMedia(player);
          } else if (player.canPlayType("application/vnd.apple.mpegurl")) {
            player.src = source;
            dispose = () => {
              player.removeAttribute("src");
              player.load();
            };
          } else {
            error = "This browser cannot play the preview.";
          }
        })
        .catch(() => {
          if (active) error = "Could not load the preview player.";
        });

      return () => {
        active = false;
        dispose?.();
      };
    };
  }
</script>

<section aria-labelledby="preview-title">
  <div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
    <h2 id="preview-title" class="text-sm font-bold">Compilation preview</h2>
    <div class="flex flex-wrap gap-2">
      {#if job || pending}
        <button class="btn btn-ghost btn-sm" onclick={discard}>
          {pending ? "Cancel" : "Close preview"}
        </button>
      {/if}
      <button class="btn btn-sm" onclick={start} disabled={issue !== null || pending}>
        {url || error ? "Regenerate preview" : "Generate preview"}
      </button>
    </div>
  </div>
  <div class="bg-neutral grid min-h-52 place-items-center p-3 sm:min-h-64 sm:p-5">
    <div
      class="rounded-field relative w-full overflow-hidden bg-black"
      style:aspect-ratio={aspect}
      style:max-width={`clamp(${aspect * 16}rem, calc(${aspect * 100}dvh - ${aspect * 35}rem), ${aspect * 32}rem)`}
    >
      {#if url}
        <video
          bind:this={videoElement}
          {@attach playPreview(url)}
          controls
          playsinline
          aria-label="Compilation preview"
          onerror={() => (error = "Could not play this preview.")}
          class="absolute inset-0 h-full w-full object-contain"
        ></video>
      {/if}
    </div>
  </div>
  <div class="text-base-content/75 min-h-12 px-4 py-3 text-sm" role="status">
    {#if pending}
      <span class="loading loading-sm loading-spinner align-middle" aria-hidden="true"></span>
      Preparing preview…
    {:else if error}
      <span class="text-error">{error}</span>
    {:else if issue}
      {issue}
    {:else if !url}
      Generate a preview to watch the current clip order, timing, and output settings.
    {:else}
      {request.durationSecs}s · {request.viewportWidth} × {request.viewportHeight}
    {/if}
  </div>
</section>
