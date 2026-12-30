<script lang="ts">
  // «Сообщение от администрации»: ответ на тикет игрока (GET /economy/feedback/mine).
  // Окно не закрывается кликом мимо и Escape — только «Закрыть» или «Отправить
  // сообщение»; оба помечают тикет прочитанным, и пока это не сделано, ответ
  // снова показывается при каждом запуске лаунчера. Ответ игрока уходит в тот
  // же тикет (feedback_send с ticketId) и виден админу в общей переписке.
  import { onMount } from "svelte";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { profile, initProfileStore, markFeedbackRead } from "#lib/stores/profile.svelte.ts";
  import { errorText } from "#lib/utils/platform.ts";

  interface Ticket {
    id: number;
    kind: string;
    text: string;
    created: number;
    done: number | boolean | null;
    reply: string | null;
  }

  let unread = $state<Ticket | null>(null);
  let answer = $state("");
  let sending = $state(false);
  let error = $state<string | null>(null);

  async function load(): Promise<void> {
    if (!isTauri()) return;
    await initProfileStore();
    try {
      const res = await invoke<{ feedback?: Ticket[] }>("feedback_mine");
      unread =
        (res.feedback ?? []).find((t) => t.reply && !profile.readFeedbackIds.includes(t.id)) ??
        null;
    } catch {
      unread = null;
    }
    answer = "";
    error = null;
  }

  function finish(): void {
    if (unread) markFeedbackRead(unread.id);
    void load();
  }

  async function sendAnswer(): Promise<void> {
    const body = answer.trim();
    if (!body || !unread || sending) return;
    sending = true;
    error = null;
    try {
      await invoke("feedback_send", {
        kind: "вопрос",
        text: body,
        contact: "",
        withLog: false,
        history: [],
        ticketId: unread.id,
      });
      finish();
    } catch (err) {
      error = errorText(err, "Не удалось отправить ответ.");
    } finally {
      sending = false;
    }
  }

  onMount(load);
</script>

{#if unread}
  <div
    class="fixed inset-0 z-[90] flex items-center justify-center bg-coal-950/95 p-4 backdrop-blur-md"
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="admin-reply-title"
  >
    <div class="relative w-full max-w-lg rounded-2xl border border-white/10 bg-coal-900 p-7 shadow-2xl">
      <button
        type="button"
        onclick={finish}
        class="absolute top-4 right-4 grid h-8 w-8 place-items-center rounded-full bg-coal-800 text-sand-300 transition hover:bg-coal-700 hover:text-sand-50"
        aria-label="Закрыть окно"
      >
        <svg class="h-3.5 w-3.5" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
          <path d="M3 3l8 8M11 3l-8 8" stroke-linecap="round" />
        </svg>
      </button>

      <h1 id="admin-reply-title" class="flex items-center gap-2 text-xl font-extrabold text-sand-50">
        Сообщение от администрации
        <svg class="h-5 w-5 text-ember-400" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
          <path d="M8 1.5l5 2v4c0 3.2-2.1 5.6-5 6.9-2.9-1.3-5-3.7-5-6.9v-4l5-2z" stroke-linejoin="round" />
        </svg>
      </h1>

      <div class="mt-4 max-h-48 overflow-y-auto rounded-xl border border-white/10 bg-coal-800 p-4">
        <p class="text-sm leading-relaxed whitespace-pre-wrap text-sand-100">{unread.reply}</p>
      </div>

      <label for="admin-reply-answer" class="mt-3 mb-1.5 block text-xs font-semibold text-sand-300">
        Ответ администрации
      </label>
      <textarea
        id="admin-reply-answer"
        bind:value={answer}
        rows="3"
        spellcheck="false"
        placeholder="Введите ответное сообщение администрации..."
        class="glass-input w-full resize-y rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
      ></textarea>

      {#if error}
        <p class="mt-2 text-xs font-semibold text-red-300">{error}</p>
      {/if}

      <div class="mt-4 flex items-center justify-end gap-2">
        <button
          type="button"
          onclick={finish}
          class="rounded-xl bg-coal-800 px-5 py-2.5 text-sm font-semibold text-sand-300 hover:bg-coal-700 hover:text-sand-50"
        >
          Закрыть
        </button>
        <button
          type="button"
          onclick={sendAnswer}
          disabled={sending || !answer.trim()}
          class="ember-glow rounded-xl bg-gradient-to-b from-ember-400 to-ember-500 px-5 py-2.5 text-sm font-bold text-white transition hover:brightness-110 disabled:opacity-50"
        >
          Отправить сообщение
        </button>
      </div>
    </div>
  </div>
{/if}