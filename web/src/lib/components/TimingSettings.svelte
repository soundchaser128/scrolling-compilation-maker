<script lang="ts">
  import { getProjectWorkflow, selectedClips } from "#lib/workflow.svelte.js";
  import { clipWidth } from "#lib/timing.js";

  const project = getProjectWorkflow();
  const workflow = project.draft;

  let chosen = $derived(selectedClips(workflow));
  let distance = $derived(
    chosen.reduce((sum, clip) => sum + clipWidth(clip, workflow.timing), 0) -
      workflow.timing.viewportWidth,
  );
  let aspect = $derived(`${workflow.timing.viewportWidth}:${workflow.timing.viewportHeight}`);

  function changed() {
    project.changed();
  }

  function setAspect(event: Event) {
    const [width, height] = (event.currentTarget as HTMLSelectElement).value.split(":").map(Number);
    workflow.timing.viewportWidth = width;
    workflow.timing.viewportHeight = height;
    changed();
  }
</script>

<div>
  <div class="grid gap-4 sm:grid-cols-2">
    <label class="field">
      <span>Compilation duration (seconds)</span>
      <input
        class="input w-full"
        type="number"
        min="1"
        max="120"
        step="1"
        bind:value={workflow.timing.durationSecs}
        oninput={changed}
      />
    </label>
    <label class="field">
      <span>Output aspect ratio</span>
      <select class="select w-full" value={aspect} onchange={setAspect}>
        <option value="1080:1920">9:16 · Portrait</option>
        <option value="1920:1080">16:9 · Landscape</option>
        <option value="1080:1080">1:1 · Square</option>
      </select>
    </label>
    <label class="field">
      <span>Scroll movement</span>
      <select class="select w-full" bind:value={workflow.timing.easing} onchange={changed}>
        <option value="linear">Linear</option><option value="ease">Ease</option>
      </select>
    </label>
    <label class="field">
      <span>Crop each clip</span>
      <select class="select w-full" bind:value={workflow.timing.crop} onchange={changed}>
        <option value="">Original aspect ratio</option><option value="9:16">9:16</option>
        <option value="16:9">16:9</option><option value="1:1">1:1</option>
      </select>
    </label>
  </div>
  {#if distance <= 0}
    <p class="text-base-content/70 mt-3 text-sm">
      The clips must be wider than the output frame for the compilation to scroll.
    </p>
  {/if}
</div>
