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

export const COMMUNITY_BUILDS: CommunityBuild[] = [
  {
    id: "fenix-1.21.1",
    name: "FenixCraft 1.21.1",
    letter: "F",
    author: "FenixCraft",
    minecraft: "1.21.1",
    loader: "NeoForge",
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
    id: "fenix-classic-1.20.1",
    name: "FenixCraft Classic",
    letter: "C",
    author: "FenixCraft",
    minecraft: "1.20.1",
    loader: "Forge",
    modsCount: 42,
    updated: "20.12.2026",
    rating: 4.9,
    reviews: 11,
    downloads: "1.2K",
    description: "Старая ветка сборки с привычными модами и мирами сообщества.",
    tags: ["Выживание", "Классика"],
    mods: ["Create", "Mekanism", "Thermal Series", "JEI", "Jade", "Quark", "Alex's Mobs"],
  },
  {
    id: "vanilla-1.21.1",
    name: "Чистый Minecraft",
    letter: "Ч",
    author: "FenixCraft",
    minecraft: "1.21.1",
    loader: "Vanilla",
    modsCount: 0,
    updated: "28.12.2026",
    rating: 5.0,
    reviews: 7,
    downloads: "900",
    description: "Ванильный Minecraft без модов — для одиночных миров, тестов и игры с друзьями.",
    tags: ["Ванилла", "Одиночная"],
    mods: [],
  },
  {
    id: "fenix-industry",
    name: "Феникс: Индустрия",
    letter: "И",
    author: "GremlinCraft",
    minecraft: "1.21.1",
    loader: "NeoForge",
    modsCount: 54,
    updated: "26.12.2026",
    rating: 4.8,
    reviews: 6,
    downloads: "640",
    description: "Заводы, поезда и редстоун-инженерия: Create и дополнения к нему.",
    tags: ["Технологии", "Стройка"],
    mods: ["Create", "Create: Steam 'n' Rails", "Create Crafts & Additions", "JEI", "Jade", "Engineer's Decor"],
  },
  {
    id: "tavern-adventure",
    name: "Таверна и Приключения",
    letter: "Т",
    author: "KotGrim",
    minecraft: "1.21.1",
    loader: "NeoForge",
    modsCount: 33,
    updated: "24.12.2026",
    rating: 4.7,
    reviews: 4,
    downloads: "380",
    description: "РПГ-сборка с подземельями, боссами и кулинарией для игры с друзьями.",
    tags: ["Приключения", "РПГ", "Для друзей"],
    mods: ["Iron's Spells 'n Spellbooks", "When Dungeons Arise", "Farmer's Delight", "Waystones"],
  },
  {
    id: "sky-islands",
    name: "Небесные острова",
    letter: "Н",
    author: "SkyLynx",
    minecraft: "1.21.1",
    loader: "Fabric",
    modsCount: 21,
    updated: "22.12.2026",
    rating: 4.6,
    reviews: 5,
    downloads: "310",
    description: "Скайблок с квестами, автоматизацией и удобным стартом.",
    tags: ["Скайблок", "Квесты", "Оптимизация"],
    mods: ["Sodium", "Lithium", "Iris Shaders", "FTB Quests", "SkyBlock Enhanced"],
  },
];

export interface Clan {
  id: string;
  name: string;
  badge: string;
  leader: string;
  rank: string;
  members: number;
  maxMembers: number;
  wins: number;
  points: number;
}

export const CLANS: Clan[] = [
  { id: "ash", name: "Пепелище", badge: "П", leader: "Fenix_Ash", rank: "Железо III", members: 18, maxMembers: 100, wins: 3, points: 2450 },
  { id: "forge", name: "Кузница Севера", badge: "К", leader: "GrimKuznec", rank: "Камень I", members: 9, maxMembers: 100, wins: 1, points: 1180 },
  { id: "dawn", name: "Дозор Зари", badge: "Д", leader: "DawnWatch", rank: "Дерево IV", members: 7, maxMembers: 100, wins: 0, points: 540 },
  { id: "phoenix", name: "Клан Феникса", badge: "Ф", leader: "PyroFox", rank: "Дерево II", members: 4, maxMembers: 100, wins: 0, points: 260 },
];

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
  /** CSS-фон для превью (рамка/фон). */
  style: string;
}

export const FRAMES: ShopItem[] = [
  { id: "frame-basic", name: "Базовый", price: 0, style: "linear-gradient(135deg,#ffb066,#f4590a)" },
  { id: "frame-phoenix", name: "Феникс", price: 3000, style: "linear-gradient(135deg,#ff8a1e,#b91c1c 55%,#ffd166)" },
  { id: "frame-abyss", name: "Бездна", price: 3000, style: "linear-gradient(135deg,#6d28d9,#1e1b4b 55%,#c084fc)" },
  { id: "frame-aurora", name: "Аврора", price: 3000, style: "linear-gradient(135deg,#67e8f9,#2563eb 50%,#a7f3d0)" },
  { id: "frame-neon", name: "Неон", price: 3000, style: "linear-gradient(135deg,#f472b6,#7c3aed 50%,#22d3ee)" },
  { id: "frame-dragon", name: "Дракон", price: 3000, style: "linear-gradient(135deg,#065f46,#f59e0b 55%,#7c2d12)" },
  { id: "frame-angel", name: "Ангел", price: 3000, style: "linear-gradient(135deg,#fef3c7,#fbbf24 50%,#f5f0ea)" },
  { id: "frame-demon", name: "Демон", price: 3000, style: "linear-gradient(135deg,#7f1d1d,#f97316 50%,#111827)" },
];

export const BACKGROUNDS: ShopItem[] = [
  { id: "bg-fields", name: "Поля Феникса", price: 0, style: "linear-gradient(160deg,#0ea5e9 0%,#84cc16 45%,#f59e0b 100%)" },
  { id: "bg-aurora", name: "Северное сияние", price: 2500, style: "linear-gradient(160deg,#0f172a,#0e7490 45%,#a7f3d0)" },
  { id: "bg-volcano", name: "Вулкан", price: 2500, style: "linear-gradient(160deg,#1c1917,#b91c1c 55%,#f59e0b)" },
  { id: "bg-abyss", name: "Морская бездна", price: 2500, style: "linear-gradient(160deg,#082f49,#0e7490 50%,#312e81)" },
  { id: "bg-castle", name: "Небесный замок", price: 2500, style: "linear-gradient(160deg,#fde68a,#fb923c 50%,#7dd3fc)" },
  { id: "bg-neoncity", name: "Неоновый город", price: 2500, style: "linear-gradient(160deg,#111827,#7c3aed 45%,#22d3ee)" },
  { id: "bg-lanterns", name: "Город фонарей", price: 2500, style: "linear-gradient(160deg,#1e1b4b,#9a3412 55%,#fbbf24)" },
  { id: "bg-dragon", name: "Логово дракона", price: 2500, style: "linear-gradient(160deg,#1c1917,#7f1d1d 55%,#f59e0b)" },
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
    description: "Случайный фон профиля: сияние, вулкан, бездна или замок.",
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
