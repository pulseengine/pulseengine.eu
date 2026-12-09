// Exercise progress (templates/learn.html, templates/exercise.html).
//
// Completion lives in this browser only, in localStorage key `pe-learn-v1`:
//   {"done": {"<exercise id>": {"at": "<ISO date>", "level": "self"|"verified"}}}
// The first shape, {"done": {"<id>": "<ISO date>"}}, still reads, as level
// "self". Two levels:
//   self      "I did it": the reader says so. The hex turns silver.
//   verified  a pasted line of the reader's output matched the exercise's
//             expected line (rule below). The hex turns gold, with a badge.
// Either level unlocks what comes after. Locking never hides content: it only
// changes the label and which exercise is marked as next.
//
// The paste check is a plain comparison in this page, against the expected
// line the page carries (data-expect, from [extra.exercise] expect, which
// `docs-pins check` requires to be a line of the pinned snippet's output). It
// shows the reader that the output matches; it proves nothing to anyone else.
// Rule: some line of the pasted text, whitespace-trimmed, equals expect
// trimmed ("exact"), or matches the pattern as a whole line, ^(?:expect)$
// ("regex"). /learn/learn.json states the same rule for agents.
//
// The hex trail (static/learn-trail.js, three.js) is loaded only with WebGL
// and Save-Data off; without it the lists and buttons are the whole page.
(function () {
  'use strict';
  var KEY = 'pe-learn-v1';

  // ---- pure state logic (tests/learn/state.test.js) ----------------------

  function normalize(v) {
    var out = { done: {} };
    if (!v || typeof v !== 'object' || !v.done || typeof v.done !== 'object') return out;
    for (var id in v.done) {
      if (!Object.prototype.hasOwnProperty.call(v.done, id)) continue;
      var e = v.done[id];
      if (typeof e === 'string') out.done[id] = { at: e, level: 'self' };
      else if (e && typeof e === 'object' && (e.level === 'self' || e.level === 'verified')) {
        out.done[id] = { at: typeof e.at === 'string' ? e.at : '', level: e.level };
      }
    }
    return out;
  }

  function parse(text) {
    try { return normalize(JSON.parse(text)); } catch (e) { return { done: {} }; }
  }

  function levelOf(s, id) {
    return s.done[id] ? s.done[id].level : null;
  }

  // 'verified' | 'self' | 'locked' | 'open'
  function stateOf(s, id, after) {
    var lv = levelOf(s, id);
    if (lv) return lv;
    for (var i = 0; i < after.length; i++) if (!s.done[after[i]]) return 'locked';
    return 'open';
  }

  // A new state with id marked at `level`; "self" never lowers "verified".
  function mark(s, id, level, now) {
    var n = normalize(s);
    if (level === 'self' && levelOf(n, id) === 'verified') return n;
    n.done[id] = { at: now, level: level };
    return n;
  }

  function unmark(s, id) {
    var n = normalize(s);
    delete n.done[id];
    return n;
  }

  // {ok: bool, error?: string}
  function matchLine(expect, how, pasted) {
    if (typeof expect !== 'string' || expect.trim() === '') return { ok: false, error: 'no expected line' };
    var test;
    if (how === 'regex') {
      var re;
      try { re = new RegExp('^(?:' + expect + ')$', 'u'); } catch (e) { return { ok: false, error: 'the expected pattern does not compile here' }; }
      test = function (l) { return re.test(l); };
    } else {
      var want = expect.trim();
      test = function (l) { return l === want; };
    }
    var lines = String(pasted || '').split(/\r?\n/);
    for (var i = 0; i < lines.length; i++) {
      var l = lines[i].trim();
      if (l !== '' && test(l)) return { ok: true };
    }
    return { ok: false };
  }

  var core = { KEY: KEY, normalize: normalize, parse: parse, stateOf: stateOf, mark: mark, unmark: unmark, matchLine: matchLine };
  if (typeof document === 'undefined') {
    // Not a page (the state test): expose the logic and stop.
    globalThis.PELearnCore = core;
    return;
  }

  // ---- the page -------------------------------------------------------------

  function load() {
    try { return parse(localStorage.getItem(KEY)); } catch (e) { return { done: {} }; }
  }

  function save(s) {
    try { localStorage.setItem(KEY, JSON.stringify(s)); } catch (e) { /* storage blocked: stays in memory */ }
  }

  function after(el) {
    var a = (el.getAttribute('data-after') || '').trim();
    return a ? a.split(/\s+/) : [];
  }

  var LABEL = { verified: 'verified', self: 'done', locked: 'locked', open: 'open' };
  var trail = null;

  function render(s, playId) {
    var els = document.querySelectorAll('[data-exercise]');
    var states = {};
    var next = null;
    for (var i = 0; i < els.length; i++) {
      var el = els[i];
      var id = el.getAttribute('data-exercise');
      var st = stateOf(s, id, after(el));
      states[id] = st;
      el.setAttribute('data-state', st);
      var lab = el.querySelector('[data-status]');
      if (lab) lab.textContent = LABEL[st];
      el.removeAttribute('data-next');
      if (!next && st === 'open' && el.tagName === 'LI' && el.parentNode.hasAttribute('data-steps')) next = id;
    }
    if (next) {
      var mine = document.querySelectorAll('[data-steps] > [data-exercise="' + next + '"]');
      for (var m = 0; m < mine.length; m++) {
        mine[m].setAttribute('data-next', '');
        var lab2 = mine[m].querySelector('[data-status]');
        if (lab2) lab2.textContent = 'next';
      }
    }
    var btn = document.querySelector('[data-done-toggle]');
    var art = document.querySelector('article[data-exercise]');
    if (btn && art) {
      var lv = levelOf(s, art.getAttribute('data-exercise'));
      btn.setAttribute('aria-pressed', lv ? 'true' : 'false');
      btn.textContent = lv === 'verified' ? 'Verified (undo)' : lv === 'self' ? 'Done (undo)' : 'I did it';
    }
    var prog = document.querySelector('[data-progress]');
    if (prog) {
      var total = parseInt(prog.getAttribute('data-total'), 10) || 0;
      var n = 0, g = 0;
      var items = document.querySelectorAll('[data-steps] > [data-exercise]');
      for (var j = 0; j < items.length; j++) {
        var lvj = levelOf(s, items[j].getAttribute('data-exercise'));
        if (lvj) n++;
        if (lvj === 'verified') g++;
      }
      prog.textContent = n + ' of ' + total + ' done, ' + g + ' verified';
    }
    if (trail) trail.setStates(states, next, playId);
  }

  // ---- the hex trail (decoration over the list) -----------------------------

  function webgl() {
    try {
      var c = document.createElement('canvas');
      var gl = window.WebGLRenderingContext && (c.getContext('webgl2') || c.getContext('webgl'));
      var lose = gl && gl.getExtension('WEBGL_lose_context');
      if (lose) lose.loseContext();
      return !!gl;
    } catch (e) { return false; }
  }

  function startTrail(getState) {
    var host = document.querySelector('[data-trail-host]');
    if (!host || !('IntersectionObserver' in window) || !webgl()) return;
    if (navigator.connection && navigator.connection.saveData) return;
    var motion = !(window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches);
    var nodes = [], seen = {}, links = {};
    var items = document.querySelectorAll('[data-steps] > [data-exercise]');
    for (var i = 0; i < items.length; i++) {
      var id = items[i].getAttribute('data-exercise');
      if (seen[id]) continue;
      seen[id] = true;
      var a = items[i].querySelector('a[href]');
      if (a) links[id] = a;
      nodes.push({ id: id, after: after(items[i]), repo: items[i].getAttribute('data-repo') || '' });
    }
    if (!nodes.length) return;
    Promise.all([
      import(host.getAttribute('data-three')),
      import(host.getAttribute('data-kit')),
      import(host.getAttribute('data-trail')),
    ]).then(function (mods) {
      host.hidden = false;
      trail = mods[2].createTrail(mods[0], host, {
        kit: mods[1],
        nodes: nodes,
        current: host.getAttribute('data-current') || null,
        motion: motion,
        onPick: function (id) { if (links[id]) window.location.href = links[id].href; },
        onHover: function (id) {
          for (var k in links) links[k].parentNode.classList.toggle('is-hover', k === id);
        },
      });
      // Pointer and keyboard on the list lift the matching hex.
      Object.keys(links).forEach(function (id) {
        var el = links[id];
        el.addEventListener('mouseenter', function () { trail.setHover(id); });
        el.addEventListener('mouseleave', function () { trail.setHover(null); });
        el.addEventListener('focus', function () { trail.setHover(id); });
        el.addEventListener('blur', function () { trail.setHover(null); });
      });
      new IntersectionObserver(function (entries) {
        trail.setVisible(entries[entries.length - 1].isIntersecting && !document.hidden);
      }).observe(host);
      document.addEventListener('visibilitychange', function () { trail.setVisible(!document.hidden); });
      render(getState());
    }).catch(function () {
      // No trail; the lists carry everything.
      host.hidden = true;
      trail = null;
    });
  }

  // ---- buttons --------------------------------------------------------------

  document.addEventListener('DOMContentLoaded', function () {
    var state = load();
    render(state);
    var art = document.querySelector('article[data-exercise]');
    var id = art && art.getAttribute('data-exercise');

    var btn = document.querySelector('[data-done-toggle]');
    if (btn && art) {
      btn.addEventListener('click', function () {
        state = load();
        var was = !!state.done[id];
        state = was ? unmark(state, id) : mark(state, id, 'self', new Date().toISOString());
        save(state);
        render(state, was ? null : id);
      });
    }

    var form = document.querySelector('[data-verify]');
    if (form && art && art.getAttribute('data-expect')) {
      form.hidden = false;
      var input = form.querySelector('[data-verify-input]');
      var out = form.querySelector('[data-verify-status]');
      form.addEventListener('submit', function (e) {
        e.preventDefault();
        var r = matchLine(art.getAttribute('data-expect'), art.getAttribute('data-expect-match') || 'exact', input.value);
        if (r.ok) {
          state = mark(load(), id, 'verified', new Date().toISOString());
          save(state);
          render(state, id);
          out.textContent = 'Match. This step is verified: the hex turns gold.';
          out.setAttribute('data-result', 'ok');
        } else {
          out.textContent = r.error ? 'Cannot check: ' + r.error + '.' : 'No line matches the expected one yet. Compare your output with the block under "What you should see".';
          out.setAttribute('data-result', 'no');
        }
      });
    }

    window.addEventListener('storage', function (e) {
      if (e.key === KEY) { state = load(); render(state); }
    });
    startTrail(function () { return state; });
  });
})();
