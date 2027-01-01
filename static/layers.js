'use strict';
// The layers page (/layers/). templates/layers.html renders all of it for the
// newest layer of each realm; this only
//   1. hides figures older than data-max-age days (the template does the same
//      for a build that kept an old file),
//   2. shows another layer when the address names one: #pulseengine/2026.12.24.
// What a layer's state is, and how it is worded, comes from the page itself:
// those parts are copied from the layer's row and from the problem list. Text
// from the registry is only ever set as text, never parsed as HTML.

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const el = (tag, cls, text) => {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (text != null) n.textContent = text;
  return n;
};
const byId = id => document.getElementById(id);

const root = byId('lv-root');
const DAY = 864e5;
const ageDays = () => (Date.now() - Date.parse(root.dataset.read)) / DAY;
const tooOld = () => !(ageDays() <= Number(root.dataset.maxAge));

// The same labels as templates/components/layer_tool.html.
const ORIGIN = {
  'cosign-sums': 'Signed checksums',
  'build-provenance': 'Signed build record',
  'unverified': 'Not checked',
};

let data;
const load = () => (data = data || fetch(root.dataset.src).then(r => {
  if (!r.ok) throw new Error('HTTP ' + r.status);
  return r.json();
}));

/* ── age ─────────────────────────────────────────────────────────────── */
function showAge() {
  const shown = byId('lv-data');
  if (!shown) return false;
  if (tooOld()) {
    const box = el('div', 'lv__old');
    box.append(byId('lv-old').content.cloneNode(true));
    shown.replaceWith(box);
    return false;
  }
  const h = Math.floor(ageDays() * 24);
  byId('lv-ago').textContent = h < 1 ? ', less than an hour ago'
    : h < 48 ? ', ' + h + (h === 1 ? ' hour ago' : ' hours ago')
    : ', ' + Math.floor(h / 24) + ' days ago';
  return true;
}

/* ── the contents of a layer, from layers.json ───────────────────────── */
function changes(realm, L) {
  const was = L.prev || (L.branched_from && L.branched_from.layer);
  if (!was) return null;
  const out = [];
  if (L.includes.length) {
    for (const i of L.includes)
      for (const o of realm.layers[was].includes)
        if (o.realm === i.realm && o.layer !== i.layer) out.push(i.realm + ' ' + o.layer + ' → ' + i.layer);
  } else {
    const d = L.prev ? L.diff : L.branched_from;
    for (const v of d.versions) out.push(v.tool + ' ' + v.from + ' → ' + v.to);
    for (const a of d.added) out.push('new: ' + (a.tool || a));
    for (const r of d.removed) out.push('gone: ' + r);
    for (const p of L.diff.platforms)
      if (p.lost.length) out.push(p.tool + ' no longer built for ' + p.lost.join(' and '));
  }
  const p = el('p', 'lv__chg');
  p.append(el('b', null, 'Changed since ' + was + ':'), ' ' + (out.join(', ') || 'no version') + '.');
  return p;
}

function toolRow(t, realm, status, from) {
  const tr = el('tr'), name = el('td'), version = el('td', 'lv__v');
  name.append(el('span', 'lv__n', t.name));
  if (t.kind !== 'tool') name.append(' ', el('span', 'lv__dim', t.kind));
  if (t.repo && t.release) {
    const a = el('a', null, t.version);
    a.href = 'https://github.com/' + t.repo + '/releases/tag/' + t.release;
    a.rel = 'noopener';
    version.append(a);
  } else version.textContent = t.version;
  const hit = status.tools[t.name];
  if (hit) {
    const a = el('a', 'lv__hit is-' + (hit.rank < 3 ? 'bad' : hit.rank === 3 ? 'warn' : 'none'),
      hit.count + ' known problem' + (hit.count > 1 ? 's, worst: ' : ', ') + (hit.worst || 'severity not given'));
    a.href = '#problem/' + realm + '/' + hit.first;
    name.append(' ', a);
  }
  tr.append(name, version);
  if (from) tr.append(el('td', 'lv__dim', from));
  const origin = el('td'), d = el('details', 'lv__do');
  d.append(el('summary', null, ORIGIN[t.proof] || t.proof || 'Not stated'),
           el('p', null, t.asserts || 'The layer gives no detail.'));
  origin.append(d);
  tr.append(origin);
  return tr;
}

function contents(realms, name, tag) {
  const realm = realms[name], L = realm.layers[tag];
  const table = el('table', 'lv__tools'), head = el('tr'), body = el('tbody');
  for (const h of L.includes.length ? ['Tool', 'Version', 'From', 'Origin'] : ['Tool', 'Version', 'Origin'])
    head.append(el('th', null, h));
  const thead = el('thead');
  thead.append(head);
  if (L.includes.length) {
    for (const i of L.includes)
      if (i.resolved)
        for (const t of Object.values(realms[i.realm].layers[i.layer].tools)) body.append(toolRow(t, name, L.status, i.realm));
  } else for (const t of Object.values(L.tools)) body.append(toolRow(t, name, L.status));
  table.append(thead, body);
  const scroll = el('div', 'lv__scroll');
  scroll.append(table);
  const n = L.status.unmatched;
  const note = n ? el('p', 'lv__note', n + ' listed problem' + (n > 1 ? 's' : '')
    + ' could not be matched to a tool for certain. See the list above.') : null;
  const gone = L.includes.filter(i => i.why).map(i =>
    el('p', 'lv__note', i.realm + ' ' + i.layer + ' is ' + i.why + ', so its tools are not shown.'));
  return [changes(realm, L), note, ...gone, scroll].filter(Boolean);
}

/* ── one layer in the blocks ─────────────────────────────────────────── */
function problemsOf(row, name) {
  return (row.dataset.p ? row.dataset.p.split(' ') : [])
    .map(n => {
      const c = byId(name + '/' + row.dataset.line + '/' + n).cloneNode(true);
      c.id = 'problem/' + name + '/' + n;
      return c;
    });
}

function fill(name, tag) {
  const row = byId(name + '/' + tag), take = byId('take-' + name);
  const parts = [take, byId('problems-' + name), byId('contents-' + name)];
  const set = (f, ...nodes) => parts.forEach(p => $$('[data-f="' + f + '"]', p).forEach(n =>
    n.replaceChildren(...nodes.map(x => (x.cloneNode ? x.cloneNode(true) : x)))));
  const cells = row.cells;
  set('layer', tag);
  set('issued', cells[1].textContent);
  set('until', cells[2].textContent);
  set('state', ...cells[3].childNodes);

  const old = $('.lv__past', take);
  if (old) old.remove();
  if (tag !== take.dataset.newest) {
    const p = el('p', 'lv__past', 'You are looking at an older layer. ');
    const a = el('a', null, 'Show the newest, ' + take.dataset.newest);
    a.href = '#' + name + '/' + take.dataset.newest;
    p.append(a);
    $('.lv__num', take).before(p);
  }

  const { state, prev } = row.dataset;
  const before = state === 'not_covered' && prev ? byId(name + '/' + prev) : null;
  const was = before && ['problems', 'none_listed'].includes(before.dataset.state) ? before.dataset.state : '';
  const note = byNote(state === 'not_covered' ? 'not_covered ' + was : state);
  set('note', note.replaceAll('{layer}', tag).replaceAll('{prev}', prev));
  set('problems', ...problemsOf(before || row, name));

  setup(name);
  load().then(d => {
    if (shown[name] !== tag) return;      // another one was picked meanwhile
    set('contents', ...contents(d.realms, name, tag));
    const links = d.realms[name].layers[tag].includes.flatMap((i, n) => {
      const a = el('a', null, i.realm + ' ' + i.layer);
      a.href = '#' + i.realm + '/' + i.layer;
      return [n ? ', ' : '', a, i.why ? ' (' + i.why + ')' : ''];
    });
    if (links.length) set('parts', ...links);
  }).catch(() => set('contents', el('p', 'lv__note', 'The contents of ' + tag + ' could not be loaded.')));
  return take;
}

/* ── the setup block: one, with a choice of realm ────────────────────── */
function setup(name) {
  const take = byId('take-' + name);
  const now = { realm: name, channel: take.dataset.channel, layer: $('.lv__num', take).textContent };
  for (const k in now) $('[data-s="' + k + '"]').textContent = now[k];
  $$('.lv__pick button').forEach(b => b.setAttribute('aria-pressed', String(b.textContent === name)));
}

function wireSetup() {
  const pick = el('div', 'lv__pick');
  pick.setAttribute('role', 'group');
  pick.setAttribute('aria-label', 'Realm');
  for (const take of $$('.lv__take')) {
    const b = el('button', null, take.dataset.realm);
    b.type = 'button';
    b.addEventListener('click', () => setup(take.dataset.realm));
    pick.append(b);
  }
  byId('lv-others').remove();
  $('.lv__setup-in').before(pick);
  setup($('.lv__take').dataset.realm);
}

const byNote = s => { const t = $('template[data-note="' + s + '"]'); return t ? t.content.textContent.trim() : ''; };

const shown = {};
function fromAddress(scroll) {
  let hash = decodeURIComponent(location.hash.slice(1));
  // The page's earlier address form, so old links still land on their layer.
  const was = hash.match(/realm=([\w-]+).*?layer=([\d.]+)/);
  if (was) hash = was[1] + '/' + was[2];
  const [name, tag] = hash.split('/');
  if (!tag) return;
  if (!byId(name + '/' + tag) || !byId('take-' + name)) return;
  shown[name] = tag;
  const take = fill(name, tag);
  $$('.lv__list tr[aria-current]').forEach(r => r.removeAttribute('aria-current'));
  byId(name + '/' + tag).setAttribute('aria-current', 'true');
  if (scroll) take.scrollIntoView({ block: 'start' });
}

if (showAge()) {
  wireSetup();
  // A tool's mark leads to its entry and leaves the address naming the layer.
  addEventListener('click', e => {
    const a = e.target.closest('a[href^="#problem/"]');
    const entry = a && byId(a.getAttribute('href').slice(1));
    if (!entry) return;
    e.preventDefault();
    entry.scrollIntoView({ block: 'center' });
    entry.tabIndex = -1;
    entry.focus({ preventScroll: true });
  });
  addEventListener('hashchange', () => fromAddress(true));
  // After the browser's own jump to the row the address names.
  addEventListener('load', () => setTimeout(() => fromAddress(true)));
}
