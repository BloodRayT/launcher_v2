// Журнал лаунчера: кольцевой буфер событий приложения (запуск, мониторинг,
// аккаунт, настройки, ошибки). Отображается на вкладке «Журнал», копируется
// в буфер и сохраняется в файл.

export type JournalLevel = "info" | "warn" | "error";

export interface JournalEntry {
  id: number;
  time: string;
  level: JournalLevel;
  source: string;
  message: string;
}

const MAX_ENTRIES = 800;

export const journal = $state({
  entries: [] as JournalEntry[],
});

let nextId = 1;

function formatTime(date = new Date()): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

export function journalLog(level: JournalLevel, source: string, message: string): void {
  journal.entries.push({ id: nextId++, time: formatTime(), level, source, message });
  if (journal.entries.length > MAX_ENTRIES) {
    journal.entries.splice(0, journal.entries.length - MAX_ENTRIES);
  }
}

export const journalInfo = (source: string, message: string) => journalLog("info", source, message);
export const journalWarn = (source: string, message: string) => journalLog("warn", source, message);
export const journalError = (source: string, message: string) => journalLog("error", source, message);

const LEVEL_LABEL: Record<JournalLevel, string> = {
  info: "Информация",
  warn: "Предупреждение",
  error: "Ошибка",
};

export function journalLine(entry: JournalEntry): string {
  return `${entry.time} ${LEVEL_LABEL[entry.level]} (${entry.source}): ${entry.message}`;
}

export function journalText(): string {
  return journal.entries.map(journalLine).join("\n");
}

export function clearJournal(): void {
  journal.entries = [];
}
