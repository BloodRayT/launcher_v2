<script lang="ts">
  // Блок «Поддержка» в настройках: обращение в администрацию (тикет) и свои
  // сообщения с ответами. Отправка — Rust-команда feedback_send (POST
  // /api/launcher/feedback, личность игрока подставляется заголовками), чтение —
  // feedback_mine (GET /api/launcher/economy/feedback/mine). По желанию к
  // тексту прикладывается очищенный журнал лаунчера и игры (core::feedback).
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { nav } from "#lib/stores/nav.svelte.ts";
  import { profile } from "#lib/stores/profile.svelte.ts";
  import { journal, journalLine } from "#lib/stores/journal.svelte.ts";
  import { errorText } from "#lib/utils/platform.ts";

  interface Ticket {
    id: number;
    kind: string;
    text: string;
    created: number;
    done: number | boolean | null;
    reply: string | null;
  }

  const KINDS = [
    { id: "вопрос", label: "Вопрос", placeholder: "Что случилось или о чём хотите спросить?" },
    { id: "предложение", label: "Предложение", placeholder: "Что хотелось бы улучшить или добавить?" },
    { id: "ошибка", label: "Ошибка", placeholder: "Опишите ошибку: что делали и что произошло?" },
  ] as const;

  const KIND_LABELS: Record<string, string> = {
    вопрос: "Вопрос",
    предложение: "Предложение",
    ошибка: "Ошибка",
    bug: "Ошибка",
    launcher: "Лаунчер",
    game: "Игра",
    other: "Вопрос",
  };

  let tab = $state<"write" | "mine">("write");
  let kind = $state<(typeof KINDS)[number]["id"]>("вопрос");
  let text = $state("");
  let contact = $state("");
  let withLog = $state(true);
  let sending = $state(false);
  let notice = $state<{ ok: boolean; text: string } | null>(null);

  let tickets = $state<Ticket[]>([]);
  let ticketsLoaded = $state(false);
  let ticketsLoading = $state(false);
  let ticketsError = $state("");

  const placeholder = $derived(KINDS.find((k) => k.id === kind)?.placeholder ?? "");

  const tabClass = (active: boolean) =>
    `rounded-xl border px-4 py-2 text-sm font-semibold transition-colors ${
      active
        ? "glass-active border-ember-400/60 bg-coal-700 text-sand-50"
        : "border-white/10 bg-coal-800 text-sand-300 hover:border-white/20 hover:text-sand-50"
    }`;

  const chipClass = (active: boolean) =>
    `rounded-lg border px-3 py-1.5 text-xs font-semibold transition-colors ${
      active
        ? "border-ember-400/60 bg-ember-500/20 text-ember-200"
        : "border-white/10 bg-coal-800 text-sand-300 hover:border-white/20 hover:text-sand-50"
    }`;

  function kindLabel(value: string): string {
    return KIND_LABELS[value] ?? value;
  }

  function fmtDate(unix: number): string {
    if (!unix) return "";
    return new Date(unix * 1000).toLocaleString("ru-RU", {
      day: "2-digit",
      month: "2-digit",
      year: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
    });
  }

  /** В списке показываем только текст игрока — без приложенного журнала. */
  function ticketBody(raw: string): string {
    const cut = raw.indexOf("\n\n=== ");
    return (cut >= 0 ? raw.slice(0, cut) : raw).trim();
  }

  async function loadMine(): Promise<void> {
    if (ticketsLoading) return;
    ticketsLoading = true;
    ticketsError = "";
    if (!isTauri()) {
      tickets = [];
      ticketsError = "Свои сообщения видны только в приложении лаунчера.";
      ticketsLoaded = true;
      ticketsLoading = false;
      return;
    }
    try {
      const res = await invoke<{ feedback?: Ticket[]; available?: boolean; error?: string }>(
        "feedback_mine",
      );
      if (res.available === false || res.error) {
        tickets = [];
        ticketsError = res.error || "Сервер поддержки недоступен.";
      } else {
        tickets = res.feedback ?? [];
      }
      ticketsLoaded = true;
    } catch (err) {
      tickets = [];
      ticketsError = errorText(err, "Не удалось загрузить сообщения.");
      ticketsLoaded = true;
    } finally {
      ticketsLoading = false;
    }
  }

  async function send(): Promise<void> {
    const body = text.trim();
    if (!body) {
      notice = { ok: false, text: "Напишите сообщение — поле пустое." };
      return;
    }
    if (!isTauri()) {
      notice = { ok: false, text: "Отправка доступна только в приложении лаунчера." };
      return;
    }
    sending = true;
    notice = null;
    try {
      await invoke("feedback_send", {
        kind,
        text: body,
        contact: contact.trim(),
        withLog,
        history: journal.entries.map((entry) => journalLine(entry)),
      });
      text = "";
      contact = "";
      notice = { ok: true, text: "Сообщение отправлено. Ответ придёт во вкладку «Мои сообщения»." };
      await loadMine();
    } catch (err) {
      notice = { ok: false, text: errorText(err, "Не удалось отправить сообщение.") };
    } finally {
      sending = false;
    }
  }
</script>

<div class="glass rounded-2xl p-5">
  <div class="mb-4 flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-sm font-bold text-sand-50">Написать администрации</h2>
      <p class="mt-0.5 text-[11px] text-sand-500">Вопросы, предложения и ошибки — ответ придёт сюда же.</p>
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <button type="button" class={tabClass(tab === "write")} onclick={() => (tab = "write")}>
        Написать
      </button>
      <button
        type="button"
        class={tabClass(tab === "mine")}
        onclick={() => {
          tab = "mine";
          void loadMine();
        }}
      >
        Мои сообщения
      </button>
      <button
        type="button"
        class="rounded-xl border border-white/10 bg-coal-800 px-3 py-2 text-xs font-semibold text-sand-300 transition-colors hover:border-white/20 hover:text-sand-50"
        onclick={() => (nav.developerQrOpen = true)}
      >
        QR контактов
      </button>
    </div>
  </div>

  {#if tab === "write"}
    <div class="rounded-xl border border-white/10 bg-coal-900/40 p-4">
      <div class="flex flex-wrap gap-2">
        {#each KINDS as k (k.id)}
          <button type="button" class={chipClass(kind === k.id)} onclick={() => (kind = k.id)}>
            {k.label}
          </button>
        {/each}
      </div>

      <label for="support-text" class="mt-3 mb-1.5 block text-xs font-semibold text-sand-300">Сообщение</label>
      <textarea
        id="support-text"
        bind:value={text}
        rows={5}
        placeholder={placeholder}
        class="glass-input w-full resize-y rounded-xl px-3.5 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
      ></textarea>

      <label for="support-contact" class="mt-3 mb-1.5 block text-xs font-semibold text-sand-300">
        Другой способ связи (не обязательно)
      </label>
      <input
        id="support-contact"
        type="text"
        bind:value={contact}
        placeholder="Telegram, VK или почта"
        class="glass-input w-full rounded-xl px-3.5 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
      />

      <label class="mt-3 flex items-center gap-2 text-xs text-sand-300">
        <input type="checkbox" bind:checked={withLog} class="h-4 w-4 accent-ember-400" />
        Приложить журнал лаунчера и игры (личными данными вырезаны)
      </label>

      <p class="mt-2 text-[11px] leading-relaxed text-sand-500">
        Вместе с текстом отправятся ваше имя{#if profile.accountNick} {profile.accountNick}{/if} и версия
        лаунчера{#if withLog} и журнал лаунчера и игры{/if}. Ответ придёт сюда же, во вкладку «Мои сообщения».
      </p>

      <div class="mt-3 flex flex-wrap items-center gap-3">
        <button
          type="button"
          onclick={() => void send()}
          disabled={sending}
          class="rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-5 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-progress disabled:opacity-60"
        >
          {sending ? "Отправка…" : "Отправить"}
        </button>
        {#if notice}
          <p class="text-xs font-medium {notice.ok ? "text-online" : "text-offline"}" role="status">
            {notice.text}
          </p>
        {/if}
      </div>
    </div>
  {:else}
    {#if ticketsLoading}
      <p class="text-xs text-sand-500">Загружаем сообщения…</p>
    {:else if ticketsError}
      <p class="rounded-lg border border-white/10 bg-coal-800/70 px-3 py-2 text-xs text-sand-300">
        {ticketsError}
      </p>
    {:else if tickets.length === 0}
      <p class="text-xs text-sand-500">Сообщений пока нет — напишите на вкладке «Написать».</p>
    {:else}
      <div class="mb-2 flex justify-end">
        <button
          type="button"
          class="text-xs text-sand-500 underline hover:text-sand-300"
          onclick={() => void loadMine()}
        >
          Обновить
        </button>
      </div>
      <ul class="thin-scroll flex max-h-80 flex-col gap-2 overflow-y-auto pr-1">
        {#each tickets as t (t.id)}
          <li class="rounded-xl border border-white/10 bg-coal-800/60 p-3">
            <div class="flex items-center justify-between gap-2 text-[11px] text-sand-500">
              <span class="font-semibold text-sand-300">{kindLabel(t.kind)}</span>
              <span>{fmtDate(t.created)}</span>
            </div>
            <p class="mt-1 whitespace-pre-wrap text-xs leading-relaxed text-sand-100">
              {ticketBody(t.text)}
            </p>
            {#if t.reply}
              <p class="mt-2 rounded-lg border border-ember-400/30 bg-ember-500/10 px-2.5 py-1.5 text-xs leading-relaxed text-ember-200">
                <span class="font-bold">Администрация:</span> {t.reply}
              </p>
            {:else if t.done}
              <p class="mt-2 text-[11px] text-sand-500">Сообщение обработано.</p>
            {:else}
              <p class="mt-2 text-[11px] text-sand-500">Ожидает ответа…</p>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>