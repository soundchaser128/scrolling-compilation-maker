<script lang="ts">
  import "../app.css";
  import { page } from "$app/state";
  import { resolve } from "$app/paths";

  let { children } = $props();
  let step = $derived(page.route.id === "/edit" ? 2 : page.route.id === "/render" ? 3 : 1);
  let title = $derived(
    page.route.id === "/"
      ? "Find clips"
      : step === 1
        ? "Pick clips"
        : step === 2
          ? "Edit compilation"
          : "Render compilation",
  );
  const stages = [
    { label: "Pick clips", route: "/clips" },
    { label: "Edit", route: "/edit" },
    { label: "Render", route: "/render" },
  ] as const;
</script>

<svelte:head><title>{title} — Scrolling Compilation Maker</title></svelte:head>
<div class="bg-base-200 text-base-content min-h-screen">
  <header class="border-base-300 bg-base-100 border-b">
    <div
      class="mx-auto flex max-w-[96rem] flex-wrap items-center justify-between gap-x-6 gap-y-2 px-4 py-2 sm:px-8"
    >
      <p class="text-sm font-bold">Scrolling Compilation Maker</p>
      <nav aria-label="Workflow" class="w-full sm:w-auto">
        <ol class="steps w-full text-xs font-semibold sm:w-80 sm:text-sm">
          {#each stages as stage, index (stage.route)}
            <li
              class={["step", { "step-neutral": step >= index + 1 }]}
              aria-current={step === index + 1 ? "step" : undefined}
            >
              {#if step > index + 1}
                <a class="underline-offset-4 hover:underline" href={resolve(stage.route)}
                  >{stage.label}</a
                >
              {:else}
                {stage.label}
              {/if}
            </li>
          {/each}
        </ol>
      </nav>
    </div>
  </header>
  <main class="mx-auto max-w-[96rem] px-4 py-5 sm:px-8 sm:py-7">
    <h1 class="mb-5 text-2xl font-extrabold tracking-tight sm:text-3xl">{title}</h1>
    {@render children()}
  </main>
</div>
