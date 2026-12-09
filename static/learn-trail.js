// The learning trail: one hex tile per exercise on a small honeycomb, laid
// along the `after` edges, drawn with three.js under an orthographic camera.
// It reuses the home island's palette and hex tiles (static/hex-kit.js).
//
// static/learn.js imports this module only when the browser has WebGL and
// Save-Data is off. The canvas is decoration over the real controls: the
// exercise list and the buttons on each page carry every state and action,
// and the canvas is hidden from assistive technology.
//
// Tile states: locked (low, dim), open (tool colour; the next one pulses),
// self (silver: "I did it"), verified (gold, with a badge: the pasted line
// matched). Each exercise has a small moment, played once when it is
// finished, under two seconds:
//   meld  (fuse)      two component blocks slide together into one
//   loom  (optimize)  the block compacts
//   synth (transcode) the block lands on a chip
// With opts.motion false (prefers-reduced-motion) nothing animates: a state
// change draws one still frame of the end state.

const TOOL = { meld: '#7c8cff', loom: '#2dd4bf', synth: '#c084fc' };
const SILVER = '#c3c9d6';
const GOLD = '#f5c542';
const MOMENT_S = 1.6;
const HEIGHT = { locked: 0.3, open: 0.55, self: 0.7, verified: 0.85 };

const ease = (f) => (f < 0 ? 0 : f > 1 ? 1 : 1 - Math.pow(1 - f, 3));
const easeIn = (f) => (f < 0 ? 0 : f > 1 ? 1 : f * f);
// Overshoot to about 1.15, then settle at 1.
const pop = (f) => (f <= 0 ? 0 : f >= 1 ? 1 : 1 + 2.2 * Math.pow(f - 1, 3) + 1.2 * Math.pow(f - 1, 2));
const clamp01 = (f) => Math.max(0, Math.min(1, f));

/**
 * Depth along `after` (longest chain of prerequisites), then rank within a
 * depth in the given order. Pure; exported for the state test.
 * nodes: [{id, after: [ids]}]  ->  {id: [q, r]} axial hex coordinates
 */
export function layout(nodes) {
  const byId = {};
  nodes.forEach((n) => { byId[n.id] = n; });
  const depth = {};
  const seen = {};
  function d(id) {
    if (depth[id] !== undefined) return depth[id];
    if (seen[id]) return 0;   // a cycle: docs-pins check fails it; draw flat
    seen[id] = true;
    let v = 0;
    (byId[id].after || []).forEach((a) => { if (byId[a]) v = Math.max(v, d(a) + 1); });
    depth[id] = v;
    return v;
  }
  const cols = {};
  nodes.forEach((n) => { const k = d(n.id); (cols[k] = cols[k] || []).push(n.id); });
  const out = {};
  Object.keys(cols).forEach((k) => {
    const q = Number(k);
    // A zigzag that climbs one row every second step; siblings stack on r,
    // and (q, r) and (q, r + 1) are neighbours, so the trail stays a honeycomb.
    const base = -Math.floor(q / 2);
    cols[k].forEach((id, i) => { out[id] = [q, base + i]; });
  });
  return out;
}

/**
 * Build the trail into `host` (an element with a size).
 * opts.kit      static/hex-kit.js
 * opts.nodes    [{id, after, repo}] in the site's order
 * opts.current  id of the exercise this page is about (raised and ringed)
 * opts.motion   false: no animation, still frames only
 * opts.onPick(id), opts.onHover(id|null)
 * Returns {canvas, setStates({id: state}, playId), setHover(id), setVisible(b), dispose()}.
 */
export function createTrail(T, host, opts) {
  const K = opts.kit;
  const PAL = K.PAL;
  const motion = opts.motion !== false;
  const nodes = opts.nodes || [];
  const pos = layout(nodes);

  const canvas = document.createElement('canvas');
  canvas.className = 'learn-trail__canvas';
  canvas.setAttribute('aria-hidden', 'true');
  const renderer = new T.WebGLRenderer({ canvas, antialias: true, alpha: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.setClearColor(0x000000, 0);
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = T.PCFShadowMap;

  const scene = new T.Scene();
  const cam = new T.OrthographicCamera(-5, 5, 5, -5, -100, 200);
  scene.add(new T.HemisphereLight(0xffffff, 0x223044, 2.4));
  const sun = new T.DirectionalLight(0xffffff, 3.0);
  sun.position.set(8, 16, 6);
  sun.castShadow = true;
  sun.shadow.mapSize.set(1024, 1024);
  scene.add(sun);
  scene.add(sun.target);

  const C = (hex) => new T.Color(hex);
  const R = 1.0;
  const geo = K.hexGeometry(T, R);
  const box = (w, h, d, color, o) => {
    const m = new T.Mesh(new T.BoxGeometry(w, h, d), new T.MeshStandardMaterial(Object.assign({ color, roughness: 0.55, metalness: 0.1, flatShading: true }, o || {})));
    m.geometry.translate(0, h / 2, 0);
    m.castShadow = m.receiveShadow = true;
    return m;
  };

  // ---- the honeycomb: trail tiles plus a ring of low cells around them ----
  const world = new T.Group();
  scene.add(world);
  const taken = {};
  Object.keys(pos).forEach((id) => { taken[pos[id].join(',')] = id; });
  const NB = [[1, 0], [1, -1], [0, -1], [-1, 0], [-1, 1], [0, 1]];
  const plateM = new T.MeshStandardMaterial({ color: C(PAL.bg).lerp(C(0x2a3043), 0.7), roughness: 0.9, metalness: 0.1, flatShading: true });
  const filled = {};
  Object.keys(pos).forEach((id) => {
    NB.forEach(([dq, dr]) => {
      const q = pos[id][0] + dq, r = pos[id][1] + dr, key = q + ',' + r;
      if (taken[key] || filled[key]) return;
      filled[key] = true;
      const [x, z] = K.axial(q, r, R);
      world.add(K.hexTile(T, geo, plateM, 0.14, x, z, C(0x3d4258), 0.6));
    });
  });

  // ---- one tile per exercise, with its props ----
  const tiles = {};
  const list = [];
  nodes.forEach((n) => {
    const [x, z] = K.axial(pos[n.id][0], pos[n.id][1], R);
    const tool = C(TOOL[n.repo] || PAL.fac);
    const m = new T.MeshStandardMaterial({ color: tool.clone(), roughness: 0.5, metalness: 0.2, flatShading: true, emissive: tool.clone(), emissiveIntensity: 0 });
    const tile = K.hexTile(T, geo, m, HEIGHT.open, x, z, tool.clone().lerp(C(0xffffff), 0.3), 0.8);
    tile.userData.id = n.id;
    world.add(tile);
    const props = new T.Group();
    props.position.set(x, HEIGHT.open, z);
    world.add(props);
    const t = {
      id: n.id, repo: n.repo, tool, tile, m, props, x, z,
      state: 'open', h: HEIGHT.open, f: 0, badgeF: 0, hover: 0, next: false,
      pose: buildProps(n.repo, props, tool),
      badge: buildBadge(),
    };
    t.badge.position.set(x, 0, z);
    world.add(t.badge);
    tiles[n.id] = t;
    list.push(t);
  });

  // The page's own exercise: a thin ring floating over its tile.
  let ring = null;
  if (opts.current && tiles[opts.current]) {
    ring = new T.Mesh(new T.TorusGeometry(0.92, 0.04, 6, 6), new T.MeshBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.85 }));
    ring.rotation.x = Math.PI / 2;
    ring.rotation.z = Math.PI / 6;
    world.add(ring);
  }

  // Paths along `after`: a low bar from each prerequisite to its follower.
  const bars = [];
  nodes.forEach((n) => {
    (n.after || []).forEach((a) => {
      if (!tiles[a]) return;
      const A = tiles[a], B = tiles[n.id];
      const len = Math.hypot(B.x - A.x, B.z - A.z);
      const bar = box(0.16, 0.06, len, 0x3b4256, { roughness: 0.4, metalness: 0.6 });
      bar.position.set((A.x + B.x) / 2, 0, (A.z + B.z) / 2);
      bar.rotation.y = Math.atan2(B.x - A.x, B.z - A.z);
      world.add(bar);
      bars.push({ bar, from: A, to: B });
    });
  });

  function buildBadge() {
    const g = new T.Group();
    const goldM = new T.MeshStandardMaterial({ color: GOLD, metalness: 0.85, roughness: 0.25, emissive: C(GOLD), emissiveIntensity: 0.25, flatShading: true });
    const coin = new T.Mesh(new T.CylinderGeometry(0.34, 0.34, 0.08, 6), goldM);
    coin.rotation.x = Math.PI / 2;
    coin.castShadow = true;
    g.add(coin);
    const tickM = new T.MeshBasicMaterial({ color: 0x1a1d27 });
    const t1 = new T.Mesh(new T.BoxGeometry(0.26, 0.06, 0.1), tickM);
    t1.position.set(0.05, -0.02, 0.03);
    t1.rotation.z = 0.8;
    const t2 = new T.Mesh(new T.BoxGeometry(0.13, 0.06, 0.1), tickM);
    t2.position.set(-0.09, -0.05, 0.03);
    t2.rotation.z = -0.8;
    g.add(t1, t2);
    g.visible = false;
    return g;
  }

  // Props for one exercise; returns pose(f), f = 0 (not done) .. 1 (done).
  function buildProps(repo, g, tool) {
    const light = tool.clone().lerp(C(0xffffff), 0.45);
    if (repo === 'meld') {
      // fuse: a consumer and a provider block slide together into one.
      const a = box(0.36, 0.36, 0.36, light);
      const b = box(0.36, 0.36, 0.36, tool.clone().lerp(C(0x000000), 0.15));
      const one = box(0.5, 0.42, 0.5, tool.clone().lerp(C(0xffffff), 0.2), { emissive: tool.clone(), emissiveIntensity: 0.15 });
      g.add(a, b, one);
      return (f) => {
        const s = ease(f / 0.55);
        a.position.x = -0.34 * (1 - s);
        b.position.x = 0.34 * (1 - s);
        a.visible = b.visible = f < 0.6;
        one.visible = f >= 0.55;
        one.scale.setScalar(Math.max(0.001, pop((f - 0.55) / 0.45)));
      };
    }
    if (repo === 'loom') {
      // optimize: a loose, wide block compacts into a small dense one.
      const blk = box(0.62, 0.5, 0.62, light, { transparent: true, opacity: 0.9 });
      g.add(blk);
      const from = light.clone(), to = tool.clone().lerp(C(0x000000), 0.1);
      return (f) => {
        const s = ease(f);
        const squash = f > 0 && f < 1 ? Math.sin(f * Math.PI * 2) * 0.12 * (1 - f) : 0;
        const w = 1 - 0.32 * s;
        blk.scale.set(w + squash, (1 - 0.3 * s) - squash, w + squash);
        blk.material.color.copy(from).lerp(to, s);
        blk.material.opacity = 0.9 + 0.1 * s;
      };
    }
    if (repo === 'synth') {
      // transcode: the block drops onto a chip with gold pins.
      const chip = box(0.8, 0.07, 0.8, 0x23283a, { metalness: 0.6, roughness: 0.35 });
      g.add(chip);
      const pinM = { metalness: 0.9, roughness: 0.3 };
      for (let i = 0; i < 4; i++) {
        const o = -0.27 + i * 0.18;
        [[o, 0.44], [o, -0.44]].forEach(([px, pz]) => {
          const p = box(0.07, 0.03, 0.1, GOLD, pinM);
          p.position.set(px, 0, pz);
          g.add(p);
          const q = box(0.1, 0.03, 0.07, GOLD, pinM);
          q.position.set(pz, 0, px);
          g.add(q);
        });
      }
      const blk = box(0.4, 0.3, 0.4, light);
      g.add(blk);
      return (f) => {
        const fall = easeIn(f / 0.7);
        const bounce = f > 0.7 ? Math.sin(clamp01((f - 0.7) / 0.3) * Math.PI) * 0.1 : 0;
        blk.position.y = 0.07 + 0.95 * (1 - fall) + bounce;
        blk.rotation.y = (1 - ease(f)) * 0.9;
      };
    }
    // Any other tool: one block that settles.
    const blk = box(0.42, 0.42, 0.42, light);
    g.add(blk);
    return (f) => { blk.position.y = 0.4 * (1 - ease(f)); };
  }

  // ---- state, drawing ----
  const silverC = C(SILVER), goldC = C(GOLD), lockedC = C(PAL.bg).lerp(C(0x4a5068), 0.55);
  function colorFor(t, state) {
    if (state === 'verified') return goldC;
    if (state === 'self') return silverC;
    if (state === 'locked') return lockedC;
    return t.tool;
  }
  function apply(t, state, f, mix) {
    // mix: 0..1 from the old look (t.state) to the new one (state)
    const h0 = HEIGHT[t.state] || HEIGHT.open, h1 = HEIGHT[state] || HEIGHT.open;
    const h = h0 + (h1 - h0) * mix + t.hover * 0.18 + (opts.current === t.id ? 0.12 : 0);
    t.tile.scale.y = h;
    t.tile.position.y = h / 2;
    t.props.position.y = h;
    t.m.color.copy(colorFor(t, t.state)).lerp(colorFor(t, state), mix);
    // Low metalness: with no environment map a high value renders dark.
    const metal = state === 'self' || state === 'verified' ? 0.4 : state === 'locked' ? 0.05 : 0.2;
    t.m.metalness = t.m.metalness + (metal - t.m.metalness) * mix;
    t.m.roughness = state === 'self' || state === 'verified' ? 0.3 : 0.55;
    t.m.emissive.copy(state === 'verified' ? goldC : t.tool);
    t.props.visible = state !== 'locked';
    t.pose(f);
    t.h = h;
  }
  function placeBadge(t, g, s) {
    t.badge.visible = g > 0;
    t.badge.scale.setScalar(Math.max(0.001, pop(g)));
    t.badge.position.y = t.h + 1.05 + s;
    // Face the viewer (an object's lookAt turns its +z, the coin's face),
    // with one spin while it pops in.
    t.badge.lookAt(cam.position.x, t.badge.position.y, cam.position.z);
    if (g < 1) t.badge.rotateY((1 - g) * Math.PI * 2);
  }

  let playing = null;   // {t, to, start}
  let clock = 0, raf = 0, last = 0, visible = true;

  function draw(now) {
    list.forEach((t) => {
      if (playing && playing.t === t) return;
      apply(t, t.state, t.state === 'self' || t.state === 'verified' ? 1 : 0, 1);
      const pulse = motion && t.next ? (Math.sin(clock * 3) * 0.5 + 0.5) : 0.5;
      t.m.emissiveIntensity = t.state === 'open' ? (t.next ? 0.12 + pulse * 0.35 : 0.06) : t.state === 'verified' ? 0.18 : 0;
      placeBadge(t, t.state === 'verified' ? 1 : 0, motion ? Math.sin(clock * 1.6 + t.x) * 0.06 : 0);
    });
    if (playing) {
      const p = playing, t = p.t;
      const f = clamp01((now - p.start) / (MOMENT_S * 1000));
      apply(t, p.to, f, ease(f / 0.5));
      t.m.emissiveIntensity = 0.1 + Math.sin(f * Math.PI) * 0.5;
      placeBadge(t, p.to === 'verified' ? clamp01((f - 0.55) / 0.45) : 0, 0);
      if (f >= 1) { t.state = p.to; playing = null; }
    }
    bars.forEach((b) => {
      const done = b.from.state === 'self' || b.from.state === 'verified';
      b.bar.material.color.set(done ? (b.from.state === 'verified' ? GOLD : SILVER) : 0x3b4256);
      b.bar.position.y = Math.min(b.from.h, b.to.h) - 0.05;
    });
    if (ring) {
      const t = tiles[opts.current];
      ring.position.set(t.x, t.h + 0.03, t.z);
    }
    renderer.render(scene, cam);
  }

  function needsLoop() {
    return motion && visible && (playing || list.some((t) => t.next || t.state === 'verified'));
  }
  function loop(ts) {
    raf = 0;
    const dt = Math.min(0.05, last ? (ts - last) / 1000 : 0);
    last = ts;
    clock += dt;
    draw(ts);
    if (needsLoop()) raf = requestAnimationFrame(loop);
  }
  function kick() {
    if (!raf && needsLoop()) { last = 0; raf = requestAnimationFrame(loop); }
    else if (!raf) draw(performance.now());
  }

  // ---- camera ----
  function fit() {
    const w = host.clientWidth || 1, h = host.clientHeight || 1, aspect = w / h;
    // Bounds of the honeycomb, seen from the camera's direction.
    cam.position.set(14, 16, 14);
    let cx = 0, cz = 0;
    list.forEach((t) => { cx += t.x; cz += t.z; });
    if (list.length) { cx /= list.length; cz /= list.length; }
    cam.position.x += cx;
    cam.position.z += cz;
    cam.lookAt(cx, 0.4, cz);
    cam.updateMatrixWorld();
    sun.position.set(cx + 8, 16, cz + 6);
    sun.target.position.set(cx, 0, cz);
    const v = new T.Vector3();
    let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
    world.children.forEach((o) => {
      [0, 1.9].forEach((y) => {
        v.set(o.position.x, y, o.position.z).applyMatrix4(cam.matrixWorldInverse);
        minX = Math.min(minX, v.x - 1.1); maxX = Math.max(maxX, v.x + 1.1);
        minY = Math.min(minY, v.y - 0.8); maxY = Math.max(maxY, v.y + 0.6);
      });
    });
    const bw = maxX - minX, bh = maxY - minY, mx = (minX + maxX) / 2, my = (minY + maxY) / 2;
    const half = Math.max(bh / 2, bw / 2 / aspect);
    cam.left = mx - half * aspect; cam.right = mx + half * aspect;
    cam.top = my + half; cam.bottom = my - half;
    cam.updateProjectionMatrix();
    renderer.setSize(w, h, false);
    const sc = sun.shadow.camera;
    Object.assign(sc, { left: -half * 2, right: half * 2, top: half * 2, bottom: -half * 2, near: 1, far: 60 });
    sc.updateProjectionMatrix();
  }

  // ---- pointer: hover lifts a tile, click goes to its exercise ----
  const ray = new T.Raycaster(), mouse = new T.Vector2();
  const tileMeshes = list.map((t) => t.tile);
  let hoverId = null;
  function setHover(id) {
    hoverId = id && tiles[id] ? id : null;
    list.forEach((t) => { t.hover = t.id === hoverId ? 1 : 0; });
    kick();
  }
  canvas.addEventListener('pointermove', (e) => {
    const r = canvas.getBoundingClientRect();
    mouse.set(((e.clientX - r.left) / r.width) * 2 - 1, -((e.clientY - r.top) / r.height) * 2 + 1);
    ray.setFromCamera(mouse, cam);
    const hit = ray.intersectObjects(tileMeshes, false)[0];
    const id = hit ? hit.object.userData.id : null;
    canvas.style.cursor = id ? 'pointer' : 'default';
    if (id !== hoverId) {
      setHover(id);
      if (opts.onHover) opts.onHover(id);
    }
  });
  canvas.addEventListener('pointerleave', () => { setHover(null); if (opts.onHover) opts.onHover(null); });
  canvas.addEventListener('click', () => { if (hoverId && opts.onPick) opts.onPick(hoverId); });

  host.appendChild(canvas);
  fit();
  const onResize = () => { fit(); kick(); };
  window.addEventListener('resize', onResize);

  /**
   * states: {id: 'locked'|'open'|'self'|'verified'}, plus next: id of the
   * exercise to pulse. playId: the exercise just finished, whose moment plays
   * (a still frame of its end state without motion).
   */
  function setStates(states, next, playId) {
    list.forEach((t) => {
      const s = states[t.id] || 'open';
      t.next = t.id === next;
      if (t.id === playId && motion && s !== t.state && (s === 'self' || s === 'verified')) {
        playing = { t, to: s, start: performance.now() };
      } else if (!(playing && playing.t === t)) {
        t.state = s;
      }
    });
    kick();
  }

  return {
    canvas,
    setStates,
    setHover,
    setVisible(b) {
      visible = !!b;
      if (!visible && raf) { cancelAnimationFrame(raf); raf = 0; }
      kick();
    },
    dispose() {
      if (raf) cancelAnimationFrame(raf);
      window.removeEventListener('resize', onResize);
      renderer.dispose();
    },
  };
}
