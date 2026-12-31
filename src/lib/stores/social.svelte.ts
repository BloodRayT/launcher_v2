// Социалка FenixCraft: друзья, блокировка, кланы с тегами-префиксами, общий
// и клановый чат. Данные приходят с бэкенда fenixcraft.ru (Rust-команды
// core::social); идентичность та же, что у экономики: JWT Ely.by или пиратский
// ник (X-Offline-Nick) проставляется на стороне Rust автоматически.
// Если сервер недоступен — available=false, UI показывает заметку.

import { invoke } from "@tauri-apps/api/core";
import { journalInfo, journalWarn } from "./journal.svelte.ts";
import { bumpTask } from "./profile.svelte.ts";

/** Друг. */
export interface SocialFriend {
  elyId: string;
  username: string;
  addedAt?: number;
  lastSeen?: number;
}

/** Заявка в друзья (входящая или исходящая). */
export interface SocialRequest {
  elyId: string;
  username?: string;
  created?: number;
}

/** Заблокированный игрок. */
export interface SocialBlocked {
  elyId: string;
  username: string;
  created?: number;
}

/** Клан из публичного списка. */
export interface ClanRow {
  id: number;
  name: string;
  tag: string;
  leaderId: string;
  members: number;
  /** Текущий пользователь состоит в этом клане. */
  joined: boolean;
}

/** Участник клана. */
export interface ClanMember {
  elyId: string;
  username: string;
  /** 0 — боец, 1 — куратор. */
  rank: number;
  isLeader: boolean;
  joined?: number;
  lastSeen?: number;
}

/** Входящее приглашение в клан. */
export interface ClanInvite {
  elyId: string;
  clanName: string;
  clanTag: string;
  created?: number;
}

/** Мой клан. */
export interface MyClan {
  id: number;
  name: string;
  tag: string;
  leaderId: string;
  members: number;
  created?: number;
  /** Мой ранг: 0 — боец, 1 — куратор. */
  rank: number;
  isLeader: boolean;
}

/** Сообщение чата. */
export interface ChatMessage {
  id: number;
  me: boolean;
  username: string;
  /** Тег клана (префикс); пустой, если клана нет. */
  tag: string;
  text: string;
  /** Unix-секунды. */
  created: number;
}

export type ChatRoom = "all" | "clan";

export interface SocialState {
  loaded: boolean;
  available: boolean;
  error: string;
  busy: boolean;
  friends: SocialFriend[];
  incoming: SocialRequest[];
  outgoing: SocialRequest[];
  blocked: SocialBlocked[];
  clans: ClanRow[];
  myClan: MyClan | null;
  members: ClanMember[];
  invites: ClanInvite[];
  /** Открытая комната чата. */
  chatRoom: ChatRoom;
  messages: ChatMessage[];
  /** id последнего полученного сообщения (поллинг с after=<id>). */
  lastChatId: number;
}

export const social = $state<SocialState>({
  loaded: false,
  available: false,
  error: "",
  busy: false,
  friends: [],
  incoming: [],
  outgoing: [],
  blocked: [],
  clans: [],
  myClan: null,
  members: [],
  invites: [],
  chatRoom: "all",
  messages: [],
  lastChatId: 0,
});

/** Результат действия: null — успех, иначе текст ошибки для пользователя. */
type ActionResult = string | null;

interface RawResult {
  available?: boolean;
  success?: boolean;
  error?: string;
}

/** null — ошибки нет, иначе текст ошибки для пользователя. */
function applyError(result: RawResult | null): string | null {
  if (!result || result.available === false) {
    return result?.error || "Сервер социалки недоступен.";
  }
  if (result.success === false) {
    return result.error || "Сервер отклонил операцию.";
  }
  return null;
}

/** Загрузить друзей, кланы и мой клан. */
export async function loadSocial(): Promise<void> {
  if (social.busy) return;
  social.busy = true;
  try {
    const [friends, clans, mine] = await Promise.all([
      invoke<RawResult & {
        friends?: SocialFriend[];
        incoming?: SocialRequest[];
        outgoing?: SocialRequest[];
        blocked?: SocialBlocked[];
      }>("social_friends"),
      invoke<RawResult & { clans?: ClanRow[] }>("social_clans"),
      invoke<RawResult & { clan?: MyClan | null; members?: ClanMember[]; invites?: ClanInvite[] }>(
        "social_my_clan",
      ),
    ]);
    const error = applyError(friends) ?? applyError(clans) ?? applyError(mine);
    if (error) {
      social.available = false;
      social.error = error;
      social.loaded = true;
      return;
    }
    social.available = true;
    social.error = "";
    social.friends = friends.friends ?? [];
    social.incoming = friends.incoming ?? [];
    social.outgoing = friends.outgoing ?? [];
    social.blocked = friends.blocked ?? [];
    social.clans = clans.clans ?? [];
    social.myClan = mine.clan ?? null;
    social.members = mine.members ?? [];
    social.invites = mine.invites ?? [];
    social.loaded = true;
  } catch (err) {
    social.available = false;
    social.error = err instanceof Error ? err.message : String(err);
    social.loaded = true;
    journalWarn("social", `Социалка недоступна: ${social.error}`);
  } finally {
    social.busy = false;
  }
}

/** Вызвать команду; при успехе — перезагрузить данные. Возвращает ошибку или null. */
async function run(invokeName: string, args: Record<string, unknown> = {}): Promise<ActionResult> {
  try {
    const result = await invoke<RawResult>(invokeName, args);
    const error = applyError(result);
    if (error) return error;
    await loadSocial();
    return null;
  } catch (err) {
    return err instanceof Error ? err.message : String(err);
  }
}

// --- Друзья и блокировка ---

/** Отправить заявку в друзья по нику. */
export async function sendFriendRequest(name: string): Promise<ActionResult> {
  const err = await run("social_friend_request", { name });
  if (err) return err;
  bumpTask("friend");
  journalInfo("social", `Заявка в друзья отправлена: ${name}`);
  return null;
}

export async function acceptFriend(elyId: string): Promise<ActionResult> {
  const err = await run("social_friend_accept", { elyId });
  if (err) return err;
  journalInfo("social", "Заявка в друзья принята");
  return null;
}

export async function declineFriend(elyId: string): Promise<ActionResult> {
  return run("social_friend_decline", { elyId });
}

/** Удалить из друзей / отменить заявку (сервер стирает обе стороны). */
export async function removeFriend(elyId: string): Promise<ActionResult> {
  return run("social_friend_remove", { elyId });
}

/** Заблокировать игрока по нику (дружба стирается на сервере автоматически). */
export async function blockPlayer(name: string): Promise<ActionResult> {
  const err = await run("social_block_add", { name });
  if (err) return err;
  journalInfo("social", `Игрок заблокирован: ${name}`);
  return null;
}

export async function unblockPlayer(elyId: string): Promise<ActionResult> {
  return run("social_block_remove", { elyId });
}

// --- Кланы ---

export async function createClan(name: string, tag: string): Promise<ActionResult> {
  const err = await run("social_clan_create", { name, tag });
  if (err) return err;
  journalInfo("social", `Создан клан «${name}» [${tag}]`);
  return null;
}

export async function inviteToClan(name: string): Promise<ActionResult> {
  const err = await run("social_clan_invite", { name });
  if (err) return err;
  journalInfo("social", `Приглашение в клан отправлено: ${name}`);
  return null;
}

export async function acceptClanInvite(): Promise<ActionResult> {
  const err = await run("social_clan_accept");
  if (err) return err;
  journalInfo("social", "Приглашение в клан принято");
  return null;
}

export async function declineClanInvite(): Promise<ActionResult> {
  return run("social_clan_decline");
}

export async function leaveClan(): Promise<ActionResult> {
  const err = await run("social_clan_leave");
  if (err) return err;
  journalInfo("social", "Выход из клана");
  return null;
}

export async function kickFromClan(elyId: string): Promise<ActionResult> {
  return run("social_clan_kick", { elyId });
}

/** Выставить ранг: 0 — боец, 1 — куратор. */
export async function setClanRank(elyId: string, rank: number): Promise<ActionResult> {
  return run("social_clan_rank", { elyId, rank });
}

// --- Чат ---

/** Открыть комнату: очистить список и загрузить свежие сообщения. */
export async function loadChat(room: ChatRoom): Promise<void> {
  social.chatRoom = room;
  social.messages = [];
  social.lastChatId = 0;
  await pollChat();
}

/** Подтянуть сообщения новее lastChatId (поллинг чата). */
export async function pollChat(): Promise<void> {
  try {
    const result = await invoke<RawResult & { messages?: ChatMessage[] }>("social_chat_get", {
      room: social.chatRoom,
      after: social.lastChatId,
    });
    const error = applyError(result);
    if (error) {
      social.available = false;
      social.error = error;
      return;
    }
    social.available = true;
    social.error = "";
    const fresh = result.messages ?? [];
    if (fresh.length > 0) {
      social.messages = [...social.messages, ...fresh];
      social.lastChatId = fresh[fresh.length - 1].id;
    }
  } catch (err) {
    social.available = false;
    social.error = err instanceof Error ? err.message : String(err);
  }
}

/** Отправить сообщение в текущую комнату (антифлуд сервера: 1 в 2 секунды). */
export async function sendChat(text: string): Promise<ActionResult> {
  try {
    const result = await invoke<RawResult>("social_chat_post", { room: social.chatRoom, text });
    const error = applyError(result);
    if (error) return error;
    await pollChat();
    return null;
  } catch (err) {
    return err instanceof Error ? err.message : String(err);
  }
}