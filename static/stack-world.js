// The products page's stack: the same hex world as the home page, built as
// layers. gale and gust are the walled base, relay's stream layer floats
// above it, and on top stand three systems: falcon (relay's drone), wohl (the
// house) and warte (the factory's control tower). jess, the hardware board
// beside the stack, is wired up to falcon, and a dashed blueprint cage around
// every layer is the spar model.
//
// One packet travels the stack: telemetry leaves falcon, rides relay's stream
// ring, drops through relay's port into gale, and a command comes back up the
// same way. It is an illustration of the path, not a measurement.
//
// Like static/home-world.js, this module is never in the first view:
// static/stack.js imports it after first paint, only when the figure is on
// screen, the reader has not asked for reduced motion, Save-Data is off and
// WebGL works. Everyone else keeps the poster image (static/img/products/),
// which scripts/render-home-poster.sh renders from this module in poster
// mode. Rendering stops while the figure is off screen or the tab is hidden.

/**
 * Build the stack into `host` (an element with a size).
 * opts.kit      static/hex-kit.js, imported by the caller from its
 *               cache-busted URL
 * opts.labels   map of part key -> element to keep positioned over the scene
 * opts.onHover(k) called with the part under the pointer (or null)
 * opts.onPick(k)  called when a part is clicked
 * opts.poster   true: render one still frame and stop
 * Returns {canvas, setHover(k), setPaused(b), setVisible(b),
 *   labelPositions(), dispose()}.
 */
export function createStack(T, host, opts) {
  opts = opts || {};
  const K = opts.kit;
  const { PAL, axial, hexGeometry, hexTile, shapes, drone, fortress, house } = K;
  const poster = !!opts.poster;

  const canvas = document.createElement('canvas');
  canvas.className = 'stk__canvas';
  const renderer = new T.WebGLRenderer({ canvas, antialias: true, alpha: true, preserveDrawingBuffer: poster });
  renderer.setPixelRatio(poster ? 1 : Math.min(window.devicePixelRatio || 1, 2));
  renderer.setClearColor(0x000000, 0);
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = T.PCFShadowMap;

  const scene = new T.Scene();
  const cam = new T.OrthographicCamera(-10, 10, 10, -10, -200, 400);
  scene.add(new T.HemisphereLight(0xffffff, 0x223044, 2.4));
  const sun = new T.DirectionalLight(0xffffff, 3.0);
  sun.position.set(14, 34, 18);
  sun.castShadow = true;
  sun.shadow.mapSize.set(1024, 1024);
  Object.assign(sun.shadow.camera, { left: -16, right: 16, top: 16, bottom: -16, near: 1, far: 100 });
  scene.add(sun);

  const C = (hex) => new T.Color(hex);
  const GALE = C(PAL.warn).lerp(C(0x9a6bff), 0.6).getHex();
  const COL = {
    gale: GALE, relay: PAL.prod, falcon: 0x22d3ee, wohl: PAL.warn,
    warte: PAL.fac, jess: 0x16a34a, spar: 0x60a5fa,
  };

  // Each part is a group with its own materials, so one can be lifted and
  // the others dimmed without touching a shared material.
  const parts = {};
  function part(k) {
    const g = new T.Group();
    g.userData = { k, lift: 0, dim: 0 };
    scene.add(g);
    parts[k] = { g, S: shapes(T), y0: 0 };
    return parts[k];
  }

  // A hex plateau of tiles of circumradius `size`, centred on c, with tile
  // heights and colours from `style(q, r, dist)`. `skip(x, z)` leaves a hole.
  function plateau(P, c, radius, size, y, style, skip) {
    const geo = hexGeometry(T, size);
    const tiles = [];
    const n = Math.ceil(radius / size) + 1;
    for (let q = -n; q <= n; q++) {
      for (let r = -n; r <= n; r++) {
        const [dx, dz] = axial(q, r, size), d = Math.hypot(dx, dz);
        if (d > radius) continue;
        const x = c[0] + dx, z = c[1] + dz;
        if (skip && skip(x, z)) continue;
        const st = style(q, r, d);
        const m = new T.MeshStandardMaterial({ color: st.color, roughness: st.rough == null ? 0.8 : st.rough, metalness: st.metal || 0, flatShading: true });
        const t = hexTile(T, geo, m, st.h, x, z, st.edge, st.edgeOp);
        t.position.y += y;
        P.g.add(t);
        tiles.push(t);
      }
    }
    return tiles;
  }
  const wave = (q, r, a, b) => Math.sin(q * a + r * b) * 0.5 + 0.5;

  // ---- gale and gust: the walled base ----
  const BASE = { c: [0, 0], r: 6.2, top: 1.0 };
  const RELAY = { c: [-1.6, -1.6], r: 4.2, y: 3.6, h: 0.5 };
  const PORT = [0.7, 0.7];   // where relay's port sits over gale's courtyard
  const pG = part('gale');
  plateau(pG, BASE.c, BASE.r, 1, 0, (q, r, d) => {
    const rim = d > BASE.r - 1.2;
    if (rim) {
      return { h: BASE.top + ((q - r) % 2 === 0 ? 0.32 : 0.16), color: C(0x5d5878).lerp(C(GALE), 0.18 + wave(q, r, 1.7, 0.9) * 0.08), edge: C(GALE), edgeOp: 0.55, rough: 0.6 };
    }
    return { h: BASE.top, color: C(0x2a2440).lerp(C(GALE), 0.22 + wave(q, r, 3.1, 2.3) * 0.12), edge: C(GALE), edgeOp: 0.45 };
  });
  for (let i = 0; i < 6; i++) {
    const a = Math.PI / 6 + i * Math.PI / 3, x = Math.cos(a) * (BASE.r - 0.5), z = Math.sin(a) * (BASE.r - 0.5);
    pG.g.add(pG.S.cyl(0.42, 0.52, 2.0, 6, pG.S.mat('tower', 0x9aa1b6), x, 0, z));
    pG.g.add(pG.S.cyl(0.5, 0.5, 0.16, 6, pG.S.mat('cap', GALE, { emissive: C(GALE), emissiveIntensity: 0.5 }), x, 2.0, z));
  }
  const fort = fortress(T, pG.S, PAL);
  fort.group.position.set(PORT[0], BASE.top, PORT[1]);
  fort.group.scale.setScalar(1.15);
  pG.g.add(fort.group);
  // gust, the mini-OS: a small core with three glowing rings, beside the fortress
  const gust = new T.Group();
  gust.add(pG.S.cyl(0.38, 0.46, 1.1, 6, pG.S.mat('gust', C(GALE).lerp(C(0xffffff), 0.25)), 0, 0, 0));
  const gustRings = [0.3, 0.6, 0.9].map((y) => {
    const m = new T.MeshStandardMaterial({ color: GALE, emissive: C(GALE), emissiveIntensity: 0.7 });
    const ring = new T.Mesh(new T.TorusGeometry(0.5, 0.05, 6, 24), m);
    ring.rotation.x = Math.PI / 2;
    ring.position.y = y;
    gust.add(ring);
    return m;
  });
  gust.position.set(-2.3, BASE.top, 3.6);
  pG.g.add(gust);

  // ---- relay: the stream layer, with its ring, components and a dish ----
  const pR = part('relay');
  const portTile = { x: 0, z: 0, d: 1e9 };
  // Find the relay tile nearest the port, and leave it out: the hole the
  // packet drops through.
  for (let q = -6; q <= 6; q++) {
    for (let r = -6; r <= 6; r++) {
      const [dx, dz] = axial(q, r, 1), x = RELAY.c[0] + dx, z = RELAY.c[1] + dz;
      const d = Math.hypot(x - PORT[0], z - PORT[1]);
      if (Math.hypot(dx, dz) <= RELAY.r && d < portTile.d) Object.assign(portTile, { x, z, d });
    }
  }
  plateau(pR, RELAY.c, RELAY.r, 1, RELAY.y, (q, r) => ({
    h: RELAY.h,
    color: C(0x1f6b5e).lerp(C(PAL.prod), 0.25 + wave(q, r, 3.1, 2.3) * 0.2),
    edge: C(0x0c3a33), edgeOp: 0.5, rough: 0.9,
  }), (x, z) => x === portTile.x && z === portTile.z);
  const RTOP = RELAY.y + RELAY.h;
  const ringR = 2.5;
  const ringPts = [];
  for (let i = 0; i < 64; i++) {
    const a = i / 64 * Math.PI * 2;
    ringPts.push(new T.Vector3(RELAY.c[0] + Math.cos(a) * ringR, RTOP + 0.14, RELAY.c[1] + Math.sin(a) * ringR));
  }
  const ring = new T.CatmullRomCurve3(ringPts, true);
  const belt = new T.Mesh(new T.TubeGeometry(ring, 128, 0.13, 6, true), pR.S.mat('belt', 0x3b4256, { roughness: 0.5 }));
  belt.castShadow = belt.receiveShadow = true;
  pR.g.add(belt);
  const streamM = pR.S.mat('item', 0xe8ebf4, { emissive: C(PAL.prod), emissiveIntensity: 0.35 });
  const items = [];
  for (let i = 0; i < 14; i++) {
    const o = pR.S.box(0.22, 0.16, 0.22, streamM, 0, 0, 0);
    o.userData.u = i / 14;
    pR.g.add(o);
    items.push(o);
  }
  // the components inside the ring: cFS-style apps as typed blocks
  const appM = pR.S.mat('app', C(0xe8ebf4).lerp(C(PAL.prod), 0.3));
  for (let i = 0; i < 5; i++) {
    const a = i / 5 * Math.PI * 2 + 0.4;
    pR.g.add(pR.S.box(0.55, 0.35 + (i % 2) * 0.2, 0.55, appM, RELAY.c[0] + Math.cos(a) * 1.2, RTOP, RELAY.c[1] + Math.sin(a) * 1.2));
  }
  // a CCSDS ground link: a dish on a post at the rim
  const dish = new T.Group();
  dish.add(pR.S.cyl(0.06, 0.08, 0.7, 6, pR.S.mat('post', 0x9aa1b6), 0, 0, 0));
  const bowl = new T.Mesh(new T.SphereGeometry(0.45, 16, 8, 0, Math.PI * 2, 0, Math.PI / 2.6), pR.S.mat('dish', 0xd9dde8, { side: T.DoubleSide }));
  bowl.position.y = 0.95;
  bowl.rotation.x = Math.PI * 0.8;
  bowl.castShadow = true;
  dish.add(bowl);
  dish.scale.setScalar(1.5);
  dish.position.set(RELAY.c[0] - 2.4, RTOP, RELAY.c[1] + 2.4);
  pR.g.add(dish);
  // the shaft from relay's port down into gale's courtyard
  const shaftTop = new T.Vector3(portTile.x, RELAY.y, portTile.z);
  const shaftBot = new T.Vector3(PORT[0], BASE.top + 0.3, PORT[1]);
  const shaft = new T.Mesh(new T.CylinderGeometry(0.32, 0.32, shaftTop.y - shaftBot.y, 12, 1, true),
    new T.MeshBasicMaterial({ color: PAL.prod, transparent: true, opacity: 0.22, side: T.DoubleSide, depthWrite: false }));
  shaft.position.set((shaftTop.x + shaftBot.x) / 2, (shaftTop.y + shaftBot.y) / 2, (shaftTop.z + shaftBot.z) / 2);
  pR.g.add(shaft);
  // three slim pillars carry relay on gale
  [0.9, 2.95, 5.0].forEach((a) => {
    const x = RELAY.c[0] + Math.cos(a) * 3.2, z = RELAY.c[1] + Math.sin(a) * 3.2;
    pR.g.add(pR.S.cyl(0.14, 0.18, RELAY.y - BASE.top, 6, pR.S.mat('pillar', 0x5d6478, { metalness: 0.5, roughness: 0.4 }), x, BASE.top, z));
  });

  // ---- the three systems on top, on their own pads ----
  const TOP = { y: 6.8, h: 0.35, size: 0.8, r: 1.5 };
  const right = new T.Vector3(1, 0, -1).normalize();
  const tc = [RELAY.c[0] - 1.2, RELAY.c[1] - 1.2], sep = 3.9;
  const pads = {
    warte: [tc[0] - right.x * sep, tc[1] - right.z * sep],
    wohl: [tc[0], tc[1]],
    falcon: [tc[0] + right.x * sep, tc[1] + right.z * sep],
  };
  const PTOP = TOP.y + TOP.h;
  function pad(k, tint) {
    const P = part(k);
    plateau(P, pads[k], TOP.r, TOP.size, TOP.y, (q, r) => ({
      h: TOP.h, color: C(tint).lerp(C(COL[k]), 0.3 + wave(q, r, 2.1, 1.3) * 0.15), edge: C(COL[k]), edgeOp: 0.7,
    }));
    // a stalk down to relay (or past its rim, to gale)
    const [x, z] = pads[k];
    const onRelay = Math.hypot(x - RELAY.c[0], z - RELAY.c[1]) < RELAY.r - 0.5;
    const foot = onRelay ? RTOP : BASE.top;
    P.g.add(P.S.cyl(0.12, 0.16, TOP.y - foot, 6, P.S.mat('stalk', 0x5d6478, { metalness: 0.5, roughness: 0.4 }), x, foot, z));
    return P;
  }

  // falcon: relay's flight stack, the drone over a landing pad
  const pF = pad('falcon', 0x1b3b4a);
  const [fx, fz] = pads.falcon;
  pF.g.add(pF.S.cyl(0.85, 0.85, 0.05, 32, pF.S.mat('pad', 0x2a3043), fx, PTOP, fz));
  [[-0.18, 0, 0.07, 0.5], [0.18, 0, 0.07, 0.5], [0, 0, 0.36, 0.07]].forEach(([dx, dz, w, d]) => pF.g.add(pF.S.box(w, 0.012, d, pF.S.mat('mark', 0xffffff), fx + dx, PTOP + 0.05, fz + dz)));
  const dr = drone(T, pF.S, COL.falcon);
  dr.group.scale.setScalar(1.5);
  const droneY = PTOP + 1.3;
  dr.group.position.set(fx, droneY, fz);
  pF.g.add(dr.group);

  // wohl: the house, with its radio rings
  const pW = pad('wohl', 0x3a3020);
  const hs = house(T, pW.S, PAL, COL.wohl);
  hs.group.position.set(pads.wohl[0], PTOP, pads.wohl[1]);
  hs.group.rotation.y = Math.PI / 4;
  pW.g.add(hs.group);

  // warte: the factory's control tower, a shaft with a glazed cab and a beacon
  const pT = pad('warte', 0x23283a);
  const [tx, tz] = pads.warte;
  pT.g.add(pT.S.cyl(0.32, 0.42, 1.7, 8, pT.S.mat('tw', C(PAL.fac).lerp(C(0xffffff), 0.35)), tx, PTOP, tz));
  const glassM = pT.S.mat('glass', 0xbfe3ff, { emissive: C(PAL.fac), emissiveIntensity: 0.6, metalness: 0.3, roughness: 0.2 });
  pT.g.add(pT.S.cyl(0.78, 0.6, 0.55, 8, glassM, tx, PTOP + 1.7, tz));
  pT.g.add(pT.S.cyl(0.86, 0.86, 0.1, 8, pT.S.mat('roof', 0x2a3043), tx, PTOP + 2.25, tz));
  const beacon = new T.Group();
  beacon.add(pT.S.box(1.1, 0.06, 0.12, pT.S.mat('radar', 0xd9dde8), 0, 0, 0));
  beacon.add(pT.S.cyl(0.08, 0.08, 0.18, 6, pT.S.mat('lamp', 0xffd27a, { emissive: 0xffb13b, emissiveIntensity: 1 }), 0, 0.06, 0));
  beacon.position.set(tx, PTOP + 2.42, tz);
  pT.g.add(beacon);

  // ---- jess: the hardware board beside the stack, wired up to falcon ----
  const pJ = part('jess');
  const bx = fx + right.x * 3.2 + 1.4, bz = fz + right.z * 3.2 + 1.4, by = 0;
  pJ.g.add(pJ.S.box(2.6, 0.12, 1.8, pJ.S.mat('pcb', 0x14532d, { roughness: 0.6 }), bx, by, bz));
  pJ.g.add(pJ.S.box(0.75, 0.14, 0.75, pJ.S.mat('mcu', 0x1f2230, { roughness: 0.4, metalness: 0.4 }), bx - 0.3, by + 0.12, bz));
  [[0.75, -0.45, 0.4, 0.3], [0.75, 0.4, 0.3, 0.4], [-1.0, -0.55, 0.3, 0.25]].forEach(([dx, dz, w, d]) => pJ.g.add(pJ.S.box(w, 0.1, d, pJ.S.mat('chip', 0x2a2f42), bx + dx, by + 0.12, bz + dz)));
  for (let i = 0; i < 8; i++) pJ.g.add(pJ.S.box(0.07, 0.18, 0.07, pJ.S.mat('pin', 0xd4a72c, { metalness: 0.8, roughness: 0.3 }), bx - 1.15 + i * 0.12, by + 0.12, bz + 0.75));
  const ledM = pJ.S.mat('led', 0x4ade80, { emissive: 0x4ade80, emissiveIntensity: 1 });
  pJ.g.add(pJ.S.box(0.1, 0.08, 0.1, ledM, bx + 1.05, by + 0.12, bz + 0.7));
  const cable = new T.CatmullRomCurve3([
    new T.Vector3(bx - 0.3, by + 0.3, bz),
    new T.Vector3(bx - 0.8, by + 3.0, bz - 0.4),
    new T.Vector3(fx + 0.6, TOP.y - 1.2, fz + 0.3),
    new T.Vector3(fx, TOP.y, fz),
  ]);
  pJ.g.add(new T.Mesh(new T.TubeGeometry(cable, 48, 0.05, 6, false), pJ.S.mat('cable', 0x4ade80, { emissive: 0x16a34a, emissiveIntensity: 0.4 })));

  // ---- spar: the blueprint cage, one dashed ring per layer, joined ----
  const pS = part('spar');
  const sparM = new T.LineDashedMaterial({ color: COL.spar, dashSize: 0.35, gapSize: 0.22, transparent: true, opacity: 0.75 });
  const cage = [
    { c: BASE.c, r: BASE.r + 1.0, y: BASE.top + 0.6 },
    { c: RELAY.c, r: RELAY.r + 1.1, y: RTOP + 0.15 },
    { c: tc, r: sep + TOP.r + 0.9, y: PTOP + 0.1 },
  ];
  const corners = cage.map((L) => {
    const pts = [];
    for (let i = 0; i <= 6; i++) {
      const a = i / 6 * Math.PI * 2 + Math.PI / 4;
      pts.push(new T.Vector3(L.c[0] + Math.cos(a) * L.r, L.y, L.c[1] + Math.sin(a) * L.r));
    }
    const line = new T.Line(new T.BufferGeometry().setFromPoints(pts), sparM);
    line.computeLineDistances();
    pS.g.add(line);
    return pts;
  });
  for (let l = 0; l < corners.length - 1; l++) {
    for (let i = 0; i < 6; i++) {
      const line = new T.Line(new T.BufferGeometry().setFromPoints([corners[l][i], corners[l + 1][i]]), sparM);
      line.computeLineDistances();
      pS.g.add(line);
    }
  }

  // ---- the packet: telemetry down, a command back up ----
  const ringAt = (x, z) => {
    let best = 0, bd = 1e9;
    for (let i = 0; i < 64; i++) {
      const p = ring.getPointAt(i / 64), d = (p.x - x) ** 2 + (p.z - z) ** 2;
      if (d < bd) { bd = d; best = i / 64; }
    }
    return best;
  };
  const uIn = ringAt(fx, fz), uOut = ringAt(shaftTop.x, shaftTop.z);
  const way = [new T.Vector3(fx, droneY - 0.2, fz), new T.Vector3(fx, TOP.y - 0.6, fz)];
  // along the ring the short way, from under falcon to over the port
  let du = uOut - uIn;
  if (du > 0.5) du -= 1;
  if (du < -0.5) du += 1;
  for (let i = 0; i <= 8; i++) way.push(ring.getPointAt((uIn + du * i / 8 + 1) % 1).clone().setY(RTOP + 0.4));
  way.push(new T.Vector3(shaftTop.x, RTOP + 0.3, shaftTop.z), new T.Vector3(shaftTop.x, RELAY.y - 0.2, shaftTop.z), shaftBot.clone());
  const route = new T.CatmullRomCurve3(way);
  const pkM = new T.MeshStandardMaterial({ color: COL.falcon, emissive: C(COL.falcon), emissiveIntensity: 1.1 });
  const pk = new T.Mesh(new T.OctahedronGeometry(0.34, 0), pkM);
  scene.add(pk);
  const trail = [];
  for (let i = 0; i < 6; i++) {
    const m = new T.MeshBasicMaterial({ color: COL.falcon, transparent: true, opacity: 0.5 - i * 0.07, depthWrite: false });
    const o = new T.Mesh(new T.BoxGeometry(0.2, 0.2, 0.2), m);
    scene.add(o);
    trail.push(o);
  }
  // one cycle: down (telemetry), a beat in gale, up (command), a beat at falcon
  const LEG = 4.2, BEAT = 0.8, CYCLE = 2 * (LEG + BEAT);
  const ease = (f) => f * f * (3 - 2 * f);
  function packetU(t) {
    const s = ((t % CYCLE) + CYCLE) % CYCLE;
    if (s < LEG) return { u: ease(s / LEG), up: false };
    if (s < LEG + BEAT) return { u: 1, up: false, beat: (s - LEG) / BEAT };
    if (s < 2 * LEG + BEAT) return { u: 1 - ease((s - LEG - BEAT) / LEG), up: true };
    return { u: 0, up: true, beat: (s - 2 * LEG - BEAT) / BEAT };
  }

  function animate(s, dt) {
    const p = packetU(s);
    const col = p.up ? PAL.warn : COL.falcon;
    route.getPointAt(Math.min(1, Math.max(0, p.u)), pk.position);
    pk.rotation.y = s * 2;
    pkM.color.set(col);
    pkM.emissive.set(col);
    trail.forEach((o, i) => {
      const v = packetU(s - (i + 1) * 0.06);
      route.getPointAt(Math.min(1, Math.max(0, v.u)), o.position);
      o.material.color.set(col);
      o.visible = !p.beat;
    });
    // the tenant that takes the packet in gale lights up while it is there
    const hit = p.u > 0.97 ? 1 : 0;
    fort.tenants.forEach((tn, i) => {
      tn.position.y = 0.25 + Math.abs(Math.sin(s * 2 + i)) * 0.1 + (i === 1 ? hit * 0.25 : 0);
    });
    gustRings.forEach((m, i) => { m.emissiveIntensity = 0.3 + (Math.sin(s * 2.4 - i * 0.9) * 0.5 + 0.5) * 0.9; });
    items.forEach((o) => {
      o.userData.u = (o.userData.u + dt * 0.05) % 1;
      ring.getPointAt(o.userData.u, o.position);
      o.position.y = RTOP + 0.22;
      o.rotation.y = -o.userData.u * Math.PI * 2;
    });
    dr.group.position.y = droneY + Math.sin(s * 1.6) * 0.12;
    dr.group.rotation.y = s * 0.25;
    dr.rotors.forEach((r) => { r.rotation.y += dt * 36; });
    hs.rooms.forEach((m, i) => { m.emissiveIntensity = 0.25 + (Math.sin(s * 0.9 + i * 1.7) * 0.5 + 0.5) * 0.8; });
    hs.signal.forEach((r, i) => { r.material.opacity = Math.max(0, 1 - ((s * 0.8 + i * 0.33) % 1)); });
    beacon.rotation.y = s * 1.4;
    ledM.emissiveIntensity = (Math.sin(s * 5) > 0) ? 1.2 : 0.15;
  }

  // ---- camera, labels, picking, tint ----
  const ANG0 = Math.PI * 0.25;
  let ang = ANG0, sway = !poster, paused = false, visible = true, hoverK = null, raf = 0, last = 0, clock = 0;
  const target = new T.Vector3(-0.8, 3.6, -0.8);
  function placeCam() {
    cam.position.set(target.x + Math.cos(ang) * 40, target.y + 30, target.z + Math.sin(ang) * 40);
    cam.lookAt(target);
  }
  // Fit the whole stack in the box at the front angle, from the corners of
  // every mesh's own bounds, with a little room above for the labels; the
  // same framing for every aspect ratio.
  const fitPts = [];
  scene.updateMatrixWorld(true);
  Object.keys(parts).forEach((k) => parts[k].g.traverse((o) => {
    if (!o.isMesh && !o.isLine) return;
    const b = new T.Box3().setFromObject(o);
    for (let i = 0; i < 8; i++) fitPts.push(new T.Vector3(i & 1 ? b.max.x : b.min.x, i & 2 ? b.max.y : b.min.y, i & 4 ? b.max.z : b.min.z));
  }));
  function fitCam() {
    const w = host.clientWidth || 1, h = host.clientHeight || 1, aspect = w / h;
    const save = ang;
    ang = ANG0;
    placeCam();
    cam.updateMatrixWorld();
    const inv = cam.matrixWorldInverse, v = new T.Vector3();
    let x0 = 1e9, x1 = -1e9, y0 = 1e9, y1 = -1e9;
    for (const p of fitPts) {
      v.copy(p).applyMatrix4(inv);
      x0 = Math.min(x0, v.x); x1 = Math.max(x1, v.x); y0 = Math.min(y0, v.y); y1 = Math.max(y1, v.y);
    }
    // shares of the box kept free: room for the labels above (a narrow box,
    // below its breakpoint, has its labels under the picture instead), air at the sides
    const top = aspect < 1.2 ? 0.04 : 0.15, side = 0.03;
    const hh = Math.max((y1 - y0) / (2 - 2 * top - side), (x1 - x0) / (2 - 2 * side) / aspect);
    const cx = (x0 + x1) / 2, cy = y0 - side * hh + hh;
    cam.left = cx - hh * aspect; cam.right = cx + hh * aspect;
    cam.bottom = cy - hh; cam.top = cy + hh;
    // centre the slack vertically, keeping the label room on top
    const slack = (2 * hh - (y1 - y0)) - (top + side) * 2 * hh;
    if (slack > 0) { cam.bottom -= slack / 2; cam.top -= slack / 2; }
    cam.updateProjectionMatrix();
    renderer.setSize(w, h, false);
    ang = save;
    placeCam();
  }

  // Where each label points. The label sits on the side its CSS says
  // (data-side on the link): above the point, or to its left or right.
  const out = (c, r, y) => new T.Vector3(c[0] + right.x * r, y, c[1] + right.z * r);
  const anchors = {
    gale: out(BASE.c, -(BASE.r + 0.2), BASE.top + 0.3),
    relay: out(RELAY.c, -(RELAY.r + 0.3), RTOP),
    warte: out(pads.warte, -(TOP.r + 1.1), PTOP),
    wohl: new T.Vector3(pads.wohl[0], PTOP + 2.1, pads.wohl[1]),
    falcon: out(pads.falcon, TOP.r + 0.6, PTOP),
    jess: new T.Vector3(bx + right.x * 2.2, by + 0.1, bz + right.z * 2.2),
    spar: corners[2][3].clone(),
  };
  const labelEls = opts.labels || {};
  const pv = new T.Vector3();
  function project(id) {
    pv.copy(anchors[id]).project(cam);
    return { x: pv.x * 0.5 + 0.5, y: -pv.y * 0.5 + 0.5 };
  }
  // Narrow, the labels are a grid under the picture (sass/_stack.scss) and
  // are not moved; checked on resize, not every frame.
  let labelsFlow = false;
  function checkFlow() {
    const any = Object.keys(labelEls)[0];
    labelsFlow = !!any && getComputedStyle(labelEls[any]).position === 'static';
  }
  function updateLabels() {
    if (labelsFlow) return;
    const w = host.clientWidth, h = host.clientHeight;
    // All reads first, then all writes: one layout per frame, not one per label.
    const ids = Object.keys(labelEls).filter((id) => anchors[id]);
    const boxes = ids.map((id) => [labelEls[id].offsetWidth, labelEls[id].offsetHeight, labelEls[id].getAttribute('data-side') || 'top']);
    ids.forEach((id, i) => {
      const p = project(id), el = labelEls[id], [lw, lh, side] = boxes[i];
      // Kept inside the box, whichever side of its point the label sits on.
      const x0 = side === 'left' ? lw + 10 : side === 'right' ? 4 : lw / 2 + 4;
      const x1 = side === 'left' ? w - 4 : side === 'right' ? w - lw - 10 : w - lw / 2 - 4;
      const y0 = side === 'top' ? lh + 4 : lh / 2 + 4, y1 = side === 'top' ? h - 4 : h - lh / 2 - 4;
      const x = x0 < x1 ? Math.min(x1, Math.max(x0, p.x * w)) : p.x * w;
      const y = Math.min(y1, Math.max(y0, p.y * h));
      el.style.left = x.toFixed(1) + 'px';
      el.style.top = y.toFixed(1) + 'px';
    });
  }

  const bgC = C(PAL.bg);
  const meshes = [];
  Object.keys(parts).forEach((k) => {
    parts[k].g.traverse((o) => {
      if (o.material) {
        const ms = Array.isArray(o.material) ? o.material : [o.material];
        ms.forEach((m) => { if (!m.userData.base) m.userData.base = { c: m.color.clone(), e: m.emissive ? m.emissive.clone() : null, o: m.opacity, k }; });
        if (o.isMesh) meshes.push(o);
      }
    });
  });
  // Hover lifts a part, warms it with its own colour and dims the rest, as
  // the home world does for its districts.
  function tint(rate) {
    Object.keys(parts).forEach((k) => {
      const P = parts[k], u = P.g.userData, on = hoverK === k, dim = hoverK && !on;
      u.dim += ((dim ? 1 : 0) - u.dim) * rate;
      u.lift += ((on ? 1 : 0) - u.lift) * rate;
      P.g.position.y = P.y0 + u.lift * 0.35;
      const d = u.dim, l = u.lift;
      P.g.traverse((o) => {
        if (!o.material || !o.material.userData.base) return;
        const b = o.material.userData.base;
        o.material.color.copy(b.c).lerp(bgC, 0.7 * d);
        if (b.e) o.material.emissive.copy(b.e).lerp(b.c, 0.3 * l);
        if (o.isLine) o.material.opacity = Math.min(1, b.o * (1 - 0.6 * d) + 0.25 * l);
      });
    });
  }
  const keyOf = (o) => { while (o && !(o.userData && o.userData.k && parts[o.userData.k] && parts[o.userData.k].g === o)) o = o.parent; return o ? o.userData.k : null; };

  const ray = new T.Raycaster(), mouse = new T.Vector2();
  let drag = null, moved = 0;
  canvas.addEventListener('pointermove', (e) => {
    const r = canvas.getBoundingClientRect();
    mouse.set(((e.clientX - r.left) / r.width) * 2 - 1, -((e.clientY - r.top) / r.height) * 2 + 1);
    ray.setFromCamera(mouse, cam);
    const hit = ray.intersectObjects(meshes, false)[0];
    setHover(hit ? keyOf(hit.object) : null);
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
  canvas.addEventListener('pointerdown', (e) => { drag = e.clientX; moved = 0; if (e.pointerType === 'mouse') sway = false; });
  window.addEventListener('pointerup', () => { drag = null; });
  canvas.addEventListener('click', () => { if (moved < 6 && hoverK && opts.onPick) opts.onPick(hoverK); });

  function setHover(k) {
    if (k === hoverK) return;
    hoverK = k;
    if (opts.onHover) opts.onHover(k);
    if (paused || !visible) { for (let i = 0; i < 30; i++) tint(0.15); frame(); }
  }
  function frame() {
    renderer.render(scene, cam);
    updateLabels();
  }
  function loop(t) {
    raf = 0;
    if (paused || !visible) return;
    const dt = Math.min(0.05, last ? (t - last) / 1000 : 0);
    last = t;
    clock += dt;
    animate(clock, dt);
    if (sway) { ang = ANG0 + Math.sin(clock * 0.12) * 0.32; placeCam(); }
    tint(0.15);
    frame();
    raf = requestAnimationFrame(loop);
  }
  function run() {
    if (!raf && !paused && visible && !poster) { last = 0; raf = requestAnimationFrame(loop); }
  }

  // The first frame: the packet half-way down, identical for poster and page.
  host.appendChild(canvas);
  checkFlow();
  fitCam();
  clock = LEG * 0.55;
  animate(clock, 0);
  frame();

  const onResize = () => { checkFlow(); fitCam(); frame(); };
  window.addEventListener('resize', onResize);
  function setPaused(b) { paused = !!b; if (paused && raf) { cancelAnimationFrame(raf); raf = 0; } run(); }
  function setVisible(b) { visible = !!b; if (!visible && raf) { cancelAnimationFrame(raf); raf = 0; } run(); }
  run();
  return {
    canvas,
    setHover,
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
