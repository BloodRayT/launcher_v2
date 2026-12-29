// Каталог скинов и плащей. В Tauri приходит из Rust-бэкенда (list_cosmetics:
// GET /skins/catalog с бекенда fenixcraft.ru, кэш app_data_dir/cosmetics.json
// или встроенный набор), в браузерном предпросмотре — этот же встроенный набор.
// Формат совпадает с core::cosmetics.

export interface SkinPalette {
  hair: string;
  skin: string;
  shirt: string;
  pants: string;
  shoes: string;
}

export interface SkinCatalogItem {
  id: string;
  name: string;
  /** Палитра для SVG-превью (встроенный набор). */
  palette?: SkinPalette;
  /** PNG-текстура 64×64/64×32 по URL (каталог бэкенда). */
  url?: string;
  /** Тонкие руки (модель Alex). */
  slim?: boolean;
}

export interface CloakCatalogItem {
  id: string;
  name: string;
  /** CSS-градиент для превью (встроенный набор). */
  style?: string;
  /** PNG плаща по URL (каталог бэкенда). */
  url?: string;
}

export interface CosmeticsCatalog {
  source: string;
  skins: SkinCatalogItem[];
  cloaks: CloakCatalogItem[];
}

const p = (hair: string, skin: string, shirt: string, pants: string, shoes: string): SkinPalette => ({
  hair,
  skin,
  shirt,
  pants,
  shoes,
});

export const BUNDLED_COSMETICS: CosmeticsCatalog = {
  source: "bundled",
  skins: [
    { id: "steve", name: "Стив", palette: p("#3b2a1a", "#c6906a", "#0e9aa7", "#3b4ba8", "#4b5563") },
    { id: "alex", name: "Алекс", palette: p("#c26a1b", "#f1c6a8", "#4f8f3a", "#7a5230", "#5b4334") },
    { id: "phoenix", name: "Феникс", palette: p("#7c2d12", "#e8a87c", "#f4590a", "#3b1d12", "#fbbf24") },
    { id: "frost", name: "Ледяной", palette: p("#cfe8ff", "#e6f1fb", "#3b82f6", "#1e3a8a", "#93c5fd") },
    { id: "shadow", name: "Тень", palette: p("#0f172a", "#8b7d8f", "#1f2937", "#111827", "#4b5563") },
    { id: "emerald", name: "Изумруд", palette: p("#3f2d1d", "#d8a27c", "#10b981", "#065f46", "#a7f3d0") },
    { id: "royal", name: "Королевский", palette: p("#fde68a", "#e9bfa1", "#7c3aed", "#312e81", "#fbbf24") },
    { id: "sunset", name: "Закат", palette: p("#b45309", "#f0b58f", "#fb7185", "#7c2d12", "#fde68a") },
  ],
  cloaks: [
    { id: "cloak-ember", name: "Плащ Феникса", style: "linear-gradient(135deg,#ff8a1e,#b91c1c 55%,#ffd166)" },
    { id: "cloak-night", name: "Ночное небо", style: "linear-gradient(135deg,#0f172a,#312e81 55%,#38bdf8)" },
    { id: "cloak-aurora", name: "Аврора", style: "linear-gradient(135deg,#0e7490,#34d399 50%,#a78bfa)" },
    { id: "cloak-forest", name: "Лесной", style: "linear-gradient(135deg,#14532d,#65a30d 55%,#fde68a)" },
    { id: "cloak-royal", name: "Королевский", style: "linear-gradient(135deg,#7c3aed,#f59e0b 55%,#fde68a)" },
    { id: "cloak-void", name: "Бездна", style: "linear-gradient(135deg,#1e1b4b,#6d28d9 55%,#c084fc)" },
  ],
};
