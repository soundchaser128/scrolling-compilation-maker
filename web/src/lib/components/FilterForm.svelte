<script lang="ts">
  import { api } from "#lib/api.js";
  import type { ClipSearch } from "#lib/types.js";
  import Autocomplete from "./Autocomplete.svelte";

  let {
    initial,
    loading,
    onSearch,
  }: {
    initial: ClipSearch | null;
    loading: boolean;
    onSearch: (search: ClipSearch) => void;
  } = $props();

  function initialSearch(): ClipSearch {
    return initial
      ? { ...initial }
      : {
          query: "",
          tags: [],
          people: [],
          orientation: "any",
          category: "",
          order: "relevance",
          maxDurationSeconds: 60,
          withImages: false,
        };
  }

  let filters = $state(initialSearch());
  let tagInput = $state("");
  let personInput = $state("");
  let activeFilters = $derived(
    Number(filters.tags.length > 0 || tagInput.trim() !== "") +
      Number(filters.people.length > 0 || personInput.trim() !== "") +
      Number(filters.orientation !== "any") +
      Number(filters.category !== ""),
  );

  function enteredItems(items: string[], input: string) {
    const pending = input
      .split(",")
      .map((item) => item.trim())
      .filter(Boolean);
    return [...new Set([...items, ...pending])];
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (loading) return;

    filters.tags = enteredItems(filters.tags, tagInput);
    filters.people = enteredItems(filters.people, personInput);
    tagInput = "";
    personInput = "";
    onSearch({ ...filters, query: filters.query.trim() });
  }
</script>

<form
  role="search"
  aria-label="Clip library"
  class="rounded-box border-base-300 bg-base-100 mb-5 border"
  onsubmit={submit}
>
  <div
    class="grid grid-cols-[minmax(0,1fr)_auto] items-end gap-3 p-4 md:grid-cols-[minmax(0,1fr)_auto_12rem]"
  >
    <label class="field">
      <span>Search clips</span>
      <input
        type="search"
        name="query"
        class="input input-lg w-full font-normal"
        placeholder="Search the library"
        bind:value={filters.query}
      />
    </label>
    <button type="submit" class="btn btn-lg" disabled={loading}>Search</button>
    <label class="field col-span-2 md:col-span-1">
      <span>Order by</span>
      <select class="select md:select-lg w-full text-sm font-normal" bind:value={filters.order}>
        <option value="relevance">Best match</option>
        <option value="newest">Newest</option>
        <option value="popularity">Most popular</option>
      </select>
    </label>
  </div>

  <details
    class="collapse-arrow border-base-300 collapse z-20 overflow-visible rounded-t-none border-t"
  >
    <summary class="collapse-title min-h-0 px-4 py-3 text-sm font-semibold">
      Filters{activeFilters ? ` (${activeFilters})` : ""}
    </summary>
    <div class="collapse-content grid gap-4 px-4 sm:grid-cols-2 lg:grid-cols-4">
      <Autocomplete
        label="Tags"
        placeholder="Search tags"
        bind:value={tagInput}
        bind:items={filters.tags}
        search={api.tags}
      />
      <Autocomplete
        label="People"
        placeholder="Search people"
        bind:value={personInput}
        bind:items={filters.people}
        search={api.people}
      />
      <label class="field">
        <span>Orientation</span>
        <select class="select w-full" bind:value={filters.orientation}>
          <option value="any">Any orientation</option>
          <option value="portrait">Portrait</option>
          <option value="landscape">Landscape</option>
          <option value="square">Square</option>
        </select>
      </label>
      <label class="field">
        <span>Category</span>
        <select class="select w-full" bind:value={filters.category}>
          <option value="">All categories</option>
          <option value="rule34">Rule 34</option>
          <option value="professional">Professional</option>
          <option value="independent">Independent</option>
        </select>
      </label>
      <label class="field">
        <span>Max duration (seconds)</span>
        <input type="number" min="1" class="input w-full" bind:value={filters.maxDurationSeconds} />
      </label>
    </div>
  </details>
</form>
