<script lang="ts">
  import { onDestroy } from 'svelte';
  import { api } from '#lib/api.js';
  import type { CompilationRequest } from '#lib/types.js';

  let { request, disabled }: { request: CompilationRequest; disabled: boolean } = $props();
  let job = $state<string | null>(null);
  let url = $state<string | null>(null);
  let pending = $state(false);
  let error = $state<string | null>(null);
  let revision = 0;
  let controller: AbortController | undefined;
  let timer: ReturnType<typeof setTimeout>;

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
      const { id } = await api.preview(request);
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
      if (status.state === 'failed') {
        error = status.error ?? 'Preview generation failed.';
        pending = false;
        url = null;
        return;
      }
      if (status.preview_url) {
        url = status.preview_url;
        pending = false;
      }
      if (status.state !== 'done') timer = setTimeout(() => void poll(id, signal), 500);
      else if (!status.preview_url) {
        error = 'The preview finished without playable media.';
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

      void import('hls.js')
        .then(({ default: Hls }) => {
          if (!active) return;
          if (Hls.isSupported()) {
            const hls = new Hls({ startPosition: 0 });
            dispose = () => hls.destroy();
            hls.on(Hls.Events.ERROR, (_, detail) => {
              if (detail.fatal)
                error = 'Preview playback stopped. Generate a new preview to try again.';
            });
            hls.loadSource(source);
            hls.attachMedia(player);
          } else if (player.canPlayType('application/vnd.apple.mpegurl')) {
            player.src = source;
            dispose = () => {
              player.removeAttribute('src');
              player.load();
            };
          } else {
            error = 'This browser cannot play the preview.';
          }
        })
        .catch(() => {
          if (active) error = 'Could not load the preview player.';
        });

      return () => {
        active = false;
        dispose?.();
      };
    };
  }
</script>

<section class="mt-4 border-t border-base-300 pt-4" aria-labelledby="preview-title">
  <div class="gap-4 sm:flex sm:items-center sm:justify-between">
    <h3 id="preview-title" class="mb-3 text-lg font-bold sm:mb-0">Compilation preview</h3>
    <div class="flex flex-wrap gap-2">
      {#if job || pending}
        <button class="btn btn-ghost btn-sm" onclick={discard}>Close preview</button>
      {/if}
      <button class="btn btn-sm" onclick={start} disabled={disabled || pending}>
        {url || error ? 'Generate new preview' : 'Generate preview'}
      </button>
    </div>
  </div>
  {#if pending}
    <p class="mt-4 flex items-center gap-2 text-sm" role="status">
      <span class="loading loading-sm loading-spinner" aria-hidden="true"></span>
      Preparing preview…
    </p>
  {/if}
  {#if error}<p class="mt-4 alert alert-error" role="alert">{error}</p>{/if}
  {#if url}
    <div class="mt-4 rounded-box bg-neutral p-2">
      <video
        {@attach playPreview(url)}
        controls
        playsinline
        aria-label="Compilation preview"
        onerror={() => (error = 'Could not play this preview.')}
        class="mx-auto block max-h-[60vh] w-full rounded-field"
      ></video>
    </div>
  {/if}
</section>
