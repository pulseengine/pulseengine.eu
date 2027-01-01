'use strict';
// The reports overview (/reports/). templates/reports.html renders it for the
// newest layer; this only
//   1. hides the table when its data is older than data-max-age days,
//   2. shows another layer: a list to pick from, or the address #2026.12.24.
// Every word in a cell comes from overview.json, a layer's state from the
// page itself. Foreign text is only ever set as text, never parsed as HTML.

const byId = id => document.getElementById(id);
const el = (tag, cls, text) => {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (text != null) n.textContent = text;
  return n;
};
const link = (href, text) => {
  const a = el('a', null, text);
  a.href = href;
  return a;
};

const root = byId('rp-root');
const newest = root.dataset.src && byId('rp-pick').dataset.newest;
const layerUrl = newest && byId('rp-layer').href.split('#');
const state = tag => document.querySelector('template[data-layer="' + CSS.escape(tag) + '"]');

let data;
const load = () => (data = data || fetch(root.dataset.src).then(r => {
  if (!r.ok) throw new Error('HTTP ' + r.status);
  return r.json();
}).catch(e => { data = null; throw e; }));

// The same cell as templates/components/report_cell.html.
function cell(c, label) {
  const td = el('td', 'is-' + c.state), main = el('span', 'rp__main');
  td.dataset.l = label;
  main.append(c.href ? link(c.href, c.main) : c.main);
  td.append(main);
  for (const s of c.sub || []) td.append(' ', el('span', 'rp__sub', s));
  if (c.also) {
    const more = el('span', 'rp__sub');
    more.append(link(c.also.href, c.also.main));
    td.append(' ', more);
  }
  return td;
}

function rows(d, tag) {
  return d.layers[tag].map(r => {
    const t = d.rows[r.id], tr = el('tr'), th = el('th');
    th.scope = 'row';
    th.append(link(t.page, t.name), ' ', el('span', 'rp__sub', 'v' + t.version));
    tr.append(th, ...t.cells.map((c, i) => cell(c, d.columns[i])), cell(r.known, 'Known problems'));
    return tr;
  });
}

let shown = newest;
function show(tag) {
  shown = tag;
  byId('rp-select').value = tag;
  load().then(d => {
    if (shown !== tag) return;            // another one was picked meanwhile
    byId('rp-rows').querySelector('tbody').replaceChildren(...rows(d, tag));
    byId('rp-tag').textContent = tag;
    byId('rp-newest').hidden = tag !== newest;
    byId('rp-state').replaceChildren(state(tag).content.cloneNode(true));
    byId('rp-layer').href = layerUrl[0] + '#' + layerUrl[1].split('/')[0] + '/' + tag;
    byId('rp-failed').textContent = '';
  }).catch(() => {
    if (shown !== tag) return;
    // The table still shows the layer named above it: say so, and go back.
    shown = byId('rp-select').value = byId('rp-tag').textContent;
    byId('rp-failed').textContent = 'The rows of ' + tag + ' could not be loaded.';
  });
}

function fromAddress() {
  const tag = decodeURIComponent(location.hash.slice(1));
  if (/^\d[\d.]*$/.test(tag) && state(tag)) show(tag);
  else if (!tag && shown !== newest) show(newest);
}

if (newest) {
  const age = (Date.now() - Date.parse(root.dataset.read)) / 864e5;
  if (!(age <= Number(root.dataset.maxAge))) {
    const box = el('div', 'lv__old');
    box.append(byId('rp-old').content.cloneNode(true));
    byId('rp-data').replaceWith(box);
  } else {
    const label = el('label', null, 'Layer '), select = el('select');
    select.id = 'rp-select';
    for (const t of document.querySelectorAll('template[data-layer]')) {
      const tag = t.dataset.layer;
      select.append(new Option(tag + (tag === newest ? ' (newest)' : ''), tag));
    }
    label.append(select);
    const failed = el('p', 'lv__note');
    failed.id = 'rp-failed';
    failed.setAttribute('role', 'status');
    byId('rp-pick').append(label, failed);
    select.addEventListener('change', () => { location.hash = select.value; });
    addEventListener('hashchange', fromAddress);
    fromAddress();
  }
}
