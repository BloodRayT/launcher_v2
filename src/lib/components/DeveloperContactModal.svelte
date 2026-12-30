<script lang="ts">
  // «Написать разработчику»: тикет в админ-панель (POST /api/launcher/feedback
  // через Rust-команду feedback_send). Все сообщения от одного launcher-id
  // собираются в один тикет, пока админ не закроет его; ответ администрации
  // приходит в лаунчер окном «Сообщение от администрации» (AdminReplyModal).
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { nav } from "#lib/stores/nav.svelte.ts";
  import { errorText } from "#lib/utils/platform.ts";

  const KINDS = [
    { id: "баг", label: "Баг/Проблема", placeholder: "Опишите проблему: что делали и что произошло?" },
    { id: "предложение", label: "Предложение", placeholder: "Что хотелось бы улучшить или добавить?" },
    { id: "вопрос", label: "Вопрос", placeholder: "О чём хотите спросить?" },
  ] as const;

  let kind = $state<(typeof KINDS)[number]["id"]>("баг");
  let text = $state("");
  let sending = $state(false);
  let notice = $state<{ ok: boolean; text: string } | null>(null);

  const placeholder = $derived(KINDS.find((k) => k.id === kind)?.placeholder ?? "");

  function close(): void {
    nav.devContactOpen = false;
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape" && !sending) close();
  }

  async function send(): Promise<void> {
    const body = text.trim();
    if (!body || sending) return;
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
        contact: "",
        withLog: false,
        history: [],
      });
      text = "";
      notice = { ok: true, text: "Сообщение отправлено. Ответ придёт окном в лаунчере." };
    } catch (err) {
      notice = { ok: false, text: errorText(err, "Не удалось отправить сообщение.") };
    } finally {
      sending = false;
    }
  }
</script>

<svelte:window onkeydown={onKeyDown} />

<div
  class="fixed inset-0 z-[90] flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
  role="presentation"
  onclick={(event) => {
    if (event.target === event.currentTarget && !sending) close();
  }}
>
  <div
    role="dialog"
    aria-modal="true"
    aria-labelledby="dev-contact-title"
    class="glass w-full max-w-md rounded-2xl p-6 shadow-2xl"
  >
    <h2 id="dev-contact-title" class="text-xl font-bold text-sand-50">Написать разработчику</h2>
    <p class="mt-1 text-xs leading-relaxed text-sand-500">
      Сообщение уйдёт в админ-панель FenixCraft. Ответ придёт окном в лаунчере.
    </p>

    <label for="dev-contact-kind" class="mt-4 mb-1.5 block text-xs font-semibold text-sand-300">
      Категория
    </label>
    <select
      id="dev-contact-kind"
      bind:value={kind}
      class="glass-input w-full rounded-xl px-4 py-2.5 text-sm text-sand-50"
    >
      {#each KINDS as k (k.id)}
        <option value={k.id}>{k.label}</option>
      {/each}
    </select>

    <label for="dev-contact-text" class="mt-3 mb-1.5 block text-xs font-semibold text-sand-300">
      Сообщение
    </label>
    <textarea
      id="dev-contact-text"
      bind:value={text}
      rows="5"
      spellcheck="false"
      placeholder={placeholder}
      class="glass-input w-full resize-y rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
    ></textarea>

    {#if notice}
      <p class="mt-2 text-xs font-semibold {notice.ok ? 'text-emerald-300' : 'text-red-300'}">
        {notice.text}
      </p>
    {/if}

    <div class="mt-4 flex items-center justify-end gap-2">
      <button
        type="button"
        onclick={close}
        class="rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-sand-300 hover:bg-coal-700 hover:text-sand-50"
      >
        Закрыть
      </button>
      <button
        type="button"
        onclick={send}
        disabled={sending || !text.trim()}
        class="ember-glow rounded-xl bg-gradient-to-b from-ember-400 to-ember-500 px-5 py-2.5 text-sm font-bold text-white transition hover:brightness-110 disabled:opacity-50"
      >
        Отправить
      </button>
    </div>
  </div>
</div>