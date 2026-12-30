// Локальные каталоги для разделов UI (сборки, кланы, ивент, магазин профиля).
// Позже сборки/кланы/ивенты придут из API fenixcraft.ru (net::api), а пока это
// демо-данные, чтобы все экраны были живыми и проверяемыми.

export interface CommunityBuild {
  id: string;
  name: string;
  letter: string;
  author: string;
  minecraft: string;
  loader: string;
  modsCount: number;
  updated: string;
  rating: number;
  reviews: number;
  downloads: string;
  description: string;
  tags: string[];
  mods: string[];
}

// Официальные сборки FenixCraft (NeoForge + Iris). Скриншот-пачка: оставить только две.
export const COMMUNITY_BUILDS: CommunityBuild[] = [
  {
    id: "fenix-1.21.1",
    name: "FenixCraft 1.21.1",
    letter: "F",
    author: "FenixCraft",
    minecraft: "1.21.1",
    loader: "NeoForge + Iris",
    modsCount: 68,
    updated: "28.12.2026",
    rating: 5.0,
    reviews: 24,
    downloads: "3.4K",
    description:
      "Официальная сборка сервера FenixCraft: технологии Create, магия, приключения и оптимизация. Рекомендуется для игры на play.fenixcraft.ru.",
    tags: ["Выживание", "Технологии", "Приключения"],
    mods: [
      "Create",
      "JEI",
      "Jade",
      "Xaero's Minimap",
      "Xaero's World Map",
      "Farmer's Delight",
      "Simple Voice Chat",
      "Supplementaries",
      "Sophisticated Backpacks",
      "Iron's Spells 'n Spellbooks",
      "Waystones",
      "Embeddium",
      "Oculus",
      "FerriteCore",
      "ModernFix",
      "Architectury API",
    ],
  },
  {
    id: "fenix-26.2",
    name: "FenixCraft 26.2",
    letter: "F",
    author: "FenixCraft",
    minecraft: "26.2",
    loader: "NeoForge + Iris",
    modsCount: 68,
    updated: "28.12.2026",
    rating: 5.0,
    reviews: 12,
    downloads: "1.8K",
    description:
      "Официальная сборка FenixCraft для Minecraft 26.2: тот же набор модов и шейдеров, актуальная версия игры. Сервер: play2.fenixcraft.ru.",
    tags: ["Выживание", "Технологии", "Приключения"],
    mods: [
      "Create",
      "JEI",
      "Jade",
      "Xaero's Minimap",
      "Xaero's World Map",
      "Farmer's Delight",
      "Simple Voice Chat",
      "Supplementaries",
      "Sophisticated Backpacks",
      "Iron's Spells 'n Spellbooks",
      "Waystones",
      "Embeddium",
      "Oculus",
      "FerriteCore",
      "ModernFix",
      "Architectury API",
    ],
  },
];

export interface Clan {
  id: string;
  name: string;
  badge: string;
  leader: string;
  /** Ник создателя клана: id клана крепится за создателем, удалять может только он (или админ). */
  createdBy?: string;
  rank: string;
  members: number;
  maxMembers: number;
  wins: number;
  points: number;
}

// Демо-кланы убраны по скриншот-пачке: список «Все кланы» начинается пустым,
// кланы создаются игроком за монеты (createdClans в profile store).
export const CLANS: Clan[] = [];

export interface ClanReward {
  id: string;
  title: string;
  kind: string;
  requirement: string;
  style: string;
}

export const CLAN_REWARDS: ClanReward[] = [
  { id: "r1", title: "Клан: дерево", kind: "Значок", requirement: "Ранг «Дерево II»", style: "radial-gradient(circle at 35% 30%, #8a6a45, #3d2c1c 70%)" },
  { id: "r2", title: "Крепость: дерево", kind: "Фон профиля", requirement: "Ранг «Дерево III»", style: "linear-gradient(135deg, #4a3b2a, #1f1a12 55%, #7a5a34)" },
  { id: "r3", title: "Клановая: дерево", kind: "Рамка", requirement: "Ранг «Дерево V»", style: "linear-gradient(135deg, #6b5433, #2a2118)" },
  { id: "r4", title: "Клан: камень", kind: "Значок", requirement: "Ранг «Камень II»", style: "radial-gradient(circle at 35% 30%, #9aa0a8, #3a3f46 70%)" },
  { id: "r5", title: "Крепость: камень", kind: "Фон профиля", requirement: "Ранг «Камень III»", style: "linear-gradient(135deg, #5b6470, #1e2329 55%, #8b949e)" },
  { id: "r6", title: "Клановая: камень", kind: "Рамка", requirement: "Ранг «Камень V»", style: "linear-gradient(135deg, #7d848d, #30353b)" },
  { id: "r7", title: "Клан: железо", kind: "Значок", requirement: "Ранг «Железо II»", style: "radial-gradient(circle at 35% 30%, #dfe5ea, #6b7480 70%)" },
  { id: "r8", title: "Крепость: железо", kind: "Фон профиля", requirement: "Ранг «Железо III»", style: "linear-gradient(135deg, #7b8794, #272d35 55%, #c2ccd6)" },
  { id: "r9", title: "Клановая: железо", kind: "Рамка", requirement: "Ранг «Железо V»", style: "linear-gradient(135deg, #cfd8e0, #5e6873)" },
];

export interface EventWork {
  id: string;
  author: string;
  photos: number;
  style: string;
}

export const EVENT_WORKS: EventWork[] = [
  { id: "w1", author: "fftoper", photos: 3, style: "linear-gradient(135deg,#ff8a1e,#7c2d12 45%,#1e3a8a)" },
  { id: "w2", author: "SnowKeeper", photos: 2, style: "linear-gradient(135deg,#f5f0ea,#b91c1c 60%,#3f3f46)" },
  { id: "w3", author: "ssolaqi", photos: 1, style: "linear-gradient(135deg,#0f172a,#7c2d12 50%,#f59e0b)" },
  { id: "w4", author: "BAKA_CHAN", photos: 4, style: "linear-gradient(135deg,#e2e8f0,#94a3b8 55%,#d97706)" },
  { id: "w5", author: "Artmik_291110", photos: 2, style: "linear-gradient(135deg,#1e293b,#9a3412 60%,#fbbf24)" },
  { id: "w6", author: "lollol67", photos: 5, style: "linear-gradient(135deg,#f8fafc,#b91c1c 50%,#1f2937)" },
  { id: "w7", author: "ProstoChel1", photos: 3, style: "linear-gradient(135deg,#78350f,#f97316 55%,#fde68a)" },
  { id: "w8", author: "Dan4ik_02", photos: 1, style: "linear-gradient(135deg,#e0f2fe,#7dd3fc 55%,#14532d)" },
  { id: "w9", author: "VOIdTraP", photos: 2, style: "linear-gradient(135deg,#020617,#b91c1c 65%,#e2e8f0)" },
];

// --- Магазин профиля (монеты) ---

export interface ShopItem {
  id: string;
  name: string;
  price: number;
  /** CSS-фон для превью (рамка/фон); используется, когда нет картинки. */
  style: string;
  /** Путь к картинке (аватарка/фон профиля) в static/img. */
  image?: string;
}

// Аватарки профиля: пиксель-портреты из assets/avatar (лежат в static/img/avatars).
export const AVATARS: ShopItem[] = [
  { id: "avatar-1", name: "Исследователь", price: 0, style: "linear-gradient(135deg,#f59e0b,#b45309)", image: "/img/avatars/1.webp" },
  { id: "avatar-2", name: "Фермерка", price: 1500, style: "linear-gradient(135deg,#14b8a6,#0f766e)", image: "/img/avatars/2.webp" },
  { id: "avatar-3", name: "Рыцарь", price: 1500, style: "linear-gradient(135deg,#3b82f6,#1e3a8a)", image: "/img/avatars/3.webp" },
  { id: "avatar-4", name: "Робот", price: 1500, style: "linear-gradient(135deg,#8b5cf6,#4c1d95)", image: "/img/avatars/4.webp" },
  { id: "avatar-5", name: "Кот", price: 1500, style: "linear-gradient(135deg,#be123c,#881337)", image: "/img/avatars/5.webp" },
  { id: "avatar-6", name: "Волк", price: 1500, style: "linear-gradient(135deg,#65a30d,#3f6212)", image: "/img/avatars/6.webp" },
  { id: "avatar-7", name: "Ледяной куб", price: 1500, style: "linear-gradient(135deg,#38bdf8,#1e40af)", image: "/img/avatars/7.webp" },
  { id: "avatar-8", name: "Призрак", price: 1500, style: "linear-gradient(135deg,#a78bfa,#6d28d9)", image: "/img/avatars/8.webp" },
  { id: "avatar-9", name: "Волшебник", price: 1500, style: "linear-gradient(135deg,#6366f1,#312e81)", image: "/img/avatars/9.webp" },
  { id: "avatar-10", name: "Лягушка", price: 1500, style: "linear-gradient(135deg,#84cc16,#ea580c)", image: "/img/avatars/10.webp" },
];

// Рамки аватара: пиксель-рамки из assets/ramka (лежат в static/img/frames).
export const FRAMES: ShopItem[] = [
  { id: "frame-basic", name: "Аквамарин", price: 0, style: "linear-gradient(135deg,#7dd3fc,#0369a1)", image: "/img/frames/1.webp" },
  { id: "frame-2", name: "Флора", price: 1500, style: "linear-gradient(135deg,#65a30d,#365314)", image: "/img/frames/2.webp" },
  { id: "frame-3", name: "Ангел", price: 1500, style: "linear-gradient(135deg,#fbbf24,#92400e)", image: "/img/frames/3.webp" },
  { id: "frame-4", name: "Механизм", price: 1500, style: "linear-gradient(135deg,#b45309,#7f1d1d)", image: "/img/frames/4.webp" },
  { id: "frame-5", name: "Аметист", price: 1500, style: "linear-gradient(135deg,#a855f7,#581c87)", image: "/img/frames/5.webp" },
  { id: "frame-6", name: "Череп", price: 1500, style: "linear-gradient(135deg,#e7e5e4,#44403c)", image: "/img/frames/6.webp" },
  { id: "frame-7", name: "Магма", price: 1500, style: "linear-gradient(135deg,#f97316,#7c2d12)", image: "/img/frames/7.webp" },
  { id: "frame-8", name: "Посейдон", price: 1500, style: "linear-gradient(135deg,#14b8a6,#164e63)", image: "/img/frames/8.webp" },
  { id: "frame-9", name: "Лес", price: 1500, style: "linear-gradient(135deg,#84cc16,#365314)", image: "/img/frames/9.webp" },
  { id: "frame-10", name: "Космос", price: 1500, style: "linear-gradient(135deg,#8b5cf6,#312e81)", image: "/img/frames/10.webp" },
];

// Значки профиля: пиксель-иконки, вырезанные из спрайт-листов assets/ikon
// (static/img/icons, по одному файлу на значок). Надеть можно до трёх.
export const ICONS: ShopItem[] = [
  { id: "icon-1", name: "Алмазный меч", price: 1000, style: "linear-gradient(135deg,#67e8f9,#0e7490)", image: "/img/icons/b11.webp" },
  { id: "icon-2", name: "Кирка", price: 1000, style: "linear-gradient(135deg,#a5f3fc,#155e75)", image: "/img/icons/b12.webp" },
  { id: "icon-3", name: "Сердце", price: 1000, style: "linear-gradient(135deg,#f87171,#991b1b)", image: "/img/icons/b13.webp" },
  { id: "icon-4", name: "Звезда", price: 1000, style: "linear-gradient(135deg,#fde047,#a16207)", image: "/img/icons/b14.webp" },
  { id: "icon-5", name: "Корона", price: 1000, style: "linear-gradient(135deg,#fbbf24,#b45309)", image: "/img/icons/b15.webp" },
  { id: "icon-6", name: "Изумруд", price: 1000, style: "linear-gradient(135deg,#4ade80,#166534)", image: "/img/icons/b16.webp" },
  { id: "icon-7", name: "Рогатый череп", price: 1000, style: "linear-gradient(135deg,#e7e5e4,#57534e)", image: "/img/icons/b17.webp" },
  { id: "icon-8", name: "Зелье", price: 1000, style: "linear-gradient(135deg,#c084fc,#6b21a8)", image: "/img/icons/b18.webp" },
  { id: "icon-9", name: "Монета", price: 1000, style: "linear-gradient(135deg,#fcd34d,#b45309)", image: "/img/icons/b19.webp" },
  { id: "icon-10", name: "Костёр", price: 1000, style: "linear-gradient(135deg,#fb923c,#7c2d12)", image: "/img/icons/b110.webp" },
  { id: "icon-11", name: "Скрещённые мечи", price: 1000, style: "linear-gradient(135deg,#7dd3fc,#1d4ed8)", image: "/img/icons/b21.webp" },
  { id: "icon-12", name: "Железная кирка", price: 1000, style: "linear-gradient(135deg,#cbd5e1,#475569)", image: "/img/icons/b22.webp" },
  { id: "icon-13", name: "Утренняя звезда", price: 1000, style: "linear-gradient(135deg,#fde047,#ca8a04)", image: "/img/icons/b23.webp" },
  { id: "icon-14", name: "Алмаз", price: 1000, style: "linear-gradient(135deg,#67e8f9,#0e7490)", image: "/img/icons/b24.webp" },
  { id: "icon-15", name: "Череп", price: 1000, style: "linear-gradient(135deg,#f5f5f4,#57534e)", image: "/img/icons/b25.webp" },
  { id: "icon-16", name: "Золотая корона", price: 1000, style: "linear-gradient(135deg,#fbbf24,#92400e)", image: "/img/icons/b26.webp" },
  { id: "icon-17", name: "Молния", price: 1000, style: "linear-gradient(135deg,#facc15,#a16207)", image: "/img/icons/b27.webp" },
  { id: "icon-18", name: "Клевер", price: 1000, style: "linear-gradient(135deg,#4ade80,#166534)", image: "/img/icons/b28.webp" },
  { id: "icon-19", name: "Крыло", price: 1000, style: "linear-gradient(135deg,#e2e8f0,#64748b)", image: "/img/icons/b29.webp" },
  { id: "icon-20", name: "Огонь", price: 1000, style: "linear-gradient(135deg,#fb923c,#991b1b)", image: "/img/icons/b210.webp" },
];

// Фоны профиля: пиксель-арт пейзажи из assets/fon (лежат в static/img/backgrounds).
export const BACKGROUNDS: ShopItem[] = [
  { id: "bg-fields", name: "Луга", price: 0, style: "linear-gradient(160deg,#0ea5e9 0%,#84cc16 45%,#f59e0b 100%)", image: "/img/backgrounds/1.webp" },
  { id: "bg-mine", name: "Шахта", price: 2500, style: "linear-gradient(160deg,#1e293b,#155e75 55%,#67e8f9)", image: "/img/backgrounds/2.webp" },
  { id: "bg-nether", name: "Незер", price: 2500, style: "linear-gradient(160deg,#1c1917,#b91c1c 55%,#f59e0b)", image: "/img/backgrounds/3.webp" },
  { id: "bg-end", name: "Край", price: 2500, style: "linear-gradient(160deg,#0f0524,#4c1d95 55%,#d8b4fe)", image: "/img/backgrounds/4.webp" },
  { id: "bg-snow", name: "Снегогорье", price: 2500, style: "linear-gradient(160deg,#e0f2fe,#7dd3fc 50%,#a7f3d0)", image: "/img/backgrounds/5.webp" },
  { id: "bg-reef", name: "Коралловый риф", price: 2500, style: "linear-gradient(160deg,#082f49,#0e7490 50%,#f472b6)", image: "/img/backgrounds/6.webp" },
  { id: "bg-castle", name: "Замок", price: 2500, style: "linear-gradient(160deg,#fde68a,#fb923c 50%,#7dd3fc)", image: "/img/backgrounds/7.webp" },
  { id: "bg-crystal", name: "Кристальная пещера", price: 2500, style: "linear-gradient(160deg,#1e1b4b,#7c3aed 50%,#22d3ee)", image: "/img/backgrounds/8.webp" },
  { id: "bg-mushroom", name: "Грибной лес", price: 2500, style: "linear-gradient(160deg,#14532d,#b91c1c 55%,#f59e0b)", image: "/img/backgrounds/9.webp" },
  { id: "bg-desert", name: "Пустыня", price: 2500, style: "linear-gradient(160deg,#7c2d12,#f59e0b 55%,#fde68a)", image: "/img/backgrounds/10.webp" },
];

export const NICK_GRADIENTS: ShopItem[] = [
  { id: "nick-sunset", name: "Закат", price: 2000, style: "linear-gradient(90deg,#fbbf24,#fb7185)" },
  { id: "nick-ocean", name: "Океан", price: 2000, style: "linear-gradient(90deg,#38bdf8,#6366f1)" },
  { id: "nick-acid", name: "Кислота", price: 2000, style: "linear-gradient(90deg,#bef264,#34d399)" },
  { id: "nick-royal", name: "Королевский", price: 2000, style: "linear-gradient(90deg,#fde68a,#f59e0b)" },
];

// --- Кейсы профиля ---

export interface CaseDef {
  id: string;
  name: string;
  price: number;
  rewardKind: "frame" | "background" | "gradient";
  /** id наград из FRAMES / BACKGROUNDS / NICK_GRADIENTS. */
  pool: string[];
  /** CSS-фон превью кейса. */
  style: string;
  description: string;
}

export const CASES: CaseDef[] = [
  {
    id: "case-phoenix",
    name: "Кейс Феникса",
    price: 500,
    rewardKind: "frame",
    pool: FRAMES.filter((f) => f.price > 0).map((f) => f.id),
    style: "linear-gradient(135deg,#ff8a1e,#b91c1c 55%,#ffd166)",
    description: "Случайная рамка аватара из коллекции Феникса.",
  },
  {
    id: "case-sky",
    name: "Небесный кейс",
    price: 400,
    rewardKind: "background",
    pool: BACKGROUNDS.filter((b) => b.price > 0).map((b) => b.id),
    style: "linear-gradient(135deg,#0f172a,#0e7490 45%,#a7f3d0)",
    description: "Случайный фон профиля: шахта, Незер, Край, риф или замок.",
  },
  {
    id: "case-nick",
    name: "Кейс ника",
    price: 350,
    rewardKind: "gradient",
    pool: NICK_GRADIENTS.map((g) => g.id),
    style: "linear-gradient(135deg,#f472b6,#7c3aed 50%,#22d3ee)",
    description: "Случайный градиент для ника в профиле и чате.",
  },
];

export function findShopItem(
  kind: "frame" | "background" | "gradient",
  id: string,
): ShopItem | undefined {
  const list = kind === "frame" ? FRAMES : kind === "background" ? BACKGROUNDS : NICK_GRADIENTS;
  return list.find((item) => item.id === id);
}
