// Exercise progress (templates/learn.html, templates/exercise.html).
// Completion lives in this browser only: localStorage key `pe-learn-v1`,
// shape {"done": {"<exercise id>": "<ISO date>"}}. An exercise is "locked"
// while any exercise named in its data-after is not done. Locking never hides
// content: it only changes the label and which exercise is marked as next.
(function () {
  'use strict';
  var KEY = 'pe-learn-v1';

  function load() {
    try {
      var v = JSON.parse(localStorage.getItem(KEY));
      if (v && typeof v === 'object' && v.done && typeof v.done === 'object') return v;
    } catch (e) { /* unreadable or blocked: start empty */ }
    return { done: {} };
  }

  function save(s) {
    try { localStorage.setItem(KEY, JSON.stringify(s)); } catch (e) { /* storage blocked: stays in memory */ }
  }

  function after(el) {
    var a = (el.getAttribute('data-after') || '').trim();
    return a ? a.split(/\s+/) : [];
  }

  function stateOf(el, s) {
    var id = el.getAttribute('data-exercise');
    if (s.done[id]) return 'done';
    var need = after(el);
    for (var i = 0; i < need.length; i++) if (!s.done[need[i]]) return 'locked';
    return 'open';
  }

  var LABEL = { done: 'done', locked: 'locked', open: 'open' };

  function render(s) {
    var els = document.querySelectorAll('[data-exercise]');
    var next = null;
    for (var i = 0; i < els.length; i++) {
      var el = els[i];
      var st = stateOf(el, s);
      el.setAttribute('data-state', st);
      var lab = el.querySelector('[data-status]');
      if (lab) lab.textContent = LABEL[st];
      el.removeAttribute('data-next');
      if (!next && st === 'open' && el.tagName === 'LI' && el.parentNode.classList.contains('learn__list--steps')) next = el;
    }
    if (next) {
      next.setAttribute('data-next', '');
      var lab2 = next.querySelector('[data-status]');
      if (lab2) lab2.textContent = 'next';
    }
    var btn = document.querySelector('[data-done-toggle]');
    var art = document.querySelector('article[data-exercise]');
    if (btn && art) {
      var isDone = stateOf(art, s) === 'done';
      btn.setAttribute('aria-pressed', isDone ? 'true' : 'false');
      btn.textContent = isDone ? 'Done (undo)' : 'Mark as done';
    }
    var prog = document.querySelector('[data-progress]');
    if (prog) {
      var total = parseInt(prog.getAttribute('data-total'), 10) || 0;
      var n = 0;
      var items = document.querySelectorAll('.learn__list--steps [data-exercise]');
      for (var j = 0; j < items.length; j++) if (s.done[items[j].getAttribute('data-exercise')]) n++;
      prog.textContent = n + ' of ' + total + ' done';
    }
  }

  document.addEventListener('DOMContentLoaded', function () {
    var state = load();
    render(state);
    var btn = document.querySelector('[data-done-toggle]');
    var art = document.querySelector('article[data-exercise]');
    if (btn && art) {
      btn.addEventListener('click', function () {
        var id = art.getAttribute('data-exercise');
        state = load();
        if (state.done[id]) delete state.done[id];
        else state.done[id] = new Date().toISOString();
        save(state);
        render(state);
      });
    }
    window.addEventListener('storage', function (e) {
      if (e.key === KEY) { state = load(); render(state); }
    });
  });
})();
