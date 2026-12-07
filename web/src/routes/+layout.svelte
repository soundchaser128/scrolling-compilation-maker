<script lang="ts">
  import "../app.css";
  import { resolve } from "$app/paths";

  let { children } = $props();
</script>

<div class="bg-base-200 text-base-content min-h-screen">
  <header class="border-base-300 bg-base-100 border-b">
    <div class="mx-auto max-w-[96rem] px-4 py-3 sm:px-8">
      <a class="text-sm font-bold hover:underline" href={resolve("/")}>
        Scrolling Compilation Maker
      </a>
    </div>
  </header>
  <main class="mx-auto max-w-[96rem] px-4 py-5 sm:px-8 sm:py-7">
    {@render children()}
  </main>
</div>
