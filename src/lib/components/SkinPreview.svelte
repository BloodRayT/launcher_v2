<script lang="ts">
  // Превью скина: палитра из каталога (SVG-Стив/Алекс и др.) или PNG-текстура
  // 64×64 / 64×32 (свой файл, скин с Ely.by) на canvas в пиксельном масштабе.
  import type { SkinPalette } from "#lib/data/cosmetics.ts";

  let {
    variant = "steve",
    palette,
    texture = null,
  }: { variant?: "steve" | "alex"; palette?: SkinPalette; texture?: string | null } = $props();

  const palettes: Record<"steve" | "alex", SkinPalette> = {
    steve: {
      hair: "#3b2a1a",
      skin: "#c6906a",
      shirt: "#0e9aa7",
      pants: "#3b4ba8",
      shoes: "#4b5563",
    },
    alex: {
      hair: "#c26a1b",
      skin: "#f1c6a8",
      shirt: "#4f8f3a",
      pants: "#7a5230",
      shoes: "#5b4334",
    },
  };

  const paletteValue = $derived(palette ?? palettes[variant]);

  let canvas: HTMLCanvasElement | undefined = $state();

  /** Нарисовать переднюю часть скина Minecraft из текстуры 64×64 или 64×32. */
  function drawSkin(ctx: CanvasRenderingContext2D, img: HTMLImageElement): void {
    const w = img.naturalWidth;
    const h = img.naturalHeight;
    if (w < 64 || h < 32) return;
    const modern = h >= 64;
    const unit = 10;
    ctx.imageSmoothingEnabled = false;
    ctx.clearRect(0, 0, 16 * unit, 32 * unit);
    const part = (sx: number, sy: number, sw: number, sh: number, dx: number, dy: number) => {
      if (sx + sw > w || sy + sh > h) return;
      ctx.drawImage(img, sx, sy, sw, sh, dx * unit, dy * unit, sw * unit, sh * unit);
    };

    // Правая рука и нога
    part(44, 20, 4, 12, 0, 8);
    part(4, 20, 4, 12, 4, 20);

    // Левая рука и нога: в новых скинах свои области, в старых 64×32 — зеркало правых
    if (modern) {
      part(36, 52, 4, 12, 12, 8);
      part(20, 52, 4, 12, 8, 20);
    } else {
      ctx.save();
      ctx.translate(16 * unit, 0);
      ctx.scale(-1, 1);
      part(44, 20, 4, 12, 0, 8);
      part(4, 20, 4, 12, 4, 20);
      ctx.restore();
    }

    // Туловище и голова
    part(20, 20, 8, 12, 4, 8);
    part(8, 8, 8, 8, 4, 0);

    // Второй слой (шапка, куртка, рукава, штаны) — поверх базового
    if (modern) {
      part(20, 36, 8, 12, 4, 8);
      part(44, 36, 4, 12, 0, 8);
      part(52, 52, 4, 12, 12, 8);
      part(4, 36, 4, 12, 4, 20);
      part(4, 52, 4, 12, 8, 20);
      part(40, 8, 8, 8, 4, 0);
    }
  }

  $effect(() => {
    const tex = texture;
    const el = canvas;
    if (!tex || !el) return;
    const ctx = el.getContext("2d");
    if (!ctx) return;
    const img = new Image();
    img.onload = () => drawSkin(ctx, img);
    img.onerror = () => ctx.clearRect(0, 0, el.width, el.height);
    img.src = tex;
    return () => {
      img.onload = null;
      img.onerror = null;
    };
  });
</script>

{#if texture}
  <div class="h-full w-full" role="img" aria-label="Превью скина">
    <canvas bind:this={canvas} width="160" height="320" class="h-full w-full [image-rendering:pixelated]"></canvas>
  </div>
{:else}
  <svg
    viewBox="0 0 16 32"
    class="h-full w-full"
    shape-rendering="crispEdges"
    role="img"
    aria-label={variant === "steve" ? "Скин Стив" : "Скин Алекс"}
  >
    <!-- Голова -->
    <rect x="4" y="0" width="8" height="8" fill={paletteValue.skin} />
    <rect x="4" y="0" width="8" height="2.5" fill={paletteValue.hair} />
    <rect x="4" y="2.5" width="1" height="2.5" fill={paletteValue.hair} />
    <rect x="11" y="2.5" width="1" height="2.5" fill={paletteValue.hair} />
    <rect x="5.6" y="4" width="1.3" height="1.1" fill="#1f2937" />
    <rect x="9.1" y="4" width="1.3" height="1.1" fill="#1f2937" />
    <rect x="7.1" y="5.6" width="1.8" height="1.2" fill={paletteValue.skin} />
    <!-- Туловище -->
    <rect x="4" y="8" width="8" height="12" fill={paletteValue.shirt} />
    <!-- Руки -->
    <rect x="1" y="8" width="3" height="12" fill={paletteValue.shirt} />
    <rect x="12" y="8" width="3" height="12" fill={paletteValue.shirt} />
    <rect x="1" y="16" width="3" height="4" fill={paletteValue.skin} />
    <rect x="12" y="16" width="3" height="4" fill={paletteValue.skin} />
    <!-- Ноги -->
    <rect x="4" y="20" width="4" height="10" fill={paletteValue.pants} />
    <rect x="8" y="20" width="4" height="10" fill={paletteValue.pants} />
    <rect x="4" y="28" width="4" height="2.5" fill={paletteValue.shoes} />
    <rect x="8" y="28" width="4" height="2.5" fill={paletteValue.shoes} />
  </svg>
{/if}
