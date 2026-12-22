<script lang="ts">
  // A list with a way out: names from a newer patch can still be typed.
  let {
    label,
    value = $bindable(),
    options,
    disabled = false
  }: { label: string; value: string; options: string[]; disabled?: boolean } = $props();

  const OTHER = '\u0000';
  let typing = $state(false);
  const free = $derived(typing || (value !== '' && !options.includes(value)));

  function pick(next: string) {
    typing = next === OTHER;
    value = typing ? '' : next;
  }
</script>

<div class="label">
  <label class="label">
    {label}
    <select class="field" {disabled} value={free ? OTHER : value} onchange={(e) => pick(e.currentTarget.value)}>
      <option value="">정하지 않음</option>
      {#each options as o (o)}<option value={o}>{o}</option>{/each}
      <option value={OTHER}>직접 입력</option>
    </select>
  </label>
  {#if free}<input class="field" maxlength="60" readonly={disabled} aria-label="{label} 직접 입력" bind:value />{/if}
</div>
