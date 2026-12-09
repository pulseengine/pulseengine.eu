// Shared pieces of the hex worlds: the home page island (static/home-world.js)
// and the learning trail (static/learn-trail.js).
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
