<script lang="ts">
  import type { Codec, Effort, Quality, RenderRequest } from '#lib/types.js';

  import CompilationOptions from './CompilationOptions.svelte';
  import TimingSettings from './TimingSettings.svelte';
  import { compilationRequest, workflow } from '#lib/workflow.svelte.js';

  let codec = $state<Codec>('x264');
  let quality = $state<Quality>('medium');
  let effort = $state<Effort>('medium');
  let gpu = $state(false);
  let { onRender }: { onRender: (request: RenderRequest) => void } = $props();

  function submit() {
    onRender({ ...compilationRequest(), codec, quality, effort, gpu });
  }

  let valid = $derived(
    Number.isInteger(workflow.timing.duration_secs) &&
      workflow.timing.duration_secs >= 1 &&
      workflow.timing.duration_secs <= 120
  );
</script>

<section class="card bg-base-100 shadow-sm card-border">
  <div class="card-body p-6 sm:p-8">
    <div class="eyebrow">03 / RENDER</div>
    <h2 class="text-2xl font-bold">Output settings</h2>
    <TimingSettings />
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
      <CompilationOptions />
      <label class="flex items-center gap-3 self-end rounded-box border border-base-300 p-3"
        ><input class="checkbox" type="checkbox" bind:checked={gpu} /><span
          class="text-sm font-bold">GPU encoding</span
        ></label
      >
    </div>
    <div class="mt-6 border-t border-base-300 pt-6">
      <button class="btn btn-neutral" onclick={submit} disabled={!valid}>
        Render compilation <span aria-hidden="true">→</span>
      </button>
    </div>
  </div>
</section>
