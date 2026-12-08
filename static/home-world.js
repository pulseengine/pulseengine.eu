// The home page's isometric world: three plateaus on a hex island, drawn
// with three.js under an orthographic camera.
//
// This module is never in the first view. static/home.js imports it after
// first paint, and only when the hero is on screen, the reader has not asked
// for reduced motion, the browser has WebGL and Save-Data is off. Everyone
// else keeps the poster image (static/img/home/), which
// scripts/render-home-poster.sh renders from this same module in poster mode.
//
// The counters it drives are illustrative: they count the animation's own
// packets, not anything measured. The page says so next to them.
//
// Battery: rendering stops while the hero is off screen or the tab is hidden,
// and the device pixel ratio is capped at 2.

// Fixed palette, independent of the page theme, so one poster serves the
// light and the dark page. Mirrors the area tokens in sass/_home.scss.
const PAL = {
  fac: '#7c8cff', prod: '#2dd4bf', qual: '#4ade80',
  warn: '#fbbf24', bad: '#f87171', bg: '#0f1117',
};

// Deterministic randomness: the poster and the first live frame match.
function rng(seed) {
  let a = seed >>> 0;
  return function () {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * Build the world into `host` (an element with a size).
 * opts.labels   map of label id -> element to keep positioned over the scene
 * opts.counters {fly, ok, no, ev} elements for the illustrative counters
 * opts.onDistrict(k) called when a district is clicked
 * opts.poster   true: render one still frame and stop
 * Returns a controller {canvas, setHover(k), setOrbit(b), setPaused(b),
 *   setVisible(b), labelPositions(), dispose()}.
 */
export function createWorld(T, host, opts) {
  opts = opts || {};
  const random = rng(20261205);
  const poster = !!opts.poster;

  const canvas = document.createElement('canvas');
  canvas.className = 'world__canvas';
  const renderer = new T.WebGLRenderer({
    canvas, antialias: true, alpha: true, preserveDrawingBuffer: poster,
  });
  renderer.setPixelRatio(poster ? 1 : Math.min(window.devicePixelRatio || 1, 2));
  renderer.setClearColor(0x000000, 0);
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = T.PCFShadowMap;

  const scene = new T.Scene();
  const cam = new T.OrthographicCamera(-10, 10, 10, -10, -200, 400);
  scene.add(new T.HemisphereLight(0xffffff, 0x223044, 2.4));
  const sun = new T.DirectionalLight(0xffffff, 3.0);
  sun.position.set(18, 30, 12);
  sun.castShadow = true;
  sun.shadow.mapSize.set(1024, 1024);
  Object.assign(sun.shadow.camera, { left: -30, right: 30, top: 30, bottom: -30, near: 1, far: 100 });
  scene.add(sun);

  const C = (hex) => new T.Color(hex);
  const mats = {};
  function mat(key, color, o) {
    if (!mats[key]) {
      mats[key] = new T.MeshStandardMaterial(Object.assign({ color, roughness: 0.75, metalness: 0.05, flatShading: true }, o || {}));
    }
    return mats[key];
  }
  function box(w, h, d, m, x, y, z) {
    const o = new T.Mesh(new T.BoxGeometry(w, h, d), m);
    o.position.set(x, y + h / 2, z);
    o.castShadow = o.receiveShadow = true;
    return o;
  }
  function cyl(rt, rb, h, s, m, x, y, z) {
    const o = new T.Mesh(new T.CylinderGeometry(rt, rb, h, s), m);
    o.position.set(x, y + h / 2, z);
    o.castShadow = o.receiveShadow = true;
    return o;
  }

  // ---- the hex island: three plateaus divided by water ----
  const R = 1.0, HX = Math.sqrt(3) * R, island = new T.Group();
  scene.add(island);
  const hexGeo = new T.CylinderGeometry(R * 0.98, R * 0.98, 1, 6);
  const edgeGeo = new T.EdgesGeometry(hexGeo);
  const districts = {
    fac: { c: [-5.8, 1.0], r: 5.0, color: PAL.fac, h: 1.5 },
    prod: { c: [5.6, 1.4], r: 4.9, color: PAL.prod, h: 0.85 },
    qual: { c: [0.0, -7.0], r: 3.9, color: PAL.qual, h: 0.45 },
  };
  const tiles = [];
  function districtOf(x, z) {
    for (const k in districts) {
      const d = districts[k];
      if (Math.hypot(x - d.c[0], z - d.c[1]) <= d.r) return k;
    }
    return null;
  }
  for (let q = -12; q <= 12; q++) {
    for (let r = -12; r <= 12; r++) {
      const x = HX * (q + r / 2), z = 1.5 * R * r, k = districtOf(x, z);
      if (!k) continue;
      const D = districts[k];
      const n = Math.sin(q * 1.7 + r * 0.9) * 0.5 + 0.5;
      const n2 = Math.sin(q * 3.1 + r * 2.3) * 0.5 + 0.5;
      const base = C(D.color);
      let h, m, edgeCol, edgeOp;
      if (k === 'fac') {
        // industrial: tall steel columns, stepped, metallic, indigo seams
        h = D.h + Math.round(n * 2) * 0.35;
        m = new T.MeshStandardMaterial({ color: C(0x23283a).lerp(base, 0.18 + n2 * 0.08), roughness: 0.32, metalness: 0.75, flatShading: true });
        edgeCol = base; edgeOp = 0.9;
      } else if (k === 'prod') {
        // meadow: grassy teal with soft hills
        h = D.h + n * 0.45;
        m = new T.MeshStandardMaterial({ color: C(0x1f6b5e).lerp(base, 0.25 + n2 * 0.2).lerp(C(0x3f8f4f), n * 0.35), roughness: 0.95, metalness: 0, flatShading: true });
        edgeCol = C(0x0c3a33); edgeOp = 0.35;
      } else {
        // marble terrace: pale stone, level, green inlay
        h = D.h;
        m = new T.MeshStandardMaterial({ color: C(0xe9ece6).lerp(base, 0.06 + n2 * 0.05), roughness: 0.45, metalness: 0.05, flatShading: true });
        edgeCol = base; edgeOp = 1;
      }
      const t = new T.Mesh(hexGeo, m);
      t.scale.y = h;
      t.position.set(x, h / 2, z);
      t.receiveShadow = t.castShadow = true;
      const e = new T.LineSegments(edgeGeo, new T.LineBasicMaterial({ color: edgeCol, transparent: true, opacity: edgeOp }));
      t.add(e);
      t.userData = { k, base: m.color.clone(), h };
      island.add(t);
      tiles.push(t);
    }
  }
  const water = new T.Mesh(new T.CircleGeometry(15.5, 64), new T.MeshStandardMaterial({
    color: C(PAL.bg).lerp(C(0x1d4b6b), 0.7), roughness: 0.15, metalness: 0.3, transparent: true, opacity: 0.78,
  }));
  water.rotation.x = -Math.PI / 2;
  water.position.y = 0.12;
  water.receiveShadow = true;
  scene.add(water);
  const bridgeM = new T.MeshStandardMaterial({ color: 0x3b4256, roughness: 0.4, metalness: 0.6, flatShading: true });
  const top = (x, z) => {
    let best = 0.7, bd = 1e9;
    for (const t of tiles) {
      const d = (t.position.x - x) ** 2 + (t.position.z - z) ** 2;
      if (d < bd) { bd = d; best = t.userData.h; }
    }
    return bd > 2.2 ? 1.6 : best;
  };

  // level the hex tiles under a building to one height, so it sits flush on a hilly district
  function level(x, z, r) {
    const sel = tiles.filter((t) => Math.hypot(t.position.x - x, t.position.z - z) <= r);
    const h = sel.reduce((m, t) => Math.max(m, t.userData.h), 0) || top(x, z);
    sel.forEach((t) => { t.scale.y = h; t.position.y = h / 2; t.userData.h = h; });
    return h;
  }

  // ---- Factory: conveyor through four gate arches, chimneys, sparks, towers ----
  const FAC = new T.Group();
  island.add(FAC);
  const facC = C(PAL.fac), wall = mat('wall', 0xd9dde8), dark = mat('dark', 0x2a3043);
  const gatesDef = [
    { k: 'trace', fail: 0.07, c: PAL.fac },
    { k: 'test', fail: 0.08, c: PAL.prod },
    { k: 'proof', fail: 0.05, c: PAL.warn },
    { k: 'sign', fail: 0.02, c: PAL.qual },
  ];
  const path = [];
  for (let i = 0; i <= 40; i++) {
    const x = -9.6 + i * (13.4 / 40), z = 1.0 + Math.sin(i / 40 * Math.PI) * 0.6;
    const deck = x < -1.2 ? 2.25 : 2.25 - (x + 1.2) / 5 * 0.9;
    path.push(new T.Vector3(x, deck, z));
  }
  const curve = new T.CatmullRomCurve3(path);
  for (let i = 0; i < 7; i++) {
    const p = curve.getPointAt(0.66 + i * 0.045);
    scene.add(box(0.18, p.y - 0.1, 0.18, bridgeM, p.x, 0.1, p.z));
  }
  const belt = new T.Mesh(new T.TubeGeometry(curve, 120, 0.16, 6, false), mat('belt', 0x3b4256, { roughness: 0.5 }));
  belt.castShadow = belt.receiveShadow = true;
  FAC.add(belt);
  const gateObjs = gatesDef.map((g, i) => {
    const u = 0.22 + i * 0.14, p = curve.getPointAt(u), grp = new T.Group();
    const gm = new T.MeshStandardMaterial({ color: C(g.c), emissive: C(g.c), emissiveIntensity: 0.25, roughness: 0.4, flatShading: true });
    grp.add(box(0.22, 1.5, 0.22, gm, 0, 0, -0.55));
    grp.add(box(0.22, 1.5, 0.22, gm, 0, 0, 0.55));
    grp.add(box(0.3, 0.22, 1.32, gm, 0, 1.5, 0));
    const scan = new T.Mesh(new T.PlaneGeometry(1.0, 0.06), new T.MeshBasicMaterial({ color: C(g.c), transparent: true, opacity: 0.7, side: T.DoubleSide }));
    scan.rotation.y = Math.PI / 2;
    scan.position.y = 0.3;
    grp.add(scan);
    grp.position.copy(p);
    grp.position.y -= 0.08;
    FAC.add(grp);
    return Object.assign({}, g, { u, grp, gm, scan, flash: 0 });
  });
  for (let i = 0; i < 3; i++) {
    const x = -10.0 + i * 0.2, z = -1.2 + i * 1.6, h = top(x, z);
    const hut = new T.Group();
    hut.add(box(1.1, 0.8, 1.1, wall, 0, 0, 0));
    const roof = new T.Mesh(new T.ConeGeometry(0.9, 0.6, 4), mat('roofF', facC));
    roof.position.y = 1.1;
    roof.rotation.y = Math.PI / 4;
    roof.castShadow = true;
    hut.add(roof);
    hut.position.set(x, h, z);
    FAC.add(hut);
  }
  const bots = [];
  for (let i = 0; i < 5; i++) {
    const b = new T.Group();
    b.add(box(0.32, 0.36, 0.32, mat('bot', facC), 0, 0, 0));
    b.add(box(0.2, 0.06, 0.04, mat('eye', 0xffffff, { emissive: 0xffffff, emissiveIntensity: 0.8 }), 0, 0.22, 0.17));
    b.userData = { a: random() * 6.28, r: 1.2 + random() * 1.2 };
    FAC.add(b);
    bots.push(b);
  }
  const smoke = [];
  const smokeM = new T.MeshStandardMaterial({ color: 0x8a90a6, transparent: true, opacity: 0.5, roughness: 1 });
  const chimneys = [[-8.4, -2.4], [-3.4, -3.4], [-8.8, 3.8]].map(([x, z]) => {
    const h = top(x, z);
    scene.add(cyl(0.28, 0.36, 2.4, 8, mat('chim', 0x2b3044, { metalness: 0.6, roughness: 0.4 }), x, h, z));
    scene.add(cyl(0.3, 0.3, 0.12, 8, new T.MeshStandardMaterial({ color: facC, emissive: facC, emissiveIntensity: 1 }), x, h + 2.0, z));
    return { x, z, y: h + 2.4 };
  });
  for (let i = 0; i < 36; i++) {
    const s = new T.Mesh(new T.IcosahedronGeometry(0.22, 0), smokeM.clone());
    s.userData = { c: chimneys[i % 3], t: random() };
    scene.add(s);
    smoke.push(s);
  }
  const SP = 60, spPos = new Float32Array(SP * 3), spVel = [];
  for (let i = 0; i < SP; i++) spVel.push([0, 0, 0, 0]);
  const sparkGeo = new T.BufferGeometry();
  sparkGeo.setAttribute('position', new T.BufferAttribute(spPos, 3));
  scene.add(new T.Points(sparkGeo, new T.PointsMaterial({ color: 0xffd27a, size: 0.09, transparent: true, opacity: 0.95 })));
  const towers = [[-7.4, -2.6, 2.2], [-5.6, -3.4, 1.6], [-3.8, -2.4, 1.9], [-2.6, 3.6, 1.5], [-4.6, 4.0, 2.6], [-6.8, 3.8, 1.8]];
  const towerM = mat('tower', C(PAL.fac).lerp(C(0xffffff), 0.35));
  const winM = mat('win', 0xfff3c4, { emissive: 0xffd77a, emissiveIntensity: 0.6 });
  towers.forEach(([x, z, hh]) => {
    const g = new T.Group();
    g.add(box(0.9, hh, 0.9, towerM, 0, 0, 0));
    g.add(box(1.0, 0.12, 1.0, mat('twcap', facC), 0, hh, 0));
    for (let k = 0; k < Math.floor(hh / 0.35); k++) g.add(box(0.92, 0.06, 0.2, winM, 0, 0.25 + k * 0.35, 0.36));
    g.position.set(x, top(x, z), z);
    FAC.add(g);
  });

  // ---- Products: relay's drone, gale's fortress, wohl's house ----
  const PROD = new T.Group();
  island.add(PROD);
  const prodC = C(PAL.prod);
  const af = { x: 3.0, z: -0.6 }, afH = level(af.x, af.z, 1.9);
  PROD.add(cyl(1.05, 1.05, 0.06, 32, dark, af.x, afH, af.z));
  const padRing = new T.Mesh(new T.RingGeometry(0.82, 0.9, 40), mat('mark', 0xffffff));
  padRing.rotation.x = -Math.PI / 2;
  padRing.position.set(af.x, afH + 0.065, af.z);
  PROD.add(padRing);
  [[-0.22, 0, 0.08, 0.6], [0.22, 0, 0.08, 0.6], [0, 0, 0.44, 0.08]].forEach(([dx, dz, w, d]) => PROD.add(box(w, 0.012, d, mat('mark', 0xffffff), af.x + dx, afH + 0.06, af.z + dz)));
  const quad = new T.Group();
  const qm = mat('quad', C(0xe8ebf4).lerp(prodC, 0.35));
  const rotors = [];
  quad.add(box(0.5, 0.12, 0.5, qm, 0, 0, 0));
  [[1, 1], [1, -1], [-1, 1], [-1, -1]].forEach(([a, b]) => {
    quad.add(box(0.9, 0.05, 0.08, qm, a * 0.32, 0.04, b * 0.32).rotateY(Math.PI / 4 * (a * b)));
    const rotor = new T.Mesh(new T.CylinderGeometry(0.22, 0.22, 0.02, 12), new T.MeshBasicMaterial({ color: prodC, transparent: true, opacity: 0.7 }));
    rotor.position.set(a * 0.42, 0.12, b * 0.42);
    quad.add(rotor);
    rotors.push(rotor);
  });
  quad.position.set(af.x, afH + 1.4, af.z);
  quad.scale.setScalar(1.7);
  PROD.add(quad);
  const gf = { x: 7.2, z: -1.4 }, gfH = level(gf.x, gf.z, 2.2);
  const galeM = mat('gale', C(PAL.warn).lerp(C(0x9a6bff), 0.6));
  [[0, -1.2, 2.6, 0.3], [0, 1.2, 2.6, 0.3], [-1.2, 0, 0.3, 2.6], [1.2, 0, 0.3, 2.6]].forEach(([dx, dz, w, d]) => PROD.add(box(w, 0.7, d, mat('fw', 0x8c93a8), gf.x + dx, gfH, gf.z + dz)));
  [[-1.25, -1.25], [1.25, -1.25], [-1.25, 1.25], [1.25, 1.25]].forEach(([dx, dz]) => PROD.add(cyl(0.28, 0.32, 1.1, 6, mat('fw2', 0x9aa1b6), gf.x + dx, gfH, gf.z + dz)));
  const tenants = [-0.6, 0, 0.6].map((dx, i) => {
    const t = box(0.4, 0.5, 0.4, galeM, gf.x + dx, gfH, gf.z + (i - 1) * 0.15);
    PROD.add(t);
    return t;
  });
  PROD.add(box(1.8, 0.12, 0.6, mat('kern', C(0x9a6bff)), gf.x, gfH, gf.z + 0.75));
  const wh = { x: 5.6, z: 4.0 }, whH = level(wh.x, wh.z, 1.9);
  PROD.add(box(1.8, 1.0, 1.4, wall, wh.x, whH, wh.z));
  const gable = new T.Shape();
  gable.moveTo(-0.86, 0);
  gable.lineTo(0.86, 0);
  gable.lineTo(0, 0.7);
  gable.closePath();
  const roofGeo = new T.ExtrudeGeometry(gable, { depth: 2.1, bevelEnabled: false });
  roofGeo.translate(0, 0, -1.05);
  const hr = new T.Mesh(roofGeo, mat('roofW', C(PAL.warn).lerp(C(0x8a4b2a), 0.5)));
  hr.rotation.y = Math.PI / 2;
  hr.position.set(wh.x, whH + 1.0, wh.z);
  hr.castShadow = true;
  PROD.add(hr);
  PROD.add(box(0.22, 0.5, 0.22, mat('chimW', 0x8a6a5a), wh.x + 0.5, whH + 1.2, wh.z - 0.3));
  const rooms = [[-0.45, 0.3], [0.45, 0.3], [-0.45, 0.72], [0.45, 0.72]].map(([dx, dy]) => {
    const m = new T.MeshStandardMaterial({ color: 0xffd27a, emissive: 0xffb13b, emissiveIntensity: 0.6 });
    const w = new T.Mesh(new T.PlaneGeometry(0.36, 0.26), m);
    w.position.set(wh.x + dx, whH + dy, wh.z + 0.71);
    PROD.add(w);
    return m;
  });
  const signal = [];
  for (let i = 0; i < 3; i++) {
    const ring = new T.Mesh(new T.TorusGeometry(0.25 + i * 0.22, 0.025, 6, 32, Math.PI * 0.6), new T.MeshBasicMaterial({ color: prodC, transparent: true, opacity: 0.7 }));
    ring.position.set(wh.x - 0.6, whH + 1.75, wh.z);
    ring.rotation.set(0, Math.PI / 2, -Math.PI * 0.3);
    PROD.add(ring);
    signal.push(ring);
  }

  // ---- Qualification: ledger tower, columns, beams, checkmark rings ----
  const QUAL = new T.Group();
  island.add(QUAL);
  const qualC = C(PAL.qual);
  const lt = { x: 0.4, z: -7.0 }, ltH = top(lt.x, lt.z);
  QUAL.add(cyl(1.3, 1.5, 0.3, 6, mat('lbase', 0x9aa1b6), lt.x, ltH, lt.z));
  const ledger = [], ledgerMax = 26;
  function addLedger(color) {
    if (ledger.length >= ledgerMax) {
      const old = ledger.shift();
      QUAL.remove(old);
      old.material.dispose();
      ledger.forEach((b, j) => { b.position.y = ltH + 0.3 + j * 0.16 + 0.065; });
    }
    const b = box(1.4, 0.13, 1.4, new T.MeshStandardMaterial({ color, emissive: color, emissiveIntensity: 0.35, flatShading: true }), lt.x, ltH + 0.3 + ledger.length * 0.16, lt.z);
    b.rotation.y = (ledger.length % 2) * 0.12;
    QUAL.add(b);
    ledger.push(b);
  }
  const seal = new T.Mesh(new T.TorusGeometry(0.6, 0.12, 8, 24), mat('seal', qualC, { emissive: qualC, emissiveIntensity: 0.3 }));
  seal.position.set(-3.0, top(-3, -7) + 1.0, -7.4);
  seal.castShadow = true;
  QUAL.add(seal);
  const sealTick = new T.Mesh(new T.BoxGeometry(0.5, 0.12, 0.12), mat('tick', qualC));
  sealTick.position.copy(seal.position);
  QUAL.add(sealTick);
  for (let i = 0; i < 3; i++) {
    const x = 2.0 + i * 0.9, z = -8.6 + i * 0.6;
    QUAL.add(box(0.7, 0.5 + i * 0.25, 0.9, mat('doc' + i, C(PAL.qual).lerp(C(0xffffff), 0.45)), x, top(x, z), z));
  }
  const beams = [], checks = [];
  const colM = mat('col', 0xf3f5f0);
  for (let i = 0; i < 8; i++) {
    const a = i / 8 * Math.PI * 2, x = lt.x + Math.cos(a) * 3.0, z = lt.z + Math.sin(a) * 3.0, h = top(x, z);
    QUAL.add(cyl(0.16, 0.2, 1.6, 8, colM, x, h, z));
    QUAL.add(box(0.5, 0.1, 0.5, colM, x, h + 1.6, z));
  }
  for (let i = 0; i < 3; i++) {
    const b = new T.Mesh(new T.CylinderGeometry(0.08, 0.08, 9, 8, 1, true), new T.MeshBasicMaterial({ color: qualC, transparent: true, opacity: 0.25, side: T.DoubleSide }));
    const a = i / 3 * Math.PI * 2 + 0.4;
    b.position.set(lt.x + Math.cos(a) * 1.9, ltH + 4.5, lt.z + Math.sin(a) * 1.9);
    QUAL.add(b);
    beams.push(b);
  }
  const checkM = new T.MeshBasicMaterial({ color: qualC });
  for (let i = 0; i < 4; i++) {
    const g = new T.Group();
    g.add(new T.Mesh(new T.TorusGeometry(0.32, 0.05, 6, 24), checkM));
    const t1 = new T.Mesh(new T.BoxGeometry(0.28, 0.06, 0.06), checkM);
    t1.position.set(0.05, -0.02, 0);
    t1.rotation.z = 0.8;
    g.add(t1);
    const t2 = new T.Mesh(new T.BoxGeometry(0.14, 0.06, 0.06), checkM);
    t2.position.set(-0.1, -0.05, 0);
    t2.rotation.z = -0.8;
    g.add(t2);
    g.userData = { a: i / 4 * Math.PI * 2 };
    QUAL.add(g);
    checks.push(g);
  }

  // ---- trees on the meadow ----
  const treeM = mat('tree', 0x2f7d5a), trunkM = mat('trunk', 0x6b4a32);
  for (const t of tiles) {
    const p = t.position;
    if (t.userData.k === 'prod' && Math.sin(p.x * 13.1 + p.z * 7.7) > 0.35 &&
        Math.hypot(p.x - af.x, p.z - af.z) > 1.8 && Math.hypot(p.x - gf.x, p.z - gf.z) > 2.0 && Math.hypot(p.x - wh.x, p.z - wh.z) > 1.6) {
      const g = new T.Group();
      g.add(box(0.12, 0.3, 0.12, trunkM, 0, 0, 0));
      const c = new T.Mesh(new T.ConeGeometry(0.35, 0.8, 6), treeM);
      c.position.y = 0.7;
      c.castShadow = true;
      g.add(c);
      g.position.set(p.x, t.userData.h, p.z);
      island.add(g);
    }
  }

  // ---- packets: changes riding the conveyor (illustrative) ----
  let packets = [], spawnT = 0;
  const stats = { ok: 0, no: 0, ev: 0 };
  const pkGeo = new T.BoxGeometry(0.32, 0.22, 0.32);
  const prodTargets = [
    [quad.position, PAL.prod],
    [new T.Vector3(gf.x, gfH + 1.45, gf.z), PAL.warn],
    [new T.Vector3(wh.x, whH + 1.95, wh.z), PAL.prod],
  ];
  function spawn() {
    const m = new T.MeshStandardMaterial({ color: 0xe8ebf4, emissive: 0x000000, flatShading: true });
    const o = new T.Mesh(pkGeo, m);
    o.castShadow = true;
    scene.add(o);
    packets.push({ o, m, u: 0, gi: 0, state: 'belt', tgt: prodTargets[Math.floor(random() * 3)], t: 0 });
  }
  const tmpV = new T.Vector3();
  function paint(p, hex, e) {
    p.m.color.set(hex);
    p.m.emissive.set(hex);
    p.m.emissiveIntensity = e;
  }
  function step(dt) {
    spawnT -= dt;
    if (spawnT <= 0) { spawn(); spawnT = 0.35 + random() * 0.45; }
    for (const p of packets) {
      if (p.state === 'belt') {
        p.u += dt * 0.075;
        const g = gateObjs[p.gi];
        if (g && p.u >= g.u) {
          if (random() < g.fail) { p.state = 'back'; paint(p, PAL.bad, 0.4); stats.no++; }
          else { p.gi++; paint(p, g.c, 0.25); g.flash = 1; }
        }
        if (p.state === 'belt') {
          if (p.u >= 1) { p.state = 'fly'; p.from = p.o.position.clone(); p.t = 0; }
          else { const q = curve.getPointAt(Math.min(1, p.u)); p.o.position.set(q.x, q.y + 0.22, q.z); p.o.rotation.y += dt * 2; }
        }
      } else if (p.state === 'back') {
        p.u -= dt * 0.22;
        const q = curve.getPointAt(Math.max(0, p.u));
        p.o.position.set(q.x, q.y + 0.5 + Math.sin(p.u * 40) * 0.1, q.z);
        p.o.rotation.x += dt * 6;
        if (p.u <= 0) p.state = 'gone';
      } else if (p.state === 'fly') {
        p.t += dt * 0.9;
        const f = Math.min(1, p.t);
        p.o.position.lerpVectors(p.from, p.tgt[0], f);
        p.o.position.y += Math.sin(f * Math.PI) * 3.0;
        if (f >= 1) { p.state = 'evid'; p.from = p.o.position.clone(); p.t = 0; stats.ok++; paint(p, PAL.qual, 0.6); p.o.scale.setScalar(0.6); }
      } else if (p.state === 'evid') {
        p.t += dt * 0.7;
        const f = Math.min(1, p.t);
        tmpV.set(lt.x, ltH + 0.4 + ledger.length * 0.16, lt.z);
        p.o.position.lerpVectors(p.from, tmpV, f);
        p.o.position.y += Math.sin(f * Math.PI) * 4.0;
        if (f >= 1) { addLedger(C(p.tgt[1])); stats.ev++; p.state = 'gone'; }
      }
      if (p.state === 'gone') { scene.remove(p.o); p.m.dispose(); }
    }
    packets = packets.filter((p) => p.state !== 'gone');
  }

  function animate(s, dt) {
    gateObjs.forEach((g, i) => {
      g.scan.position.y = 0.2 + ((s * 1.3 + i * 0.37) % 1) * 1.2;
      g.flash = Math.max(0, g.flash - dt * 2.4);
      g.gm.emissiveIntensity = 0.25 + g.flash * 0.9;
    });
    // relay's drone flies a figure-eight over the meadow and the water, banking into turns
    const a = s * 0.32, px = 5.2 + Math.sin(a) * 4.0, pz = 1.2 + Math.sin(a * 2) * 1.8, py = afH + 3.0 + Math.sin(s * 1.3) * 0.25;
    const nx = 5.2 + Math.sin(a + 0.05) * 4.0, nz = 1.2 + Math.sin((a + 0.05) * 2) * 1.8;
    quad.position.set(px, py, pz);
    quad.rotation.y = Math.atan2(nx - px, nz - pz);
    quad.rotation.z = Math.cos(a) * 0.25;
    rotors.forEach((r) => { r.rotation.y += dt * 36; });
    tenants.forEach((tn, i) => { tn.position.y = gfH + 0.25 + Math.abs(Math.sin(s * 2 + i)) * 0.12; });
    rooms.forEach((m, i) => { m.emissiveIntensity = 0.25 + (Math.sin(s * 0.9 + i * 1.7) * 0.5 + 0.5) * 0.8; });
    signal.forEach((r, i) => { r.material.opacity = Math.max(0, 1 - ((s * 0.8 + i * 0.33) % 1)); });
    seal.rotation.y = sealTick.rotation.y = s * 0.6;
    smoke.forEach((p) => {
      p.userData.t = (p.userData.t + dt * 0.24) % 1;
      const t = p.userData.t, c = p.userData.c;
      p.position.set(c.x + Math.sin(t * 6 + c.x) * 0.4 * t, c.y + t * 3.2, c.z + t * 0.8);
      p.scale.setScalar(0.6 + t * 2.2);
      p.material.opacity = 0.5 * (1 - t);
    });
    const k = Math.min(3, dt * 60);
    for (let i = 0; i < SP; i++) {
      const v = spVel[i];
      if (v[3] <= 0) {
        const o = curve.getPointAt(0.12);
        spPos[i * 3] = o.x; spPos[i * 3 + 1] = o.y + 0.3; spPos[i * 3 + 2] = o.z;
        v[0] = (random() - 0.5) * 0.08; v[1] = random() * 0.09; v[2] = (random() - 0.5) * 0.08; v[3] = random();
      }
      spPos[i * 3] += v[0] * k; spPos[i * 3 + 1] += v[1] * k; spPos[i * 3 + 2] += v[2] * k;
      v[1] -= 0.006 * k; v[3] -= 0.03 * k;
    }
    sparkGeo.attributes.position.needsUpdate = true;
    beams.forEach((b, i) => { b.material.opacity = 0.15 + (Math.sin(s * 2 + i * 2) * 0.5 + 0.5) * 0.25; });
    checks.forEach((g, i) => {
      const an = g.userData.a + s * 0.5;
      g.position.set(lt.x + Math.cos(an) * 2.4, ltH + 3.2 + Math.sin(s * 1.5 + i) * 0.3, lt.z + Math.sin(an) * 2.4);
      g.lookAt(cam.position);
    });
    bots.forEach((b, i) => {
      b.userData.a += dt * 0.6;
      const x = -8.6 + Math.cos(b.userData.a + i) * b.userData.r, z = 1.0 + Math.sin(b.userData.a * 1.3 + i) * b.userData.r * 1.4;
      b.position.set(x, top(x, z) + 0.02 + Math.abs(Math.sin(s * 6 + i)) * 0.06, z);
      b.rotation.y = -b.userData.a;
    });
  }

  // ---- camera, labels, picking ----
  let ang = Math.PI * 0.25, orbit = !poster, paused = false, visible = true, hoverK = null, raf = 0, last = 0, clock = 0;
  function fitCam() {
    const w = host.clientWidth || 1, h = host.clientHeight || 1, aspect = w / h, view = aspect < 1 ? 14.5 : 9.6;
    cam.left = -view * aspect; cam.right = view * aspect; cam.top = view; cam.bottom = -view;
    cam.updateProjectionMatrix();
    renderer.setSize(w, h, false);
  }
  function placeCam() {
    cam.position.set(Math.cos(ang) * 40, 30, Math.sin(ang) * 40);
    cam.lookAt(0, 0, -0.6);
  }
  const anchors = {
    // District labels sit clear of the gate and product labels.
    fac: new T.Vector3(-11.1, 3.0, 0.3),
    prod: new T.Vector3(11.6, 1.5, 0.4),
    qual: new T.Vector3(districts.qual.c[0], 3.6, districts.qual.c[1]),
    relay: quad.position,
    gale: new T.Vector3(gf.x, gfH + 1.9, gf.z),
    wohl: new T.Vector3(wh.x, whH + 2.3, wh.z),
  };
  gateObjs.forEach((g) => { anchors[g.k] = g.grp.position.clone().add(new T.Vector3(0, 2.1, 0)); });
  const labelEls = opts.labels || {};
  const pv = new T.Vector3();
  function project(id) {
    pv.copy(anchors[id]);
    if (id === 'relay') pv.y += 0.7;
    pv.project(cam);
    return { x: pv.x * 0.5 + 0.5, y: -pv.y * 0.5 + 0.5 };
  }
  function updateLabels() {
    const w = host.clientWidth, h = host.clientHeight;
    // All reads first, then all writes: one layout per frame, not one per label.
    const ids = Object.keys(labelEls).filter((id) => anchors[id]);
    const sizes = ids.map((id) => [labelEls[id].offsetWidth, labelEls[id].offsetHeight]);
    ids.forEach((id, i) => {
      const p = project(id), el = labelEls[id];
      // Kept inside the box: a label is centred on its point, so half its
      // width must fit on either side; its height sits above the point.
      const half = sizes[i][0] / 2 + 4;
      const x = half * 2 < w ? Math.min(w - half, Math.max(half, p.x * w)) : p.x * w;
      const y = Math.min(h - 4, Math.max(sizes[i][1] + 4, p.y * h));
      el.style.left = x.toFixed(1) + 'px';
      el.style.top = y.toFixed(1) + 'px';
    });
  }
  const ray = new T.Raycaster(), mouse = new T.Vector2();
  let drag = null, moved = 0;
  canvas.addEventListener('pointermove', (e) => {
    const r = canvas.getBoundingClientRect();
    mouse.set(((e.clientX - r.left) / r.width) * 2 - 1, -((e.clientY - r.top) / r.height) * 2 + 1);
    ray.setFromCamera(mouse, cam);
    const hit = ray.intersectObjects(tiles, false)[0];
    setHover(hit ? hit.object.userData.k : null);
    canvas.style.cursor = hoverK ? 'pointer' : 'grab';
    if (drag !== null) {
      moved += Math.abs(e.clientX - drag);
      ang += (e.clientX - drag) / 240;
      drag = e.clientX;
      placeCam();
      if (paused || !visible) frame();
    }
  });
  canvas.addEventListener('pointerleave', () => setHover(null));
  canvas.addEventListener('pointerdown', (e) => {
    drag = e.clientX; moved = 0;
    if (e.pointerType === 'mouse') setOrbit(false);
  });
  window.addEventListener('pointerup', () => { drag = null; });
  canvas.addEventListener('click', () => {
    if (moved < 6 && hoverK && opts.onDistrict) opts.onDistrict(hoverK);
  });
  const bgC = C(PAL.bg);
  function tint() {
    for (const t of tiles) {
      const k = t.userData.k, on = hoverK && k === hoverK, dim = hoverK && k !== hoverK;
      const target = on ? C(districts[k].color).lerp(t.userData.base, 0.4) : dim ? t.userData.base.clone().lerp(bgC, 0.55) : t.userData.base;
      t.material.color.lerp(target, 0.15);
      t.position.y += ((t.userData.h / 2 + (on ? 0.25 : 0)) - t.position.y) * 0.15;
    }
  }
  function setHover(k) {
    hoverK = k;
    if (opts.onHover) opts.onHover(k);
    if (paused || !visible) { for (let i = 0; i < 30; i++) tint(); frame(); }
  }

  const ctr = opts.counters || {};
  function counters() {
    if (ctr.fly) ctr.fly.textContent = String(packets.length);
    if (ctr.ok) ctr.ok.textContent = String(stats.ok);
    if (ctr.no) ctr.no.textContent = String(stats.no);
    if (ctr.ev) ctr.ev.textContent = String(stats.ev);
  }
  function frame() {
    tint();
    renderer.render(scene, cam);
    updateLabels();
  }
  function loop(t) {
    raf = 0;
    if (paused || !visible) return;
    const dt = Math.min(0.05, last ? (t - last) / 1000 : 0);
    last = t;
    clock += dt;
    step(dt);
    animate(clock, dt);
    if (orbit) { ang += dt * 0.06; placeCam(); }
    frame();
    counters();
    raf = requestAnimationFrame(loop);
  }
  function run() {
    if (!raf && !paused && visible && !poster) { last = 0; raf = requestAnimationFrame(loop); }
  }

  // Warm start: a busy, readable first frame, identical for poster and page.
  host.appendChild(canvas);
  fitCam();
  placeCam();
  for (let i = 0; i < 600; i++) step(1 / 30);
  for (let i = 0; i < 14; i++) addLedger(C([PAL.prod, PAL.warn, PAL.prod][i % 3]));
  for (let i = 0; i < 90; i++) animate(i / 30, 1 / 30);
  clock = 3;
  frame();
  counters();

  const onResize = () => { fitCam(); frame(); };
  window.addEventListener('resize', onResize);

  function setOrbit(b) { orbit = !!b; if (opts.onOrbit) opts.onOrbit(orbit); }
  function setPaused(b) { paused = !!b; if (paused && raf) { cancelAnimationFrame(raf); raf = 0; } run(); }
  function setVisible(b) { visible = !!b; if (!visible && raf) { cancelAnimationFrame(raf); raf = 0; } run(); }

  run();
  return {
    canvas,
    setHover,
    setOrbit,
    setPaused,
    setVisible,
    labelPositions() {
      const out = {};
      for (const id in anchors) out[id] = project(id);
      return out;
    },
    dispose() {
      setVisible(false);
      window.removeEventListener('resize', onResize);
      renderer.dispose();
    },
  };
}
