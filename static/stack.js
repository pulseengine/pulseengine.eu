'use strict';
// The products page's stack, made live. Everything here is an enhancement:
// without JavaScript the figure is the poster with the part links over it
// (templates/partials/product-art-stack.html).
//
// three.js, static/hex-kit.js and static/stack-world.js load after first
// paint, and only when the figure is on screen, prefers-reduced-motion is not
// set, Save-Data is off and WebGL works. Otherwise the poster stays. If the
// reader asks for reduced motion while the scene runs, it pauses.
(function () {
  const fig = document.getElementById('stack');
  if (!fig) return;
  const stage = fig.querySelector('.stk__stage');
  const mq = window.matchMedia ? window.matchMedia('(prefers-reduced-motion: reduce)') : null;
  const saveData = navigator.connection && navigator.connection.saveData;
  if (!stage || (mq && mq.matches) || saveData || !('IntersectionObserver' in window)) return;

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
  const labels = {};
  fig.querySelectorAll('[data-label]').forEach(function (el) { labels[el.getAttribute('data-label')] = el; });

  function mark(k) {
    Object.keys(labels).forEach(function (id) {
      labels[id].classList.toggle('is-dim', !!k && id !== k);
      labels[id].classList.toggle('is-on', id === k);
    });
  }

  function start() {
    if (loading || !onScreen || !webgl()) return;
    loading = true;
    Promise.all([
      import(fig.getAttribute('data-three')),
      import(fig.getAttribute('data-world')),
      import(fig.getAttribute('data-kit')),
    ]).then(function (mods) {
      const pauseBtn = fig.querySelector('.stk__pause');
      ctl = mods[1].createStack(mods[0], stage, {
        kit: mods[2],
        labels: labels,
        onHover: mark,
        onPick: function (k) { if (labels[k]) labels[k].click(); },
      });
      ctl.canvas.setAttribute('role', 'img');
      ctl.canvas.setAttribute('aria-label', fig.getAttribute('data-canvas-label'));
      fig.classList.add('is-live');
      fig.querySelectorAll('.stk__dock').forEach(function (d) { d.hidden = false; });

      // Pointer and keyboard on a label lift its part, as on the home world.
      Object.keys(labels).forEach(function (k) {
        const el = labels[k];
        el.addEventListener('mouseenter', function () { ctl.setHover(k); });
        el.addEventListener('mouseleave', function () { ctl.setHover(null); });
        el.addEventListener('focus', function () { ctl.setHover(k); });
        el.addEventListener('blur', function () { ctl.setHover(null); });
      });
      function pause(p) {
        pauseBtn.setAttribute('aria-pressed', String(p));
        pauseBtn.textContent = p ? 'Play' : 'Pause';
        ctl.setPaused(p);
      }
      pauseBtn.addEventListener('click', function () {
        pause(pauseBtn.getAttribute('aria-pressed') !== 'true');
      });
      if (mq && mq.addEventListener) {
        mq.addEventListener('change', function (e) { if (e.matches) pause(true); });
      }
      sync();
    }).catch(function () {
      // A failed load leaves the poster in place; nothing else depends on it.
      loading = false;
    });
  }

  function sync() {
    if (ctl) ctl.setVisible(onScreen && !document.hidden);
  }

  // After first paint: wait for load, then for an idle moment.
  function whenIdle(fn) {
    const go = function () {
      if ('requestIdleCallback' in window) window.requestIdleCallback(fn, { timeout: 2000 });
      else setTimeout(fn, 200);
    };
    if (document.readyState === 'complete') go();
    else window.addEventListener('load', go, { once: true });
  }

  new IntersectionObserver(function (entries) {
    onScreen = entries[entries.length - 1].isIntersecting;
    sync();
    if (onScreen && !ctl) whenIdle(start);
  }, { threshold: 0.05 }).observe(fig);
  document.addEventListener('visibilitychange', sync);
})();
