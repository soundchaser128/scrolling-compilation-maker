<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '#lib/api.js';
  import type { RenderStatus } from '#lib/types.js';

  let { id }: { id: string } = $props();
  let status = $state<RenderStatus | null>(null);
  let error = $state<string | null>(null);

  onMount(() => {
    let active = true;
    let timer: ReturnType<typeof setTimeout>;

    async function poll() {
      try {
        const next = await api.status(id);
        if (!active) return;
        status = next;
        if (next.state !== 'done' && next.state !== 'failed') timer = setTimeout(poll, 1000);
      } catch (e) {
        if (active) error = String(e);
      }
    }

    void poll();
    return () => {
      active = false;
      clearTimeout(timer);
    };
  });

  const pct = $derived(Math.round((status?.progress ?? 0) * 100));
</script>

{#if error}
  <div class="mt-6 alert alert-error" role="alert">{error}</div>
{:else}
  <section class="card mt-6 bg-base-100 card-border">
    <div class="card-body">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div class="eyebrow">RENDER STATUS</div>
          <h2 class="mt-2 text-xl font-bold capitalize">{status?.state ?? 'queued'}</h2>
        </div>
        <span class="text-2xl font-bold">{pct}%</span>
      </div>
      <progress
        class="progress mt-4 w-full progress-neutral"
        value={pct}
        max="100"
        aria-label="Render progress"
      ></progress>{#if status?.state === 'failed'}<div class="mt-3 alert alert-error" role="alert">
          {status.error}
        </div>{/if}{#if status?.state === 'done' && status.output_path}<a
          class="btn mt-4 self-start btn-neutral"
          href={api.outputUrl(id)}
          rel="external"
          download>Download compilation ↓</a
        ><a class="btn self-start btn-neutral" href={api.summaryUrl(id)} rel="external" download
          >Download Markdown summary ↓</a
        >{/if}
    </div>
  </section>
{/if}
