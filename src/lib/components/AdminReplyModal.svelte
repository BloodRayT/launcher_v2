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
    <!-- Окно нарисовано ассетом пользователя (static/img/admin-window.webp):
         текст ответа и поле ответа живут на панели сообщения, кнопки — поверх
         запечённых. Пропорции контейнера = пропорциям картинки (3:4), координаты
         оверлеев в процентах попадают точно в дизайн. -->
    <div class="relative aspect-[3/4] h-[min(94vh,1080px)]" style="container-type: size">
      <h1 id="admin-reply-title" class="sr-only">Сообщение от администрации</h1>
      <img src="/img/admin-window.webp" alt="" class="absolute inset-0 h-full w-full object-contain" draggable="false" />

      <button
        type="button"
        onclick={finish}
        class="absolute left-[86.4%] top-[22.4%] aspect-square w-[7%] rounded-full focus-visible:outline focus-visible:outline-2 focus-visible:outline-ember-300"
        aria-label="Закрыть окно"
      ></button>

      <div class="absolute left-[8.5%] top-[49.2%] flex h-[27.5%] w-[83%] flex-col gap-[1.5cqw] rounded-2xl border border-white/10 bg-[#20130e]/95 p-[3%]">
        <div class="min-h-0 flex-1 overflow-y-auto pr-[1%]">
          <p class="text-[2.1cqw] leading-relaxed whitespace-pre-wrap text-sand-100">{unread.reply}</p>
        </div>
        <label for="admin-reply-answer" class="sr-only">Ответ администрации</label>
        <textarea
          id="admin-reply-answer"
          bind:value={answer}
          rows="2"
          spellcheck="false"
          placeholder="Введите ответное сообщение администрации..."
          class="w-full resize-none rounded-lg border border-white/10 bg-black/40 px-[2.5%] py-[2%] text-[1.9cqw] text-sand-50 placeholder:text-sand-500/70"
        ></textarea>
        {#if error}
          <p class="text-[1.7cqw] font-semibold text-red-300">{error}</p>
        {/if}
      </div>

      <button
        type="button"
        onclick={finish}
        class="absolute left-[8.8%] top-[78.2%] h-[6.8%] w-[32%] rounded-full focus-visible:outline focus-visible:outline-2 focus-visible:outline-white"
        aria-label="Закрыть"
      ></button>
      <button
        type="button"
        onclick={sendAnswer}
        disabled={sending || !answer.trim()}
        class="absolute left-[42.4%] top-[78.2%] h-[6.8%] w-[49%] rounded-full focus-visible:outline focus-visible:outline-2 focus-visible:outline-white"
        aria-label="Отправить сообщение"
      >
        {#if sending || !answer.trim()}
          <span class="absolute inset-0 rounded-full bg-coal-950/50" aria-hidden="true"></span>
        {/if}
      </button>
    </div>
  </div>
{/if}