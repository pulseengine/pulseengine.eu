// Shared pieces of the hex worlds: the home page island (static/home-world.js),
// the products stack (static/stack-world.js) and the learning trail
// (static/learn-trail.js).
//
// Callers import this module by its cache-busted URL and hand it to the scene
// (opts.kit), the same way they hand over three.js, so a changed kit is never
// served from a stale cache next to a fresh scene.

// Fixed palette, independent of the page theme, so one poster serves the
// light and the dark page. Mirrors the area tokens in sass/_home.scss.
export const PAL = {
  fac: '#7c8cff', prod: '#2dd4bf', qual: '#4ade80',
  warn: '#fbbf24', bad: '#f87171', bg: '#0f1117',
};

// Deterministic randomness: the poster and the first live frame match.
export function rng(seed) {
  let a = seed >>> 0;
  return function () {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// Pointy-top hexes of circumradius `size`: axial (q, r) to world (x, z).
export function axial(q, r, size) {
  const s = size || 1;
  return [Math.sqrt(3) * s * (q + r / 2), 1.5 * s * r];
}

// One unit-high hex prism and its outline, shared by every tile; a tile's
// height is its scale.y. The 0.98 leaves a hairline seam between tiles.
export function hexGeometry(T, size) {
  const s = (size || 1) * 0.98;
  const hex = new T.CylinderGeometry(s, s, 1, 6);
  return { hex, edges: new T.EdgesGeometry(hex) };
}

// A tile standing on y = 0 with its top at `h`, outlined in edgeColor.
export function hexTile(T, geo, material, h, x, z, edgeColor, edgeOpacity) {
  const t = new T.Mesh(geo.hex, material);
  t.scale.y = h;
  t.position.set(x, h / 2, z);
  t.receiveShadow = t.castShadow = true;
  t.add(new T.LineSegments(geo.edges, new T.LineBasicMaterial({ color: edgeColor, transparent: true, opacity: edgeOpacity })));
  return t;
}

// Mesh helpers with one material cache. A scene that tints parts apart (the
// products stack) takes one set per part, so no material is shared across it.
export function shapes(T) {
  const mats = {};
  const C = (hex) => new T.Color(hex);
  function mat(key, color, o) {
    if (!mats[key]) {
      mats[key] = new T.MeshStandardMaterial(Object.assign({ color, roughness: 0.75, metalness: 0.05, flatShading: true }, o || {}));
    }
    return mats[key];
  }
  // A box or a cylinder standing on y, centred on x and z.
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
  return { C, mat, box, cyl };
}

// The three product buildings of the home world, also used by the products
// stack. Each is built around its own origin, standing on y = 0; the caller
// places, scales and animates it through the parts it returns.

// relay's drone (falcon): a body, four arms and four translucent rotors.
export function drone(T, S, color) {
  const quad = new T.Group();
  const c = S.C(color);
  const qm = S.mat('quad', S.C(0xe8ebf4).lerp(c, 0.35));
  const rotors = [];
  quad.add(S.box(0.5, 0.12, 0.5, qm, 0, 0, 0));
  [[1, 1], [1, -1], [-1, 1], [-1, -1]].forEach(([a, b]) => {
    quad.add(S.box(0.9, 0.05, 0.08, qm, a * 0.32, 0.04, b * 0.32).rotateY(Math.PI / 4 * (a * b)));
    const rotor = new T.Mesh(new T.CylinderGeometry(0.22, 0.22, 0.02, 12), new T.MeshBasicMaterial({ color: c, transparent: true, opacity: 0.7 }));
    rotor.position.set(a * 0.42, 0.12, b * 0.42);
    quad.add(rotor);
    rotors.push(rotor);
  });
  return { group: quad, rotors };
}

// gale's fortress: four walls, four corner towers, three tenant blocks
// (animate their y from 0.25) and the kernel bar.
export function fortress(T, S, PAL) {
  const g = new T.Group();
  const galeM = S.mat('gale', S.C(PAL.warn).lerp(S.C(0x9a6bff), 0.6));
  [[0, -1.2, 2.6, 0.3], [0, 1.2, 2.6, 0.3], [-1.2, 0, 0.3, 2.6], [1.2, 0, 0.3, 2.6]].forEach(([dx, dz, w, d]) => g.add(S.box(w, 0.7, d, S.mat('fw', 0x8c93a8), dx, 0, dz)));
  [[-1.25, -1.25], [1.25, -1.25], [-1.25, 1.25], [1.25, 1.25]].forEach(([dx, dz]) => g.add(S.cyl(0.28, 0.32, 1.1, 6, S.mat('fw2', 0x9aa1b6), dx, 0, dz)));
  const tenants = [-0.6, 0, 0.6].map((dx, i) => {
    const t = S.box(0.4, 0.5, 0.4, galeM, dx, 0, (i - 1) * 0.15);
    g.add(t);
    return t;
  });
  g.add(S.box(1.8, 0.12, 0.6, S.mat('kern', S.C(0x9a6bff)), 0, 0, 0.75));
  return { group: g, tenants };
}

// wohl's house: walls, a gable roof, a chimney, four lit rooms (their
// materials, to pulse) and three radio rings (to fade) in `color`.
export function house(T, S, PAL, color) {
  const g = new T.Group();
  g.add(S.box(1.8, 1.0, 1.4, S.mat('wall', 0xd9dde8), 0, 0, 0));
  const gable = new T.Shape();
  gable.moveTo(-0.86, 0);
  gable.lineTo(0.86, 0);
  gable.lineTo(0, 0.7);
  gable.closePath();
  const roofGeo = new T.ExtrudeGeometry(gable, { depth: 2.1, bevelEnabled: false });
  roofGeo.translate(0, 0, -1.05);
  const hr = new T.Mesh(roofGeo, S.mat('roofW', S.C(PAL.warn).lerp(S.C(0x8a4b2a), 0.5)));
  hr.rotation.y = Math.PI / 2;
  hr.position.set(0, 1.0, 0);
  hr.castShadow = true;
  g.add(hr);
  g.add(S.box(0.22, 0.5, 0.22, S.mat('chimW', 0x8a6a5a), 0.5, 1.2, -0.3));
  const rooms = [[-0.45, 0.3], [0.45, 0.3], [-0.45, 0.72], [0.45, 0.72]].map(([dx, dy]) => {
    const m = new T.MeshStandardMaterial({ color: 0xffd27a, emissive: 0xffb13b, emissiveIntensity: 0.6 });
    const w = new T.Mesh(new T.PlaneGeometry(0.36, 0.26), m);
    w.position.set(dx, dy, 0.71);
    g.add(w);
    return m;
  });
  const signal = [];
  for (let i = 0; i < 3; i++) {
    const ring = new T.Mesh(new T.TorusGeometry(0.25 + i * 0.22, 0.025, 6, 32, Math.PI * 0.6), new T.MeshBasicMaterial({ color: S.C(color), transparent: true, opacity: 0.7 }));
    ring.position.set(-0.6, 1.75, 0);
    ring.rotation.set(0, Math.PI / 2, -Math.PI * 0.3);
    g.add(ring);
    signal.push(ring);
  }
  return { group: g, rooms, signal };
}
