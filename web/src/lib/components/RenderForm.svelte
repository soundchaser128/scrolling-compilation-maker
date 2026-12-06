<script lang="ts">
  import type { Codec, Effort, Quality, RenderRequest } from '#lib/types.js';

  import {
    compilationIssue,
    compilationRequest,
    selectedClips,
    workflow
  } from '#lib/workflow.svelte.js';

  let codec = $state<Codec>('x264');
  let quality = $state<Quality>('medium');
  let effort = $state<Effort>('medium');
  let gpu = $state(false);
  let { onRender, loading }: { onRender: (request: RenderRequest) => void; loading: boolean } =
    $props();

  function submit() {
    onRender({ ...compilationRequest(), codec, quality, effort, gpu });
  }

  let chosen = $derived(selectedClips());
  let issue = $derived(compilationIssue(chosen, workflow.timing));
  let {
    viewport_width: width,
    viewport_height: height,
    duration_secs: duration
  } = $derived(workflow.timing);
</script>

<section class="card bg-base-100 shadow-sm card-border">
  <div class="card-body p-6 sm:p-8">
    <h2 class="text-xl font-bold">Encoding settings</h2>
    <p class="mb-4 text-sm text-base-content/75 tabular-nums">
      {chosen.length} clips · {width} × {height} · {duration ?? '–'}s
    </p>
    <div class="grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
      <label class="field"
        ><span>Codec</span><select class="select w-full" bind:value={codec}
          ><option value="x264">H.264</option><option value="hevc">HEVC</option><option value="av1"
            >AV1</option
          ></select
        ></label
      >
      <label class="field"
        ><span>Quality</span><select class="select w-full" bind:value={quality}
          ><option value="low">Low</option><option value="medium">Medium</option><option
            value="high">High</option
          ><option value="veryhigh">Very High</option></select
        ></label
      >
      <label class="field"
        ><span>Encoding effort</span><select class="select w-full" bind:value={effort}
          ><option value="low">Low</option><option value="medium">Medium</option><option
            value="high">High</option
          ></select
        ></label
      >
      <label class="flex items-center gap-3 self-end rounded-box border border-base-300 p-3"
        ><input class="checkbox" type="checkbox" bind:checked={gpu} /><span
          class="text-sm font-bold">GPU encoding</span
        ></label
      >
    </div>
    <div class="mt-6 border-t border-base-300 pt-6">
      {#if issue}<p class="mb-3 text-sm text-base-content/75">{issue}</p>{/if}
      <button class="btn btn-neutral" onclick={submit} disabled={issue !== null || loading}>
        Render compilation
      </button>
    </div>
  </div>
</section>
