<script lang="ts">
  import { workflow, saveWorkflow, selectedClips } from "#lib/workflow.svelte.js";
  import { clipWidth } from "#lib/timing.js";

  let chosen = $derived(selectedClips());
  let distance = $derived(
    chosen.reduce((sum, clip) => sum + clipWidth(clip, workflow.timing), 0) -
      workflow.timing.viewport_width,
  );
  let aspect = $derived(`${workflow.timing.viewport_width}:${workflow.timing.viewport_height}`);

  function changed() {
    workflow.jobId = null;
    saveWorkflow();
  }

  function setAspect(event: Event) {
    const [width, height] = (event.currentTarget as HTMLSelectElement).value.split(":").map(Number);
    workflow.timing.viewport_width = width;
    workflow.timing.viewport_height = height;
    changed();
  }
</script>

<div>
  <div class="grid gap-4 sm:grid-cols-2">
    <label class="field"
      ><span>Compilation duration (seconds)</span>
      <input
        class="input w-full"
        type="number"
        min="1"
        max="120"
        step="1"
        bind:value={workflow.timing.duration_secs}
        onchange={changed}
      />
    </label>
    <label class="field"
      ><span>Output aspect ratio</span>
      <select class="select w-full" value={aspect} onchange={setAspect}>
        <option value="1080:1920">9:16 · Portrait</option>
        <option value="1920:1080">16:9 · Landscape</option>
        <option value="1080:1080">1:1 · Square</option>
      </select>
    </label>
    <label class="field"
      ><span>Scroll movement</span>
      <select class="select w-full" bind:value={workflow.timing.easing} onchange={changed}>
        <option value="linear">Linear</option><option value="ease">Ease</option>
      </select>
    </label>
    <label class="field"
      ><span>Crop each clip</span>
      <select class="select w-full" bind:value={workflow.timing.crop} onchange={changed}>
        <option value="">Original aspect ratio</option><option value="9:16">9:16</option>
        <option value="16:9">16:9</option><option value="1:1">1:1</option>
      </select>
    </label>
  </div>
  <p class="text-base-content/70 mt-3 text-sm">
    {#if distance > 0 && workflow.timing.duration_secs > 0}
      {(distance / workflow.timing.duration_secs).toFixed(0)} px/s average scroll speed
    {:else if distance <= 0}
      The clips must be wider than the output frame for the compilation to scroll.
    {/if}
  </p>
</div>
