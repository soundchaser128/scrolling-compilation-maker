<script lang="ts">
  import { saveWorkflow, workflow } from '#lib/workflow.svelte.js';

  function changed() {
    workflow.jobId = null;
    saveWorkflow();
  }
</script>

<label class="field">
  <span>Overlay text</span>
  <select class="select w-full" bind:value={workflow.overlay} onchange={changed}>
    <option value="none">None</option>
    <option value="performers">Performers</option>
    <option value="tags">Tags</option>
  </select>
</label>
<label class="field">
  <span>Song URL</span>
  <input
    class="input w-full"
    type="url"
    bind:value={workflow.song}
    onchange={changed}
    placeholder="Optional"
  />
</label>
