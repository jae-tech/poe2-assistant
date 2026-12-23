<script lang="ts">
  import type { Enhancement } from '#lib/bindings/Enhancement.ts';

  let { enhance }: { enhance: Enhancement } = $props();
</script>

<p class={enhance.worthwhile ? 'text-muted' : 'text-negative'}>{enhance.summary}</p>
{#if enhance.steps.length}
  <ol class="mt-2">
    {#each enhance.steps as step, i (step.kind)}
      <li class="grid grid-cols-[1.25rem_1fr] border-t border-line py-2">
        <span class="text-accent" aria-hidden="true">{i + 1}</span>
        <div>
          <strong class="font-semibold">{step.title}</strong>
          {#if step.choices.length}
            <ul class="my-1 space-y-1">
              {#each step.choices as c (c.name)}
                <li>
                  <span class="text-accent">{c.name}</span>: {c.effect}
                  {#if c.why}<span class="text-[13px] text-muted">({c.why})</span>{/if}
                </li>
              {/each}
            </ul>
          {/if}
          {#each step.details as d (d)}<p class="text-[13px] text-muted">{d}</p>{/each}
        </div>
      </li>
    {/each}
  </ol>
{/if}
<div class="border-t border-line pt-2 {enhance.steps.length ? '' : 'mt-2'}">
  <strong class="font-semibold">타락: {enhance.corruption.verdict}</strong>
  {#each enhance.corruption.reasons as r (r)}<p class="text-[13px] text-muted">{r}</p>{/each}
</div>
