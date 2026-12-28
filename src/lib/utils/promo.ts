// Ввод промокода: в Tauri — Rust-команда redeem_promo (читает promocodes.yaml
// из папки данных и хранит список использованных кодов), в браузерном
// предпросмотре — разбор встроенной копии YAML через пакет yaml + localStorage.

import { invoke, isTauri } from "@tauri-apps/api/core";
import { parse } from "yaml";
import promocodesRaw from "../../../src-tauri/resources/promocodes.yaml?raw";
import { isPromoCaseId, type PromoRedeemInfo } from "#lib/data/promo-cases.ts";
import { errorText } from "./platform";

export type PromoResult = { ok: true; redeem: PromoRedeemInfo } | { ok: false; error: string };

interface YamlCase {
  name?: string;
  tier?: number;
}
interface YamlPromo {
  code?: string;
  case?: string;
  description?: string;
}
interface YamlPromoFile {
  cases?: Record<string, YamlCase>;
  promocodes?: YamlPromo[];
}

const USED_KEY = "fenixcraft.promo.used";

function readUsed(): string[] {
  try {
    const raw = localStorage.getItem(USED_KEY);
    const parsed: unknown = raw ? JSON.parse(raw) : [];
    return Array.isArray(parsed) ? parsed.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

function writeUsed(list: string[]): void {
  try {
    localStorage.setItem(USED_KEY, JSON.stringify(list));
  } catch {
    // localStorage может быть недоступен — код всё равно сработает в рамках сессии
  }
}

function resolveBrowserPromo(code: string): PromoResult {
  const trimmed = code.trim();
  if (!trimmed) return { ok: false, error: "Введите промокод" };
  let file: YamlPromoFile;
  try {
    file = (parse(promocodesRaw) ?? {}) as YamlPromoFile;
  } catch (err) {
    return { ok: false, error: `Ошибка в promocodes.yaml: ${errorText(err, "не удалось разобрать YAML")}` };
  }
  const entries = Array.isArray(file.promocodes) ? file.promocodes : [];
  const found = entries.find((entry) => typeof entry.code === "string" && entry.code.trim().toLowerCase() === trimmed.toLowerCase());
  if (!found) return { ok: false, error: "Промокод не найден" };
  const canonical = (found.code ?? trimmed).trim().toUpperCase();
  const caseIdRaw = (found.case ?? "").trim().toLowerCase();
  if (!isPromoCaseId(caseIdRaw)) {
    return { ok: false, error: `Для промокода не указан кейс «${caseIdRaw}» в promocodes.yaml` };
  }
  const caseInfo: YamlCase | undefined = file.cases?.[caseIdRaw];
  const used = readUsed();
  if (used.some((c) => c.toUpperCase() === canonical)) {
    return { ok: false, error: "Этот промокод уже использован" };
  }
  used.push(canonical);
  writeUsed(used);
  return {
    ok: true,
    redeem: {
      code: canonical,
      caseId: caseIdRaw,
      caseName: caseInfo?.name?.trim() || caseIdRaw,
      tier: typeof caseInfo?.tier === "number" ? caseInfo.tier : 1,
      description: (found.description ?? "").trim(),
    },
  };
}

/** Проверить и погасить промокод. */
export async function redeemPromo(rawCode: string): Promise<PromoResult> {
  const code = rawCode.trim();
  if (!code) return { ok: false, error: "Введите промокод" };
  if (!isTauri()) return resolveBrowserPromo(code);
  try {
    const redeem = await invoke<PromoRedeemInfo>("redeem_promo", { code });
    if (!isPromoCaseId(redeem.caseId)) {
      return { ok: false, error: `Неизвестный уровень кейса «${redeem.caseId}» в promocodes.yaml` };
    }
    return { ok: true, redeem };
  } catch (err) {
    return { ok: false, error: errorText(err, "Не удалось проверить промокод") };
  }
}
