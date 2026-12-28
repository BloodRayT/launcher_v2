<script lang="ts">
  import { onMount } from "svelte";

  // Полноэкранный фон главного экрана:
  //  1) арт феникса с мягким параллаксом (смещение за курсором ±12px, сглаживание lerp 0.08);
  //  2) canvas-слой тёплых искр/угольков (60–120 частиц).
  // Анимация останавливается, когда окно не в фокусе или вкладка скрыта,
  // и отключается при prefers-reduced-motion.
  let bgEl: HTMLImageElement | undefined;
  let canvasEl: HTMLCanvasElement | undefined;

  onMount(() => {
    if (!bgEl || !canvasEl) return;
    const img: HTMLImageElement = bgEl;
    const canvas: HTMLCanvasElement = canvasEl;

    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    // Локальная константа с ненулевым типом: так TS сохраняет сужение в замыканиях.
    const g: CanvasRenderingContext2D = ctx;

    const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);

    let width = window.innerWidth;
    let height = window.innerHeight;

    // --- Параллакс ---
    const MAX_SHIFT = 12; // ±12px
    let targetX = 0;
    let targetY = 0;
    let curX = 0;
    let curY = 0;

    // --- Искры ---
    type Ember = {
      x: number;
      y: number;
      vx: number;
      vy: number;
      radius: number;
      age: number;
      life: number;
      alpha: number;
      phase: number;
      wobble: number;
      wobbleSpeed: number;
      sprite: number;
    };

    const SPRITE_SIZE = 32;
    const EMBER_RGB: Array<[number, number, number]> = [
      [255, 214, 140], // светло-золотой
      [255, 157, 60], // оранжевый
      [255, 106, 26], // глубокий огонь
    ];

    // Заранее рисуем светящиеся спрайты, чтобы не создавать градиенты в каждом кадре.
    const sprites = EMBER_RGB.map(([r, g, b]) => {
      const sprite = document.createElement("canvas");
      sprite.width = SPRITE_SIZE;
      sprite.height = SPRITE_SIZE;
      const sctx = sprite.getContext("2d");
      if (sctx) {
        const c = SPRITE_SIZE / 2;
        const grad = sctx.createRadialGradient(c, c, 0, c, c, c);
        grad.addColorStop(0, `rgba(${r}, ${g}, ${b}, 1)`);
        grad.addColorStop(0.25, `rgba(${r}, ${g}, ${b}, 0.62)`);
        grad.addColorStop(0.55, `rgba(${r}, ${g}, ${b}, 0.16)`);
        grad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0)`);
        sctx.fillStyle = grad;
        sctx.fillRect(0, 0, SPRITE_SIZE, SPRITE_SIZE);
      }
      return sprite;
    });

    let embers: Ember[] = [];

    function createEmber(initial: boolean): Ember {
      const life = 5 + Math.random() * 8;
      return {
        x: Math.random() * width,
        y: initial ? Math.random() * height : height + 8 + Math.random() * 40,
        vx: (Math.random() - 0.5) * 10,
        vy: 14 + Math.random() * 34,
        radius: 1.1 + Math.random() * 2.4,
        age: initial ? Math.random() * life * 0.8 : 0,
        life,
        alpha: 0.35 + Math.random() * 0.55,
        phase: Math.random() * Math.PI * 2,
        wobble: 6 + Math.random() * 16,
        wobbleSpeed: 0.5 + Math.random() * 1.1,
        sprite: Math.floor(Math.random() * sprites.length),
      };
    }

    function syncEmbers() {
      // 60–120 частиц, зависит от ширины окна (80 при 1280px)
      const count = Math.round(Math.min(120, Math.max(60, width / 16)));
      while (embers.length < count) embers.push(createEmber(true));
      if (embers.length > count) embers.length = count;
    }

    function resize() {
      width = window.innerWidth;
      height = window.innerHeight;
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(height * dpr);
      g.setTransform(dpr, 0, 0, dpr, 0, 0);
      syncEmbers();
    }

    let raf = 0;
    let running = false;
    let lastTime = 0;

    function render(now: number) {
      const dt = lastTime ? Math.min((now - lastTime) / 1000, 0.05) : 1 / 60;
      lastTime = now;

      curX += (targetX - curX) * 0.08;
      curY += (targetY - curY) * 0.08;
      img.style.transform = `translate3d(${curX.toFixed(2)}px, ${curY.toFixed(2)}px, 0) scale(1.06)`;

      g.clearRect(0, 0, width, height);

      for (let i = 0; i < embers.length; i++) {
        const e = embers[i];
        e.age += dt;
        e.x += e.vx * dt;
        e.y -= e.vy * dt;

        if (e.age >= e.life || e.y < -30) {
          embers[i] = createEmber(false);
          continue;
        }

        const t = e.age / e.life;
        const fadeIn = Math.min(1, t / 0.12);
        const fadeOut = Math.min(1, (1 - t) / 0.35);
        const alpha = e.alpha * fadeIn * fadeOut;
        if (alpha <= 0.01) continue;

        const x = e.x + Math.sin(e.phase + e.age * e.wobbleSpeed) * e.wobble;
        const size = e.radius * 8;
        g.globalAlpha = alpha;
        g.drawImage(sprites[e.sprite], x - size / 2, e.y - size / 2, size, size);
      }
      g.globalAlpha = 1;
    }

    function frame(now: number) {
      if (!running) return;
      render(now);
      raf = requestAnimationFrame(frame);
    }

    function start() {
      if (running || reduceMotion || document.hidden || !document.hasFocus()) return;
      running = true;
      lastTime = 0;
      raf = requestAnimationFrame(frame);
    }

    function stop() {
      running = false;
      if (raf) cancelAnimationFrame(raf);
      raf = 0;
    }

    function onPointerMove(e: PointerEvent) {
      targetX = ((e.clientX / width) * 2 - 1) * MAX_SHIFT;
      targetY = ((e.clientY / height) * 2 - 1) * MAX_SHIFT;
      start();
    }

    function onPointerLeave() {
      targetX = 0;
      targetY = 0;
    }

    function onResize() {
      resize();
      // При отключённой анимации (и при паузе) canvas очищен ресайзом — перерисовываем один кадр.
      if (reduceMotion || !running) render(performance.now());
    }

    function onFocusChange() {
      if (reduceMotion) return;
      if (document.hidden || !document.hasFocus()) stop();
      else start();
    }

    resize();

    if (reduceMotion) {
      render(performance.now());
    } else {
      window.addEventListener("pointermove", onPointerMove, { passive: true });
      document.documentElement.addEventListener("pointerleave", onPointerLeave);
      window.addEventListener("blur", onFocusChange);
      window.addEventListener("focus", onFocusChange);
      document.addEventListener("visibilitychange", onFocusChange);
      start();
    }
    window.addEventListener("resize", onResize);

    return () => {
      stop();
      window.removeEventListener("resize", onResize);
      window.removeEventListener("pointermove", onPointerMove);
      document.documentElement.removeEventListener("pointerleave", onPointerLeave);
      window.removeEventListener("blur", onFocusChange);
      window.removeEventListener("focus", onFocusChange);
      document.removeEventListener("visibilitychange", onFocusChange);
    };
  });
</script>

<div class="pointer-events-none fixed inset-0 z-0 overflow-hidden" aria-hidden="true">
  <!-- Базовый слой: арт феникса. scale(1.06) даёт запас, чтобы при сдвиге не оголялись края. -->
  <img
    bind:this={bgEl}
    src="/img/hero-background.webp"
    alt=""
    draggable="false"
    class="absolute inset-0 h-full w-full origin-center object-cover will-change-transform"
    style="transform: translate3d(0, 0, 0) scale(1.06)"
  />

  <!-- Затемнение для читаемости текста и панелей -->
  <div class="absolute inset-0 bg-gradient-to-r from-coal-950/75 via-coal-950/10 to-coal-950/60"></div>
  <div class="absolute inset-0 bg-gradient-to-t from-coal-950/70 via-transparent to-coal-950/55"></div>

  <!-- Слой искр поверх затемнения, чтобы они светились в полную силу -->
  <canvas bind:this={canvasEl} class="absolute inset-0 h-full w-full"></canvas>
</div>
