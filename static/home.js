'use strict';
// Home page behaviour. Everything here is an enhancement: without JavaScript
// the page shows the poster of the world, the district links over it and every
// section below, and each section carries its own area colour in CSS.
//
// 1. Area theming. As a district's section scrolls into view, the page's
//    --area accent follows it (data-area on <html>, mapped in sass/_home.scss),
//    and the matching navigation entry is marked.
// 2. The world. three.js and static/home-world.js load after first paint, and
//    only when the hero is on screen, prefers-reduced-motion is not set,
//    Save-Data is off and WebGL works. Otherwise the poster stays.
(function () {
  const root = document.documentElement;
  const AREAS = ['fac', 'prod', 'qual'];
  const SECTION = { fac: 'factory', prod: 'products', qual: 'qualification' };

  function setArea(k) {
    if (AREAS.indexOf(k) < 0) return;
    root.setAttribute('data-area', k);
    document.querySelectorAll('.site-nav a[data-area]').forEach(function (a) {
      a.classList.toggle('is-area', a.getAttribute('data-area') === k);
    });
  }

  const sections = document.querySelectorAll('.home-area[data-area]');
  if ('IntersectionObserver' in window && sections.length) {
    const seen = new Map();
    const io = new IntersectionObserver(function (entries) {
      entries.forEach(function (e) { seen.set(e.target, e.isIntersecting ? e.intersectionRatio : 0); });
      let best = null, ratio = 0;
      seen.forEach(function (r, el) { if (r > ratio) { ratio = r; best = el; } });
      if (best) setArea(best.getAttribute('data-area'));
    }, { threshold: [0.15, 0.4, 0.7] });
    sections.forEach(function (s) { io.observe(s); });
  }

  // ---- the world ----
  const world = document.getElementById('world');
  if (!world) return;
  const stage = world.querySelector('.world__stage');
  const motionOK = window.matchMedia && !window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const saveData = navigator.connection && navigator.connection.saveData;
  if (!stage || !motionOK || saveData || !('IntersectionObserver' in window)) return;

  function webgl() {
    try {
      const c = document.createElement('canvas');
      const gl = window.WebGLRenderingContext && (c.getContext('webgl2') || c.getContext('webgl'));
      const lose = gl && gl.getExtension('WEBGL_lose_context');
      if (lose) lose.loseContext();   // a probe only; free the context at once
      return !!gl;
    } catch (e) { return false; }
  }

  let ctl = null, loading = false, onScreen = false;

  function jump(k) {
    setArea(k);
    const sec = document.getElementById(SECTION[k]);
    if (sec) sec.scrollIntoView({ behavior: 'smooth', block: 'start' });
  }

  function start() {
    if (loading || !onScreen || !webgl()) return;
    loading = true;
    const threeUrl = world.getAttribute('data-three');
    const worldUrl = world.getAttribute('data-world');
    const kitUrl = world.getAttribute('data-kit');
    Promise.all([import(threeUrl), import(worldUrl), import(kitUrl)]).then(function (mods) {
      const labels = {};
      world.querySelectorAll('[data-label]').forEach(function (el) { labels[el.getAttribute('data-label')] = el; });
      const q = function (id) { return document.getElementById(id); };
      const orbitBtn = q('world-orbit'), pauseBtn = q('world-pause');
      ctl = mods[1].createWorld(mods[0], stage, {
        kit: mods[2],
        labels: labels,
        counters: { fly: q('hud-fly'), ok: q('hud-ok'), no: q('hud-no'), ev: q('hud-ev') },
        onDistrict: jump,
        onHover: function (k) {
          world.querySelectorAll('[data-k]').forEach(function (el) {
            el.classList.toggle('is-dim', !!k && el.getAttribute('data-k') !== k);
          });
        },
        onOrbit: function (b) { orbitBtn.setAttribute('aria-pressed', String(b)); },
      });
      ctl.canvas.setAttribute('role', 'img');
      ctl.canvas.setAttribute('aria-label', world.getAttribute('data-canvas-label'));
      world.classList.add('is-live');
      world.querySelectorAll('.world__dock').forEach(function (d) { d.hidden = false; });

      // Keyboard and pointer on the district links lift their plateau.
      world.querySelectorAll('[data-k]').forEach(function (el) {
        const k = el.getAttribute('data-k');
        el.addEventListener('mouseenter', function () { ctl.setHover(k); });
        el.addEventListener('mouseleave', function () { ctl.setHover(null); });
        el.addEventListener('focus', function () { ctl.setHover(k); });
        el.addEventListener('blur', function () { ctl.setHover(null); });
      });
      orbitBtn.addEventListener('click', function () {
        ctl.setOrbit(orbitBtn.getAttribute('aria-pressed') !== 'true');
      });
      pauseBtn.addEventListener('click', function () {
        const p = pauseBtn.getAttribute('aria-pressed') !== 'true';
        pauseBtn.setAttribute('aria-pressed', String(p));
        pauseBtn.textContent = p ? 'Play' : 'Pause';
        ctl.setPaused(p);
      });
      sync();
    }).catch(function () {
      // A failed load leaves the poster in place; nothing else depends on it.
      loading = false;
    });
  }

  function sync() {
    if (ctl) ctl.setVisible(onScreen && !document.hidden);
  }

  new IntersectionObserver(function (entries) {
    onScreen = entries[entries.length - 1].isIntersecting;
    sync();
    if (onScreen && !ctl) whenIdle(start);
  }, { threshold: 0.05 }).observe(world);
  document.addEventListener('visibilitychange', sync);

  // After first paint: wait for load, then for an idle moment.
  function whenIdle(fn) {
    const go = function () {
      if ('requestIdleCallback' in window) window.requestIdleCallback(fn, { timeout: 2000 });
      else setTimeout(fn, 200);
    };
    if (document.readyState === 'complete') go();
    else window.addEventListener('load', go, { once: true });
  }
})();
