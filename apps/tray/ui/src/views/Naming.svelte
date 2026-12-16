<script lang="ts">
  import type { NamingData } from '../lib/types';
  import { action } from '../lib/api';
  import { secsLeft } from '../lib/clock.svelte';
  import Countdown from '../lib/Countdown.svelte';
  let { data }: { data: NamingData } = $props();
  let title = $state('');
  let confirming = $state(false);
  // Sent on every change, so it also applies on «Пропустить» and when the dialog times out (D-012).
  let summarizer = $state('');
  $effect(() => { summarizer = data.summarizer ?? ''; });
  const left = $derived(secsLeft(data.deadlineMs));
  const submit = () => action('submit', { title: title.trim() });
  function onkey(e: KeyboardEvent) {
    if (e.key === 'Escape') { if (confirming) confirming = false; else action('skip'); }
    else if (e.key === 'Enter' && (e.target as HTMLElement)?.tagName === 'INPUT' && (e.target as HTMLInputElement).type === 'text') submit();
  }
  function focusEl(el: HTMLInputElement) { el.focus(); }
</script>

<svelte:window onkeydown={onkey} />
<div class="card">
  {#if confirming}
  <p class="title">Удалить запись?</p>
  <div class="sub" style="white-space:normal">Файл записи будет удалён без расшифровки и саммари. Без ответа запись сохранится.</div>
  <div class="row">
    <button class="danger solid" onclick={() => action('delete')}>Да</button>
    <button onclick={() => (confirming = false)}>Нет</button>
    <span class="spacer"></span>
    <span class="sub">{left} с</span>
  </div>
  {:else}
  <label class="title" for="name">Запись сохранена. Название (необязательно):</label>
  <input id="name" type="text" bind:value={title} use:focusEl autocomplete="off" />
  {#if data.summarizers?.length}
    <fieldset>
      <legend>Саммари делает:</legend>
      {#each data.summarizers as s (s.id)}
        <label class="radio">
          <input type="radio" name="summarizer" value={s.id} bind:group={summarizer} onchange={() => action('summarizer', { value: s.id })} />
          {s.label}
        </label>
      {/each}
    </fieldset>
  {/if}
  <div class="row">
    <button class="primary" onclick={submit}>Сохранить</button>
    <button onclick={() => action('skip')}>Пропустить</button>
    <button class="danger" onclick={() => (confirming = true)}>Удалить</button>
    <span class="spacer"></span>
    <span class="sub">{left} с</span>
  </div>
  {/if}
  <Countdown deadlineMs={data.deadlineMs} />
</div>

<style>
  fieldset { border: none; margin: 0; padding: 0; display: grid; grid-template-columns: 1fr 1fr; gap: 2px 10px; }
  legend { padding: 0; margin-bottom: 2px; font-size: 12px; color: var(--muted); }
  .radio { display: flex; align-items: center; gap: 6px; font-size: 12px; cursor: pointer; }
  .radio input { margin: 0; }
</style>
