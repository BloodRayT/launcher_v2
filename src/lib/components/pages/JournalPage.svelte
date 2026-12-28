<script lang="ts">
  // Раздел «Журнал» (иконка документа в TopNav): события лаунчера,
  // копирование в буфер и сохранение в файл.
  import { tick } from "svelte";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import {
    clearJournal,
    journal,
    journalInfo,
    journalLine,
    journalText,
  } from "#lib/stores/journal.svelte.ts";
  import { copyText, errorText } from "#lib/utils/platform.ts";

  let logEl: HTMLDivElement | undefined = $state();
  let status = $state<string | null>(null);
  const empty = $derived(journal.entries.length === 0);

  const levelClass: Record<string, string> = {
    info: "text-sand-200",
    warn: "text-warning",
    error: "text-offline",
  };

  // Автопрокрутка вниз при новых записях, пока открыт журнал.
  $effect(() => {
    void journal.entries.length;
    void tick().then(() => {
      if (logEl) logEl.scrollTop = logEl.scrollHeight;
    });
  });

  async function copyLog() {
    status = null;
    if (empty) return;
    const ok = await copyText(journalText());
    status = ok ? "Журнал скопирован в буфер обмена" : "Не удалось скопировать журнал";
  }

  function journalFilename(): string {
    const d = new Date();
    const pad = (n: number) => String(n).padStart(2, "0");
    return `fenixcraft-log-${d.getFullYear()}${pad(d.getMonth() + 1)}${pad(d.getDate())}-${pad(d.getHours())}${pad(d.getMinutes())}${pad(d.getSeconds())}.log`;
  }

  async function saveLog() {
    status = null;
    if (empty) return;
    const filename = journalFilename();
    const content = journalText() + "\n";
    if (isTauri()) {
      try {
        const path = await invoke<string>("save_journal", { content, filename });
        status = `Журнал сохранён: ${path}`;
        journalInfo("journal", `Журнал сохранён в файл: ${path}`);
      } catch (err) {
        status = errorText(err, "Не удалось сохранить журнал");
      }
      return;
    }
    // Предпросмотр в браузере: скачиваем как файл.
    const blob = new Blob([content], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
    status = `Файл ${filename} скачан`;
  }

  function clearAll() {
    clearJournal();
    status = "Журнал очищен";
  }
</script>

<section class="flex min-h-0 flex-1 flex-col px-8 pt-2 pb-3">
  <div class="mb-4 flex shrink-0 items-center justify-between gap-3">
    <h1 class="text-3xl font-extrabold text-sand-50">Журнал</h1>
    <div class="flex items-center gap-2">
      <button
        type="button"
        onclick={copyLog}
        disabled={empty}
        class="rounded-xl bg-coal-800 px-4 py-2 text-xs font-semibold text-sand-100 transition-colors hover:bg-coal-700 disabled:cursor-not-allowed disabled:opacity-40"
      >
        Копировать
      </button>
      <button
        type="button"
        onclick={() => void saveLog()}
        disabled={empty}
        class="rounded-xl bg-coal-800 px-4 py-2 text-xs font-semibold text-sand-100 transition-colors hover:bg-coal-700 disabled:cursor-not-allowed disabled:opacity-40"
      >
        Сохранить в файл
      </button>
      <button
        type="button"
        onclick={clearAll}
        disabled={empty}
        class="rounded-xl px-3 py-2 text-xs font-semibold text-sand-500 transition-colors hover:text-sand-100 disabled:cursor-not-allowed disabled:opacity-40"
      >
        Очистить
      </button>
    </div>
  </div>

  <div
    bind:this={logEl}
    class="glass thin-scroll min-h-0 flex-1 overflow-y-auto rounded-2xl p-5 font-mono text-xs leading-relaxed"
    role="log"
    aria-label="Журнал лаунчера"
  >
    {#if empty}
      <p class="text-sand-500">Журнал пуст. Здесь появятся события запуска, мониторинга серверов и ошибки.</p>
    {:else}
      {#each journal.entries as entry (entry.id)}
        <div class="{levelClass[entry.level] ?? 'text-sand-200'} break-words">{journalLine(entry)}</div>
      {/each}
    {/if}
  </div>

  {#if status}
    <p class="mt-2 shrink-0 text-xs text-sand-300" role="status">{status}</p>
  {/if}
</section>
