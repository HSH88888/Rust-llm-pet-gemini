/* town.js : 둥근 마을 — 보금자리 집 15채 · 중앙 공원(분수·나무·벤치) · 놀이터 · 작은 소품
 * v3.2 : 클로드판 축척(집 8×7m · 마을 반지름 25.5m)에 맞춘 집·길·소품. 좌표는 모두 설계 단위
 *        (×MV.S = 화면 미터). 도로 가장자리 연석·기와·창틀·차양·우편함·빨래줄까지 쌓는다. */
(function () {
  'use strict';
  var T = window.THREE;
  var MV = window.MV;
  var D2R = Math.PI / 180;
  // 마을 좌표 — v3.4 부터 집 15채가 **가로로 긴 타원**(반축 39.2 × 22.0m) 둘레에 앉는다.
  //  layout.rs 의 VILLAGE_CX/CZ · HOUSE_RX/RZ · *_K 와 반드시 같은 값이어야 한다.
  var CX = 22.0, CZ = 1.5;
  var RX = 39.2, RZ = 22.0;
  var WALK_K = 0.56, PARK_K = 0.78, VILL_K = 1.06, STAND_K = 0.90;
  var PLAZA_R = 5.0;
  // v3.5 — 집 앞 순환 오솔길(물결)과 공원 4방향 오솔길. layout.rs 와 같은 값이어야 한다.
  var LANE_DOOR_K = 0.895, LANE_GAP_K = 0.845;
  // (방위, 첫 휨 m, 두 번째 휨 m) — 광장 테두리 → 순환 오솔길
  var TRAILS = [[12, 2.0, 1.2], [84, -1.8, 1.1], [204, 1.6, 1.0], [276, -1.6, 1.1]];
  var polar = function (a, r) { return [CX + Math.sin(a) * r, CZ + Math.cos(a) * r]; };
  // 방위·배율 → 타원 위의 점 (k 1.0 = 집 고리)
  var ringPos = function (a, k) { return [CX + Math.sin(a) * RX * k, CZ + Math.cos(a) * RZ * k]; };
  // 집 앞 순환 오솔길 — 집 앞(0.895)과 집 사이(0.845)를 잇는 부드러운 물결.
  var laneK = function (a) {
    var step = Math.PI * 2 / 15;
    var u = ((a % step) + step) % step / step;
    return LANE_GAP_K + (LANE_DOOR_K - LANE_GAP_K) * 0.5 * (1 + Math.cos(u * Math.PI * 2));
  };
  var lanePoint = function (a) { return ringPos(a, laneK(a)); };
  // 오솔길 i 의 진행도 t (0 광장 → 1 순환 오솔길) — 옆으로 완만히 휜다.
  var trailPoint = function (i, t) {
    var tr = TRAILS[i % TRAILS.length];
    var a0 = tr[0] * D2R;
    var start = polar(a0, PLAZA_R + 0.25), end = lanePoint(a0);
    var dx = end[0] - start[0], dz = end[1] - start[1];
    var L = Math.hypot(dx, dz) || 1;
    var bow = tr[1] * Math.sin(Math.PI * t) + tr[2] * Math.sin(2 * Math.PI * t);
    return [start[0] + dx * t - dz / L * bow, start[1] + dz * t + dx / L * bow];
  };
  var trailPoints = function (i, n) {
    var out = [];
    for (var k = 0; k <= n; k++) out.push(trailPoint(i, k / n));
    return out;
  };

  MV.VILLAGE_CX = CX;
  MV.VILLAGE_CZ = CZ;
  MV.HOUSE_RX = RX;
  MV.HOUSE_RZ = RZ;
  MV.WALK_K = WALK_K;
  MV.PARK_K = PARK_K;
  MV.PLAZA_R = PLAZA_R;
  MV.LANE_DOOR_K = LANE_DOOR_K;
  MV.LANE_GAP_K = LANE_GAP_K;
  MV.laneK = laneK;
  MV.lanePoint = lanePoint;
  MV.trailPoint = trailPoint;
  MV.TRAILS = TRAILS;
  MV.ringPos = ringPos;
  MV.ringUnits = ringPos;
  MV.HOUSE_STEP = Math.PI * 2 / 15;
  // layout.rs HOUSE_SLOTS 와 같은 순서 — 마을 10채 + 역할 로봇 5채가 번갈아 앉는다.
  MV.HOUSE_SLOTS = [0, 1, 2, 4, 5, 7, 8, 10, 11, 13, 3, 6, 9, 12, 14];
  MV.slotAngle = function (slot) { return slot * MV.HOUSE_STEP; };
  // slotPos(slot, k) — k 를 빼면 집 고리(1.0). 옛 호출(slotPos(slot, 반지름))은 타원 배율로 읽는다.
  MV.slotPos = function (slot, k) {
    if (k === undefined) k = 1;
    if (k > 2) k = k / RX;
    return ringPos(MV.slotAngle(slot), k);
  };
  MV.HOUSE_ANGLE = function (i) { return MV.slotAngle(MV.HOUSE_SLOTS[i % 10]); };
  MV.DISTRICT_SLOT = function (i) { return MV.HOUSE_SLOTS[10 + (i % 5)]; };
  // 동·서·북·북동 길목(도) — layout.rs 와 같다.
  MV.GATES = { east: 84 * Math.PI / 180, west: 276 * Math.PI / 180, north: 204 * Math.PI / 180, square: 156 * Math.PI / 180 };
  MV.PLAYGROUND_ANGLE = 228 * Math.PI / 180;
  MV.PLAYGROUND_K = 0.70;

  var OWNER = [0xf4826a, 0x63c9a8, 0x6fa8f0, 0xb491e0, 0xf2c14e,
    0xef8fb4, 0x58c0c9, 0xa8cf5a, 0xf4a259, 0x8f9bde];

  // 따뜻한 팔레트(클로드판처럼 채도 있는 잔디·모래·나무·지붕)
  var PAL = {
    path: 0xe7cf9f, pathEdge: 0xd7bb85, curb: 0xd2bd94,
    stone: 0xd9cbb0, stoneLight: 0xf2e8d2,
    wood: 0xa9774d, woodDark: 0x7f5a38, trim: 0xfaf2e2,
    grass: 0x8cc96e,
    roof: [0xd9614c, 0xb85a44, 0x6f8fb8, 0x6f9a86, 0xc98a4a, 0xa8756a, 0xcf7a5a]
  };

  // ---------------------------------------------------------------- 바닥 길
  function ringPoints(k, n) {
    var out = [];
    for (var i = 0; i < n; i++) out.push(ringPos(i / n * Math.PI * 2, k));
    return out;
  }

  function buildPaths() {
    var G = MV.GATES;
    // 1) **집 앞 순환 오솔길** — 집 15채 현관을 한 줄로 잇는 부드러운 물결.
    //    v3.5 — 공원을 바퀴살로 찢던 15갈래 직선 길은 없다. 흙빛 테두리 위에 사암 톤 길.
    var lane = [];
    for (var i = 0; i < 240; i++) lane.push(lanePoint(i / 240 * Math.PI * 2));
    MV.ribbon(MV.root, lane, 0.94, 0.026, 0xd3b883, { closed: true, rough: 0.99 });
    MV.ribbon(MV.root, lane, 0.80, 0.036, 0xe9d4a6, { closed: true, rough: 0.97 });

    // 2) 공원 **4방향 오솔길** — 분수 광장에서 남·동·북·서로 완만히 휘어 나간다.
    for (var ti = 0; ti < TRAILS.length; ti++) {
      var tp = trailPoints(ti, 28);
      MV.ribbon(MV.root, tp, 0.56, 0.028, 0xd3b883, { rough: 0.99 });
      MV.ribbon(MV.root, tp, 0.44, 0.038, 0xe9d4a6, { rough: 0.97 });
    }

    // 2-1) 놀이터 가지길 — 순환 오솔길에서 모래판으로(짧은 오솔길)
    var play = [lanePoint(MV.PLAYGROUND_ANGLE),
      ringPos(MV.PLAYGROUND_ANGLE, MV.PLAYGROUND_K + 0.05),
      ringPos(MV.PLAYGROUND_ANGLE, MV.PLAYGROUND_K - 0.06)];
    MV.ribbon(MV.root, play, 0.5, 0.027, 0xd3b883, { rough: 0.99 });
    MV.ribbon(MV.root, play, 0.38, 0.037, 0xe9d4a6, { rough: 0.97 });

    // 3) 동·서·북·북동 길목 (마을 → 상가 / 트랙 / 놀이공원 / 마을 광장) — 순환 오솔길에서 바깥으로
    var east = [lanePoint(G.east), ringPos(G.east, 1.0), [63.4, 3.9], [65.4, 3.2], [66.3, 0.4]];
    var west = [lanePoint(G.west), ringPos(G.west, 1.0), [-20.0, -0.6], [-22.0, 0.0]];
    var north = [lanePoint(G.north), ringPos(G.north, 1.0), [3.0, -20.4], [2.6, -24.2], [2.0, -30.4]];
    var square = [lanePoint(G.square), ringPos(G.square, 1.0), [43.0, -22.0], [48.0, -23.4], [52.0, -23.2], [54.0, -22.4]];
    [east, west, north, square].forEach(function (pts) {
      MV.ribbon(MV.root, pts, 1.30, 0.026, 0xd3b883, { rough: 0.99 });
      MV.ribbon(MV.root, pts, 1.16, 0.036, 0xe9d4a6, { rough: 0.97 });
      MV.curbs(pts, 1.24, 0.05, PAL.curb, 0.44);
    });

    // 분수 광장 — 조약돌 테두리 두 겹 (반지름 5.0m, 분수는 그 안 2.2m)
    var plaza = new T.Mesh(new T.RingGeometry(3.4, 5.0, 80), MV.mat(0xecd9b6, { rough: 0.94 }));
    plaza.rotation.x = -Math.PI / 2;
    plaza.position.set(CX, 0.034, CZ);
    plaza.receiveShadow = true;
    MV.root.add(plaza);
    var pe = new T.Mesh(new T.TorusGeometry(5.0, 0.07, 5, 64), MV.mat(0xd2b78d, { rough: 0.9 }));
    pe.rotation.x = Math.PI / 2; pe.position.set(CX, 0.034, CZ);
    MV.root.add(pe);
    var pe2 = new T.Mesh(new T.TorusGeometry(3.44, 0.05, 5, 56), MV.mat(0xc9ac82, { rough: 0.9 }));
    pe2.rotation.x = Math.PI / 2; pe2.position.set(CX, 0.032, CZ);
    MV.root.add(pe2);
    // 광장 바닥 돌 타일 결 — 두 줄
    var tiles = [];
    for (var t = 0; t < 56; t++) {
      var ta = t / 56 * Math.PI * 2;
      tiles.push({ x: CX + Math.cos(ta) * 4.2, y: 0.042, z: CZ + Math.sin(ta) * 4.2, ry: -ta, sx: 1, sy: 1, sz: 1 });
      tiles.push({ x: CX + Math.cos(ta + 0.056) * 3.62, y: 0.042, z: CZ + Math.sin(ta + 0.056) * 3.62, ry: -ta, sx: 1, sy: 1, sz: 1 });
    }
    MV.inst(MV.root, MV.boxGeo(0.36, 0.006, 0.12), MV.mat(0xe4d0aa, { rough: 0.95 }), tiles, { shadow: false });

    // 길가 자갈·풀포기·작은 꽃 — 길을 피해 잔디에만 흘린다(인스턴스 세 덩어리)
    var gravel = [], tufts = [], daisies = [];
    for (var g = 0; g < 300; g++) {
      var ga = (g * 2.399) % (Math.PI * 2);
      var gk = 0.16 + ((g * 37) % 100) / 100 * 0.66;
      var gp = ringPos(ga, gk);
      var gx = gp[0], gz = gp[1];
      if (nearTrail(gx, gz, 0.85)) continue;
      if (gk > LANE_GAP_K - 0.03) continue;
      if (g % 7 === 0) daisies.push({ x: gx, y: 0.05, z: gz });
      else if (g % 3 === 0) tufts.push({ x: gx, y: 0.05, z: gz, s: 0.7 + (g % 5) * 0.12 });
      else gravel.push({ x: gx, y: 0.02, z: gz, s: 0.5 + (g % 4) * 0.16 });
    }
    MV.inst(MV.root, MV.sphGeo(0.09, 4, 3), MV.mat(0xbfb49c, { flat: true, rough: 1 }), gravel, { shadow: false });
    MV.inst(MV.root, MV.coneGeo(0.11, 0.28, 4), MV.mat(0x6fae5a, { flat: true, rough: 1 }), tufts, { shadow: false });
    MV.inst(MV.root, MV.sphGeo(0.05, 4, 3), MV.mat(0xfff6ea, { rough: 0.9 }), daisies, { shadow: false });

  }

  // 이 자리가 오솔길·순환 오솔길에서 r 안에 있는가(소품을 길에 놓지 않게).
  function nearTrail(x, z, r) {
    var i, k, a, b;
    var pts = [[x, z]];
    for (i = 0; i < 4; i++) {
      var line = trailPoints(i, 20);
      for (k = 1; k < line.length; k++) if (distSeg(x, z, line[k - 1], line[k]) < r) return true;
    }
    for (k = 0; k < 15; k++) {
      a = lanePoint(k * Math.PI * 2 / 15);
      b = lanePoint((k + 1) * Math.PI * 2 / 15);
      if (distSeg(x, z, a, b) < r) return true;
    }
    return false;
  }

  function buildFlowerBeds(beds) {
    // 화단 하나에 꽃 7송이 — 색별로 묶어 인스턴스 네 덩어리로 그린다(그리기 호출 절약).
    var cols = [0xff9db5, 0xffd166, 0xfff8f0, 0xc79bf0];
    var buckets = [[], [], [], []];
    beds.forEach(function (b, bi) {
      MV.logProp('flower', b[0], b[1], 0.45);
      for (var i = 0; i < 7; i++) {
        var a = i * 2.399 + bi;
        var rr = 0.44 * Math.sqrt((i + 0.5) / 7);
        buckets[(i + bi) % 4].push({
          x: b[0] + Math.cos(a) * rr, y: 0.1 + (i % 3) * 0.02, z: b[1] + Math.sin(a) * rr,
          s: 0.85 + (i % 3) * 0.2
        });
      }
    });
    buckets.forEach(function (items, c) {
      if (items.length) {
        MV.inst(MV.root, MV.sphGeo(0.058, 5, 4), MV.mat(cols[c], { rough: 0.85 }), items, { shadow: false });
      }
    });
  }

  function distSeg(px, pz, a, b) {
    var dx = b[0] - a[0], dz = b[1] - a[1];
    var L2 = dx * dx + dz * dz || 1e-9;
    var t = ((px - a[0]) * dx + (pz - a[1]) * dz) / L2;
    t = t < 0 ? 0 : (t > 1 ? 1 : t);
    var qx = a[0] + dx * t, qz = a[1] + dz * t;
    return Math.hypot(px - qx, pz - qz);
  }

  // ---------------------------------------------------------------- 분수
  MV.fountain = function () {
    // 공원 한가운데 — v3.3 에서 공원이 커지며 분수도 1.28배로 키웠다.
    var g = MV.group(MV.root, CX, 0, CZ);
    g.scale.setScalar(1.28);
    var stone = MV.mat(0xf6ecd8, { rough: 0.8 });
    var stoneDark = MV.mat(0xdcc7a6, { rough: 0.86 });
    var waterMat = new T.MeshStandardMaterial({ color: 0x7fcbdd, roughness: 0.08, metalness: 0.55 });
    MV.cyl(g, 1.66, 1.74, 0.36, null, 0, 0.18, 0, { material: stone, seg: 44 });
    MV.cyl(g, 1.5, 1.5, 0.06, null, 0, 0.37, 0, { material: stoneDark, seg: 44 });
    var rim = new T.Mesh(new T.TorusGeometry(1.7, 0.11, 10, 48), stoneDark);
    rim.rotation.x = Math.PI / 2; rim.position.y = 0.37; rim.castShadow = true;
    g.add(rim);
    // 수면 + 반짝임
    var water = new T.Mesh(new T.CircleGeometry(1.55, 40), waterMat);
    water.rotation.x = -Math.PI / 2; water.position.y = 0.4;
    g.add(water);
    var glints = [];
    for (var s = 0; s < 26; s++) {
      var sa = s * 2.399, sr = 0.3 + (s % 7) * 0.17;
      glints.push({ x: Math.cos(sa) * sr, y: 0.405, z: Math.sin(sa) * sr, s: 0.6 + (s % 3) * 0.3 });
    }
    MV.inst(g, MV.boxGeo(0.24, 0.006, 0.05), MV.mat(0xdff8ff, { rough: 0.1, metal: 0.4 }), glints, { shadow: false });
    // 2단 수반
    MV.cyl(g, 0.24, 0.36, 0.66, null, 0, 0.7, 0, { material: stoneDark, seg: 18 });
    MV.cyl(g, 0.82, 0.46, 0.2, null, 0, 1.08, 0, { material: stone, seg: 28 });
    var bowl = new T.Mesh(new T.CircleGeometry(0.74, 28), waterMat);
    bowl.rotation.x = -Math.PI / 2; bowl.position.y = 1.18;
    g.add(bowl);
    var bowlRim = new T.Mesh(new T.TorusGeometry(0.8, 0.06, 8, 32), stoneDark);
    bowlRim.rotation.x = Math.PI / 2; bowlRim.position.y = 1.17;
    g.add(bowlRim);
    MV.cyl(g, 0.06, 0.08, 0.3, null, 0, 1.33, 0, { material: stoneDark, seg: 10 });
    var jet = new T.Mesh(MV.cylGeo(0.03, 0.05, 0.5, 8),
      new T.MeshStandardMaterial({ color: 0xeafaff, roughness: 0.05, metalness: 0.4, transparent: true, opacity: 0.7 }));
    jet.position.y = 1.72;
    g.add(jet);
    var drops = [];
    for (var d = 0; d < 18; d++) {
      var da = d / 18 * Math.PI * 2;
      drops.push({ x: Math.cos(da) * (0.52 + (d % 3) * 0.1), y: 1.5 + (d % 4) * 0.06, z: Math.sin(da) * (0.52 + (d % 3) * 0.1), s: 0.7 + (d % 2) * 0.4 });
    }
    MV.inst(g, MV.sphGeo(0.045, 6, 5), MV.mat(0xf4feff, { rough: 0.1, metal: 0.3 }), drops, { shadow: false });
    // 수반 테두리 타일 · 연꽃
    var tiles = [];
    for (var t2 = 0; t2 < 36; t2++) {
      var ta = t2 / 36 * Math.PI * 2;
      tiles.push({ x: Math.cos(ta) * 1.62, y: 0.39, z: Math.sin(ta) * 1.62, ry: -ta });
    }
    MV.inst(g, MV.boxGeo(0.2, 0.03, 0.1), MV.mat(0xf8f0dc, { rough: 0.8 }), tiles, { shadow: false });
    [[0.7, 0.9], [-0.85, 0.5], [0.2, -1.05], [-0.4, -0.75]].forEach(function (p, i) {
      var lg = MV.group(g, p[0], 0.4, p[1], i);
      var pad = new T.Mesh(new T.CircleGeometry(0.17, 12), MV.mat(0x5aa05a, { rough: 0.85 }));
      pad.rotation.x = -Math.PI / 2; pad.scale.set(1, 0.9, 1);
      lg.add(pad);
      for (var p2 = 0; p2 < 5; p2++) {
        var pa = p2 / 5 * Math.PI * 2;
        MV.sph(lg, 0.05, 0, Math.cos(pa) * 0.07, 0.04, Math.sin(pa) * 0.07,
          { material: MV.mat(0xffc6da, { rough: 0.7 }), wseg: 5, hseg: 4, shadow: false });
      }
    });
    return g;
  };

  // ---------------------------------------------------------------- 놀이터 (그대로 + 소품)
  MV.buildPlayground = function () {
    // v3.4 — 공원 안 남서쪽(집 고리와 산책로 사이 빈 칸).
    var a = MV.PLAYGROUND_ANGLE;
    var c = ringPos(a, MV.PLAYGROUND_K);
    var g = MV.group(MV.root, c[0], 0, c[1], a + Math.PI);
    g.scale.setScalar(0.78);
    var sand = new T.Mesh(new T.CircleGeometry(2.06, 48), MV.mat(0xf7e5bd, { rough: 0.98 }));
    sand.rotation.x = -Math.PI / 2; sand.position.y = 0.03; sand.receiveShadow = true;
    g.add(sand);
    var se = new T.Mesh(new T.TorusGeometry(2.06, 0.06, 6, 56), MV.mat(0xdfc398, { rough: 0.95 }));
    se.rotation.x = Math.PI / 2; se.position.y = 0.04;
    g.add(se);

    var fenceColors = [0xff9d8a, 0xffd166, 0x8fd6b4, 0x9fc2f2, 0xc7a9ef];
    for (var i = 0; i < 20; i++) {
      var fa = i / 20 * Math.PI * 2;
      if (Math.abs(((fa + Math.PI * 3) % (Math.PI * 2)) - Math.PI) > Math.PI - 0.5) continue;
      MV.cyl(g, 0.05, 0.058, 0.4, fenceColors[i % 5], Math.sin(fa) * 2.08, 0.22, Math.cos(fa) * 2.08, { seg: 8, rough: 0.7 });
      MV.sph(g, 0.06, 0xfff7e6, Math.sin(fa) * 2.08, 0.44, Math.cos(fa) * 2.08, { wseg: 7, hseg: 5 });
    }
    var red = MV.mat(0xf07a63, { rough: 0.55, metal: 0.15 });
    var yellow = MV.mat(0xffd166, { rough: 0.5, metal: 0.15 });
    var mint = MV.mat(0x86d3b0, { rough: 0.55 });
    var cream = MV.mat(0xfff3d8, { rough: 0.7 });
    var slide = MV.group(g, -1.06, 0, -0.5, 0.08);
    [[-0.3, -0.3], [0.3, -0.3], [-0.3, 0.3], [0.3, 0.3]].forEach(function (p) {
      MV.box(slide, 0.08, 1.05, 0.08, null, p[0], 0.525, p[1], { material: red });
    });
    MV.rbox(slide, 0.8, 0.08, 0.8, 0.03, null, 0, 1.06, 0, { material: mint });
    [-0.36, 0.36].forEach(function (sx) {
      MV.box(slide, 0.06, 0.06, 0.7, null, sx, 1.46, 0, { material: red });
      MV.box(slide, 0.05, 0.44, 0.05, null, sx, 1.26, -0.32, { material: red });
    });
    MV.box(slide, 0.9, 0.06, 0.9, null, 0, 1.63, 0, { material: MV.mat(0xff9d8a, { rough: 0.6 }) });
    [-0.26, 0.26].forEach(function (sx) { MV.box(slide, 0.06, 1.05, 0.06, null, sx, 0.52, -0.42, { material: red }); });
    for (var st = 0; st < 4; st++) MV.box(slide, 0.56, 0.05, 0.12, null, 0, 0.2 + st * 0.24, -0.42, { material: cream });
    var chuteAng = 0.64, chuteLen = 1.5;
    MV.rbox(slide, chuteLen, 0.08, 0.62, 0.03, null,
      0.38 + Math.cos(chuteAng) * chuteLen / 2, 1.02 - Math.sin(chuteAng) * chuteLen / 2, 0, { material: yellow, rz: -chuteAng });
    [-0.31, 0.31].forEach(function (sz) {
      MV.rbox(slide, chuteLen, 0.14, 0.05, 0.02, null,
        0.38 + Math.cos(chuteAng) * chuteLen / 2, 1.1 - Math.sin(chuteAng) * chuteLen / 2, sz, { material: red, rz: -chuteAng });
    });
    var see = MV.group(g, 0.18, 0, -1.42, -0.42);
    MV.cyl(see, 0.14, 0.24, 0.34, null, 0, 0.17, 0, { material: MV.mat(0x7fb8f0, { rough: 0.55 }), seg: 3 });
    MV.rbox(see, 1.5, 0.07, 0.3, 0.03, null, 0, 0.36, 0, { material: yellow, rz: 0.1 });
    MV.box(see, 0.1, 0.1, 0.09, null, 0.6, 0.44, 0, { material: red });
    MV.box(see, 0.1, 0.1, 0.09, null, -0.6, 0.28, 0, { material: red });
    var merry = MV.group(g, 1.12, 0, 0.62, 0);
    MV.cyl(merry, 0.9, 0.94, 0.08, null, 0, 0.32, 0, { material: MV.mat(0x9fc2f2, { rough: 0.6 }), seg: 20 });
    var cols = [0xff9d8a, 0xffd166, 0x8fd6b4, 0x9fc2f2, 0xc7a9ef];
    for (var m = 0; m < 6; m++) {
      var ma = m / 6 * Math.PI * 2;
      MV.box(merry, 0.05, 1.0, 0.05, null, Math.cos(ma) * 0.12, 0.82, Math.sin(ma) * 0.12, { material: MV.mat(cols[m % 5]) });
    }
    MV.cone(merry, 1.1, 0.42, null, 0, 1.42, 0, { material: MV.mat(0xffb3a0, { rough: 0.6 }), seg: 6 });
    MV.cyl(merry, 0.06, 0.06, 0.34, null, 0, 0.12, 0, { material: MV.mat(0x7d8794, { metal: 0.6 }), seg: 8 });
    [[2.05, -1.85], [1.6, -2.3], [2.4, -2.2]].forEach(function (p, k) {
      MV.cyl(g, 0.3, 0.32, 0.09, cols[k % 5], p[0], 0.05, p[1], { seg: 12 });
    });
    MV.sph(g, 0.16, 0xfff3d8, -0.4, 0.18, 1.3, { wseg: 8, hseg: 6 });
    // 그네
    var swing = MV.group(g, 0.2, 0, 1.75, 0.2);
    [-0.5, 0.5].forEach(function (x) {
      MV.box(swing, 0.06, 1.35, 0.06, null, x, 0.68, 0, { material: MV.mat(0x8a6642, { rough: 0.9 }), rz: x > 0 ? -0.12 : 0.12 });
    });
    MV.box(swing, 1.2, 0.07, 0.07, null, 0, 1.36, 0, { material: MV.mat(0x8a6642, { rough: 0.9 }) });
    MV.box(swing, 0.36, 0.05, 0.18, null, 0, 0.72, 0, { material: MV.mat(0x7f8794, { rough: 0.7 }) });
    [-0.16, 0.16].forEach(function (x) {
      MV.box(swing, 0.02, 0.62, 0.02, null, x, 1.03, 0, { material: MV.mat(0x9aa3ae, { metal: 0.4, rough: 0.6 }), shadow: false });
    });
    MV.flatten(g);
    return g;
  };

  // ---------------------------------------------------------------- 마을 조립
  MV.buildTown = function () {
    MV.buildHouseTemplates();     // 집 모양 템플릿 20종(houses.js · v4.1.6)
    buildPaths();
    MV.fountain();

    // ------------------------------------------------------------ 공원 나무
    // 나무는 **숲(cluster)** 으로 모아 심는다 — layout.rs 의 PARK/BACK/GAP/BELT_TREES 와 같은 자리.
    var PARK_TREES = [
      [-0.8, 9.9, 0.63, 'blossom'],
      [13.9, 15.4, 0.6, 'pine'],
      [9.7, 13.5, 0.67, 'round'],
      [17.1, 12.4, 0.74, 'autumn'],
      [39.8, -5.3, 0.56, 'round'],
      [39.5, -9.1, 0.63, 'blossom'],
      [44.7, -4.7, 0.7, 'round'],
      [32.4, -10.1, 0.6, 'blossom'],
      [36.2, -12.4, 0.67, 'round'],
      [40.4, 11.9, 0.63, 'autumn'],
      [33.2, 13.9, 0.7, 'round'],
      [30.0, 13.1, 0.6, 'blossom'],
      [31.0, 16.8, 0.67, 'round'],
      [28.2, -10.5, 0.6, 'autumn'],
      [23.6, -11.3, 0.67, 'round'],
      [30.3, -14.1, 0.74, 'blossom'],
      [0.4, -1.4, 0.56, 'round'],
      [-1.2, -5.0, 0.63, 'blossom'],
      [5.3, -2.0, 0.7, 'round'],
      [9.3, -9.6, 0.6, 'pine'],
      [12.6, -6.5, 0.74, 'autumn'],
      [39.9, -3.0, 0.6, 'round'],
      [29.0, -5.9, 0.6, 'pine'],
      [31.8, 11.0, 0.6, 'blossom'],
      [37.5, 5.7, 0.6, 'round'],
      [22.0, -6.0, 0.6, 'autumn'],
    ];
    var BACK_TREES = [
      [28.5, 24.9, 0.68],
      [32.8, 24.4, 0.68],
      [44.9, 21.4, 0.68],
      [48.4, 19.9, 0.68],
      [57.3, 14.4, 0.68],
      [59.5, 12.3, 0.68],
      [62.7, -4.6, 0.68],
      [61.4, -6.9, 0.68],
      [54.8, -13.3, 0.68],
      [51.9, -15.2, 0.68],
      [24.3, -22.1, 0.68],
      [19.9, -22.1, 0.68],
      [-7.7, -15.3, 0.68],
      [-10.7, -13.4, 0.68],
      [-17.3, -7.0, 0.68],
      [-18.7, -4.7, 0.68],
      [-15.6, 12.2, 0.68],
      [-13.4, 14.3, 0.68],
      [-4.6, 19.8, 0.68],
      [-1.0, 21.3, 0.68],
      [11.0, 24.3, 0.68],
      [15.3, 24.9, 0.68],
    ];
    var GAP_TREES = [
      [30.5, 24.0, 0.62],
      [46.1, 20.1, 0.62],
      [57.5, 13.0, 0.62],
      [61.0, -5.6, 0.62],
      [52.4, -13.9, 0.62],
      [22.0, -21.5, 0.62],
      [-8.4, -13.9, 0.62],
      [-17.0, -5.6, 0.62],
      [-13.5, 13.0, 0.62],
      [-2.1, 20.1, 0.62],
      [13.5, 24.0, 0.62],
    ];
    var BELT_TREES = [
      [31.5, 26.7, 0.7],
      [40.7, 25.0, 0.8],
      [49.0, 22.3, 0.7],
      [56.1, 18.7, 0.8],
      [61.7, 14.4, 0.7],
      [65.6, 9.5, 0.8],
      [67.6, -1.2, 0.8],
      [65.6, -6.5, 0.7],
      [61.7, -11.4, 0.8],
      [56.1, -15.7, 0.7],
      [49.0, -19.3, 0.8],
      [22.0, -24.2, 0.7],
      [-5.0, -19.3, 0.8],
      [-12.1, -15.7, 0.7],
      [-17.7, -11.4, 0.8],
      [-21.6, -6.5, 0.7],
      [-23.6, -1.2, 0.8],
      [-21.6, 9.5, 0.8],
      [-17.7, 14.4, 0.7],
      [-12.1, 18.7, 0.8],
      [-5.0, 22.3, 0.7],
      [3.3, 25.0, 0.8],
      [12.5, 26.7, 0.7],
    ];
    PARK_TREES.forEach(function (p) { MV.tree(p[0], p[1], p[2], { kind: p[3] }); });
    BACK_TREES.forEach(function (p, i) { MV.tree(p[0], p[1], p[2], { kind: i % 5 === 0 ? 'pine' : (i % 7 === 3 ? 'autumn' : 'round') }); });
    GAP_TREES.forEach(function (p, i) { MV.tree(p[0], p[1], p[2], { kind: i % 3 === 0 ? 'blossom' : (i % 4 === 1 ? 'pine' : 'round') }); });
    BELT_TREES.forEach(function (p, i) { MV.tree(p[0], p[1], p[2], { kind: i % 4 === 0 ? 'pine' : (i % 6 === 2 ? 'autumn' : 'round') }); });

    // ------------------------------------------------------------ 집 사이 정원
    // 생울타리 — 이웃 집 사이를 잇는 낮은 잎담장. 토막마다 잎 덩어리를 늘어놓는다(인스턴스 한 덩어리).
    var HEDGES = [
      [25.5, 23.3, 2.00, 1.630],
      [34.5, 22.2, 2.00, -1.390],
      [41.3, 20.5, 2.00, 1.884],
      [48.0, 17.8, 2.00, -1.103],
      [53.9, 14.1, 2.00, 2.229],
      [57.1, 11.0, 2.00, -0.671],
      [59.7, -4.1, 2.00, -2.780],
      [58.1, -6.8, 2.00, 0.671],
      [53.2, -11.6, 2.00, -2.229],
      [48.2, -14.7, 2.00, 1.103],
      [26.7, -20.2, 2.00, -1.630],
      [17.3, -20.2, 2.00, 1.630],
      [-4.2, -14.7, 2.00, -1.103],
      [-9.2, -11.6, 2.00, 2.229],
      [-14.1, -6.8, 2.00, -0.671],
      [-15.7, -4.1, 2.00, 2.780],
      [-13.1, 11.0, 2.00, 0.671],
      [-9.9, 14.1, 2.00, -2.229],
      [-4.0, 17.8, 2.00, 1.103],
      [2.7, 20.5, 2.00, -1.884],
      [9.5, 22.2, 2.00, 1.390],
      [18.5, 23.3, 2.00, -1.630],
    ];

    // 잎담장 — 다듬은 관목 줄. 잎 덩어리(이코사헤드론)를 줄지어 놓아 인스턴스 두 덩어리로 그린다.
    var hedgeA = [], hedgeB = [];
    HEDGES.forEach(function (h, i) {
      var ex = Math.sin(h[3]), ez = Math.cos(h[3]);
      var n = Math.max(3, Math.round(h[2] / 0.5));
      for (var k = 0; k <= n; k++) {
        var t = (k / n - 0.5) * h[2];
        (k % 2 ? hedgeA : hedgeB).push({
          x: h[0] + ex * t, y: 0.3, z: h[1] + ez * t,
          s: 0.95 + (k % 3) * 0.1, sy: 0.85, ry: k * 1.1
        });
      }
      MV.logProp('hedge', h[0], h[1], 0.35);
    });
    MV.inst(MV.root, new T.IcosahedronGeometry(0.42, 0), MV.mat(0x3d8a4c, { flat: true, rough: 0.95 }), hedgeA, { shadow: false });
    MV.inst(MV.root, new T.IcosahedronGeometry(0.38, 0), MV.mat(0x357c44, { flat: true, rough: 0.95 }), hedgeB, { shadow: false });

    // 화단 — 집 앞 정원(순환 오솔길 안쪽·바깥쪽)과 집 사이 빈 틈. 색별로 묶어 인스턴스 네 덩어리.
    var GARDEN = [
[22.0, 19.9],
    [35.3, 18.3],
    [46.3, 13.8],
    [53.1, 7.2],
    [54.2, 5.2],
    [54.6, -0.4],
    [50.4, -7.7],
    [52.1, -5.9],
    [41.2, -13.4],
    [28.8, -16.5],
    [15.2, -16.5],
    [2.8, -13.4],
    [-6.4, -7.7],
    [-8.1, -5.9],
    [-10.6, -0.4],
    [-9.1, 7.2],
    [-10.2, 5.2],
    [-2.3, 13.8],
    [8.7, 18.3],
    ];
    var YARD = [
      [56.7, 6.9],
    [57.7, -1.5],
    [58.0, 0.2],
    [54.0, -7.9],
    [-10.0, -7.9],
    [-14.0, 0.2],
    [-13.7, -1.5],
    [-12.7, 6.9],
    ];
    buildFlowerBeds(GARDEN.concat(YARD));

    // 광장을 두른 꽃 고리 — 분수에서 한 걸음 나가면 바로 꽃
    var PLAZA_BEDS = [
    [25.2, 7.0],
    [26.5, 6.0],
    [27.5, 4.7],
    [28.2, -0.2],
    [27.5, -1.7],
    [26.5, -3.0],
    [25.2, -4.0],
    [23.7, -4.7],
    [22.0, -4.9],
    [17.5, -3.0],
    [16.5, -1.7],
    [15.8, -0.2],
    [15.8, 3.2],
    [16.5, 4.7],
    [17.5, 6.0],
    [18.8, 7.0],
    [20.3, 7.7],
  ];
    var BUSHES = [
      [30.7, 5.2, 0.9],
      [29.6, 6.1, 1.15],
      [31.3, 0.7, 1.05],
      [29.9, 0.3, 1.3],
      [31.2, -0.2, 1.55],
      [13.2, -1.4, 0.9],
      [12.8, -2.7, 1.15],
      [14.0, -1.9, 1.4],
      [13.8, 5.1, 1.05],
      [14.8, 4.0, 1.3],
      [28.5, 8.7, 0.9],
      [29.9, 8.9, 1.15],
      [28.7, 9.6, 1.4],
      [37.8, -1.0, 1.05],
      [38.4, 0.3, 1.3],
      [37.1, -0.4, 1.55],
      [15.9, -6.0, 0.9],
      [15.1, -4.9, 1.15],
      [10.1, -3.1, 1.05],
      [8.7, -3.1, 1.3],
      [9.8, -4.0, 1.55],
      [6.1, 0.4, 0.9],
      [5.4, -0.8, 1.15],
      [6.7, -0.3, 1.4],
      [16.9, 9.6, 1.05],
      [17.5, 8.3, 1.3],
      [42.8, 4.1, 0.9],
      [44.2, 3.9, 1.15],
      [43.3, 4.9, 1.4],
      [42.7, -1.5, 1.05],
      [43.6, -0.5, 1.3],
      [42.2, -0.7, 1.55],
      [37.7, -6.2, 0.9],
      [37.3, -4.9, 1.15],
      [20.3, -9.8, 1.05],
      [19.0, -9.4, 1.3],
      [19.8, -10.6, 1.55],
      [13.5, -8.7, 0.9],
      [12.4, -9.6, 1.15],
      [13.8, -9.5, 1.4],
      [5.0, -6.0, 1.05],
      [5.3, -7.4, 1.3],
      [12.8, 12.3, 0.9],
      [14.1, 11.7, 1.15],
      [13.5, 13.0, 1.4],
      [20.3, 14.9, 1.05],
      [21.4, 15.7, 1.3],
      [20.0, 15.8, 1.55],
      [42.5, 9.7, 0.9],
      [42.5, 11.1, 1.15],
      [48.2, 4.4, 1.05],
      [47.0, 5.2, 1.3],
      [47.4, 3.8, 1.55],
      [46.8, -1.0, 0.9],
      [45.5, -1.6, 1.15],
      [46.9, -1.9, 1.4],
      [43.5, -6.7, 1.05],
      [43.3, -8.1, 1.3],
      [31.0, -11.8, 0.9],
      [32.1, -12.7, 1.15],
      [31.9, -11.3, 1.4],
      [-3.3, -2.6, 1.05],
      [-1.9, -2.1, 1.3],
      [-3.2, -1.6, 1.55],
      [3.3, 11.5, 0.9],
      [3.7, 12.8, 1.15],
    ];
    buildFlowerBeds(PLAZA_BEDS);

    // 잔디 덤불 — 낮은 잎 덩어리를 흩어 잔디가 밋밋하지 않게(인스턴스 두 덩어리)
    (function bushes() {
      var a = [], b = [];
      BUSHES.forEach(function (q, i) {
        var it = { x: q[0], y: 0.26 * q[2], z: q[1], s: q[2], sy: 0.72, ry: i * 0.7 };
        (i % 2 ? a : b).push(it);
      });
      MV.inst(MV.root, new T.IcosahedronGeometry(0.46, 0), MV.mat(0x4f9e4a, { flat: true, rough: 0.95 }), a, { shadow: false });
      MV.inst(MV.root, new T.IcosahedronGeometry(0.42, 0), MV.mat(0x448c41, { flat: true, rough: 0.95 }), b, { shadow: false });
    })();

    // 벤치 — 집 앞 정원 · 연못 · 정자 · 꽃밭 앞 (layout.rs 의 PARK_BENCHES 와 같은 자리)
    var BENCHES = [
      [48.8, 10.2, 4.189],
      [51.5, -3.9, 5.027],
      [45.0, -10.1, 5.445],
      [-1.6, -7.4, 7.121],
      [-7.5, -3.9, 7.540],
      [-4.8, 10.2, 8.378],
      [15.5, 9.0, -2.200],
      [35.6, -2.9, 0.600],
      [31.0, -7.3, 2.600],
      [31.2, 8.6, 1.400],
      [36.9, 6.3, -1.900],
    ];
    BENCHES.forEach(function (b) { MV.bench(b[0], b[1], b[2]); });
    // 가로등 — 순환 오솔길 바깥과 4방향 오솔길 중간 (layout.rs 의 PARK_LAMPS 와 같은 자리)
    var LAMPS = [
      [29.3, 20.7],
      [42.5, 17.3],
      [52.2, 11.3],
      [55.2, -4.6],
      [47.9, -11.6],
      [22.0, -18.1],
      [-3.9, -11.6],
      [-11.2, -4.6],
      [-8.2, 11.3],
      [1.5, 17.3],
      [14.7, 20.7],
      [41.3, -0.4],
      [3.1, 5.7],
    ];
    LAMPS.forEach(function (l) { MV.lamp(l[0], l[1], 2.3); });

    // 벤치 옆 쓰레기통 — 정원 길가
    [BENCHES[0], BENCHES[3]].forEach(function (b, k) {
      var x = b[0] + (k ? 0.9 : -0.9), z = b[1] + (k ? 0.5 : -0.4);
      MV.cyl(MV.root, 0.19, 0.16, 0.52, null, x, 0.26, z, { material: MV.mat(0x6f7a6a, { rough: 0.85 }), seg: 12 });
      MV.cyl(MV.root, 0.21, 0.21, 0.07, null, x, 0.55, z, { material: MV.mat(0x4f5a4c, { rough: 0.85 }), seg: 12 });
    });

    // 공원 안내판 · 음수대 — 오솔길에서 비켜
    (function parkSign() {
      var g = MV.group(MV.root, 27.5, 0, 7.4, -0.5);
      [-0.5, 0.5].forEach(function (x) { MV.cyl(g, 0.05, 0.06, 1.4, 0x8a6642, x, 0.7, 0, { seg: 6, rough: 0.9 }); });
      MV.box(g, 1.3, 0.7, 0.07, null, 0, 1.3, 0, { material: MV.mat(0xf7efdc, { rough: 0.85 }) });
      MV.textPlane(g, ['중앙 공원'], 1.1, 0, 1.32, 0.05, { px: 110, color: '#3c4a3a', pad: 0.2 });
    })();
    (function fountainDrink() {
      var g = MV.group(MV.root, 33.7, 0, 0.8, 0.9);
      MV.cyl(g, 0.16, 0.2, 0.7, null, 0, 0.35, 0, { material: MV.mat(0xb9c4c8, { metal: 0.4, rough: 0.6 }), seg: 10 });
      MV.cyl(g, 0.26, 0.24, 0.1, null, 0, 0.74, 0, { material: MV.mat(0xd8dde2, { metal: 0.5, rough: 0.4 }), seg: 12 });
      MV.sph(g, 0.05, null, 0, 0.78, 0.18, { material: MV.mat(0xeafaff, { rough: 0.1, metal: 0.4 }), wseg: 6, hseg: 5, shadow: false });
      MV.flatten(g);
    })();

    // ------------------------------------------------------------ 공원 연못 (남서쪽)
    (function pond() {
      var c = [8.9, 9.1], ang = 0.55, rx = 4.05, rz = 2.85;
      MV.logProp('pond', c[0], c[1], 3.2);
      var g = MV.group(MV.root, c[0], 0, c[1], ang);
      // 물
      var water = new T.Mesh(new T.CircleGeometry(1, 48),
        new T.MeshStandardMaterial({ color: 0x74c3da, roughness: 0.06, metalness: 0.45 }));
      water.rotation.x = -Math.PI / 2;
      water.scale.set(rx, rz, 1);
      water.position.y = 0.032;
      g.add(water);
      // 물가 모래·진흙 테두리
      var bank = new T.Mesh(new T.RingGeometry(1.0, 1.16, 56), MV.mat(0xd6c49a, { rough: 1 }));
      bank.rotation.x = -Math.PI / 2;
      bank.scale.set(rx, rz, 1);
      bank.position.y = 0.024;
      g.add(bank);
      // 돌 — 물가를 따라
      var stones = [];
      for (var i = 0; i < 36; i++) {
        var a = i / 36 * Math.PI * 2;
        stones.push({ x: Math.cos(a) * rx * 1.08, y: 0.1, z: Math.sin(a) * rz * 1.08,
          s: 0.6 + (i % 3) * 0.22, sy: 0.7, ry: a });
      }
      MV.inst(g, MV.sphGeo(0.3, 6, 4), MV.mat(0xa9a695, { flat: true, rough: 0.95 }), stones, { shadow: false });
      // 수련 — 잎 몇 장과 분홍 꽃
      var pads = [], lilies = [];
      for (var p = 0; p < 9; p++) {
        var pa = p * 2.399, pr = 0.66 * Math.sqrt((p + 0.5) / 9);
        pads.push({ x: Math.cos(pa) * rx * pr, y: 0.045, z: Math.sin(pa) * rz * pr, s: 0.7 + (p % 3) * 0.22, sy: 0.25 });
        if (p % 3 === 0) lilies.push({ x: Math.cos(pa) * rx * pr, y: 0.075, z: Math.sin(pa) * rz * pr, s: 0.9 });
      }
      MV.inst(g, new T.CircleGeometry(0.26, 10), MV.mat(0x4f9a58, { rough: 0.85 }), pads, { shadow: false });
      MV.inst(g, MV.sphGeo(0.08, 6, 5), MV.mat(0xffc0d4, { rough: 0.7 }), lilies, { shadow: false });
      // 갈대 — 물가 두 군데
      var reeds = [];
      [[0.35, 2.2], [2.4, 2.1], [4.1, 2.3]].forEach(function (rp, rk) {
        for (var r = 0; r < 9; r++) {
          var ra = rp[0] + (r - 4) * 0.05;
          reeds.push({ x: Math.cos(ra) * rx * 1.02, y: 0.24, z: Math.sin(ra) * rz * 1.02,
            s: 0.8 + (r % 3) * 0.25, sy: 1.2 });
        }
      });
      MV.inst(g, MV.coneGeo(0.05, 0.62, 3), MV.mat(0x8fbf6a, { flat: true, rough: 0.95 }), reeds, { shadow: false });
      // 나무다리 — 짧은 축을 가로지른다
      var bridge = MV.group(g, 0, 0, 0, 0);
      for (var b = 0; b < 7; b++) {
        MV.box(bridge, 0.24, 0.07, 1.9, null, -0.72 + b * 0.24, 0.34, 0, { material: MV.mat(0xb5875a, { rough: 0.9 }) });
      }
      [-0.94, 0.94].forEach(function (z) {
        MV.box(bridge, 1.7, 0.06, 0.07, null, 0, 0.72, z, { material: MV.mat(0x9c7048, { rough: 0.9 }) });
        [-0.7, 0.0, 0.7].forEach(function (x) {
          MV.box(bridge, 0.06, 0.42, 0.06, null, x, 0.52, z, { material: MV.mat(0x9c7048, { rough: 0.9 }) });
          MV.box(bridge, 0.06, 0.5, 0.06, null, x, 0.18, z, { material: MV.mat(0x9c7048, { rough: 0.9 }) });
        });
      });
      MV.flatten(g);
    })();

    // ------------------------------------------------------------ 공원 정자 (북동쪽)
    (function pavilion() {
      var c = [33.84, -4.92];
      MV.logProp('pavilion', c[0], c[1], 1.6);
      var g = MV.group(MV.root, c[0], 0, c[1], -0.85);
      MV.cyl(g, 1.25, 1.35, 0.22, null, 0, 0.11, 0, { material: MV.mat(0xe4d3b0, { rough: 0.9 }), seg: 20 });
      MV.cyl(g, 1.1, 1.1, 0.12, null, 0, 0.28, 0, { material: MV.mat(0xc9b48d, { rough: 0.9 }), seg: 20 });
      for (var i = 0; i < 6; i++) {
        var a = i / 6 * Math.PI * 2;
        MV.cyl(g, 0.07, 0.08, 1.5, 0xfaf3e2, Math.cos(a) * 1.02, 1.05, Math.sin(a) * 1.02, { seg: 7, rough: 0.85 });
      }
      MV.cone(g, 1.5, 0.8, null, 0, 2.15, 0, { material: MV.mat(0xd9694f, { rough: 0.75 }), seg: 6 });
      MV.sph(g, 0.1, 0xffd166, 0, 2.6, 0, { wseg: 8, hseg: 6, material: MV.mat(0xffd166, { metal: 0.6, rough: 0.4 }) });
      for (var b = 0; b < 4; b++) {
        var ba = b / 4 * Math.PI * 2 + 0.4;
        MV.box(g, 0.6, 0.07, 0.24, null, Math.cos(ba) * 0.72, 0.42, Math.sin(ba) * 0.72, { material: MV.mat(0xc08a55, { rough: 0.88 }), ry: -ba });
      }
      MV.flatten(g);
    })();

    // ------------------------------------------------------------ 덩굴 아치 (꽃밭 입구)
    (function arbor() {
      var c = [31.3, 6.5];
      MV.logProp('arbor', c[0], c[1], 0.6);
      var g = MV.group(MV.root, c[0], 0, c[1], -0.9);
      var wood = MV.mat(0xb07a4e, { rough: 0.9 });
      [-0.85, 0.85].forEach(function (x) {
        MV.box(g, 0.1, 1.95, 0.1, null, x, 0.97, 0, { material: wood });
      });
      var arch = new T.Mesh(new T.TorusGeometry(0.85, 0.07, 6, 20, Math.PI), wood);
      arch.position.y = 1.95;
      arch.castShadow = true;
      g.add(arch);
      var blooms = [];
      for (var i = 0; i <= 14; i++) {
        var a = Math.PI * i / 14;
        blooms.push({ x: Math.cos(a) * 0.85, y: 1.95 + Math.sin(a) * 0.85, z: (i % 2 ? 0.06 : -0.06), s: 0.8 + (i % 3) * 0.2 });
      }
      MV.inst(g, MV.sphGeo(0.1, 5, 4), MV.mat(0xf7b6cb, { flat: true, rough: 0.9 }), blooms, { shadow: false });
    })();

    // ------------------------------------------------------------ 조형물 (광장 북쪽)
    (function sculpture() {
      var c = [24.0, -7.0];
      MV.logProp('statue', c[0], c[1], 0.7);
      var g = MV.group(MV.root, c[0], 0, c[1], 0.3);
      MV.cyl(g, 0.52, 0.64, 0.24, null, 0, 0.12, 0, { material: MV.mat(0xd9cbb0, { rough: 0.9 }), seg: 8 });
      MV.sph(g, 0.44, null, 0, 0.66, 0, { wseg: 9, hseg: 7, material: MV.mat(0xe7e0cf, { rough: 0.85 }) });
      MV.cone(g, 0.3, 0.66, null, 0, 1.28, 0, { material: MV.mat(0xc9bea6, { rough: 0.85 }), seg: 5 });
      MV.sph(g, 0.15, null, 0, 1.68, 0, { wseg: 7, hseg: 5, material: MV.mat(0x8fd6b4, { metal: 0.4, rough: 0.4 }) });
      MV.flatten(g);
    })();

    // ------------------------------------------------------------ 꽃밭 (남동쪽)
    (function meadow() {
      var c = [34.97, 8.53], rx = 3.3, rz = 2.7;
      MV.logProp('meadow', c[0], c[1], 3.2);
      var g = MV.group(MV.root, c[0], 0, c[1], 0.35);
      // 흙 테두리
      var soil = new T.Mesh(new T.CircleGeometry(1, 40), MV.mat(0xbfa77a, { rough: 1 }));
      soil.rotation.x = -Math.PI / 2; soil.scale.set(rx, rz, 1); soil.position.y = 0.023;
      soil.receiveShadow = true;
      g.add(soil);
      var inner = new T.Mesh(new T.CircleGeometry(1, 40), MV.mat(0x9fc46f, { rough: 0.98 }));
      inner.rotation.x = -Math.PI / 2; inner.scale.set(rx * 0.9, rz * 0.9, 1); inner.position.y = 0.026;
      g.add(inner);
      // 테두리 돌
      var edge = [];
      for (var i = 0; i < 30; i++) {
        var a = i / 30 * Math.PI * 2;
        edge.push({ x: Math.cos(a) * rx, y: 0.07, z: Math.sin(a) * rz, s: 0.5 + (i % 3) * 0.14, sy: 0.6, ry: a });
      }
      MV.inst(g, MV.sphGeo(0.22, 5, 4), MV.mat(0xbdb29c, { flat: true, rough: 0.98 }), edge, { shadow: false });
      // 꽃 — 색 네 가지를 돌려 심는다
      var cols = [0xff7ba6, 0xffc94d, 0xfff6ee, 0xb98bef];
      var buckets = [[], [], [], []];
      for (var f = 0; f < 210; f++) {
        var fa = f * 2.399, fr = Math.sqrt((f + 0.5) / 210);
        buckets[f % 4].push({ x: Math.cos(fa) * rx * 0.88 * fr, y: 0.11 + (f % 3) * 0.025, z: Math.sin(fa) * rz * 0.88 * fr, s: 0.9 + (f % 4) * 0.16 });
      }
      buckets.forEach(function (items, ci) {
        MV.inst(g, MV.sphGeo(0.075, 6, 5), MV.mat(cols[ci], { rough: 0.85 }), items, { shadow: false });
      });
      MV.flatten(g);
    })();

    // 보금자리 집 15채 — 한 고리(24° 간격). 마을 로봇 10채 + 역할 로봇 5채.
    MV.houses = [];
    for (var slot = 0; slot < 15; slot++) {
      var c = MV.slotPos(slot, 1.0);
      var owner = slot < 10 ? slot : (10 + (slot % 5));
      var house = MV.makeHouse(MV.root, {
        x: c[0], z: c[1], color: OWNER[owner % 10], lookAt: [CX, CZ], house: slot,
        style: slot % 20
      });
      MV.houses.push({ group: house, slot: slot, x: c[0], z: c[1], style: slot % 20 });
    }

    MV.buildPlayground();

    // 마을 표지판 (동쪽 길목)
    (function villageSign() {
      var g = MV.group(MV.root, 60.4, 0, 7.4, -0.35);
      [-0.85, 0.85].forEach(function (x) {
        MV.cyl(g, 0.1, 0.12, 2.2, 0x8a6642, x, 1.1, 0, { seg: 8, rough: 0.9 });
        MV.cone(g, 0.14, 0.16, null, x, 2.26, 0, { material: MV.mat(0x7a5a3a, { rough: 0.9 }), seg: 8 });
      });
      MV.box(g, 2.0, 1.05, 0.11, null, 0, 1.9, 0, { material: MV.mat(0x9c7248, { rough: 0.85 }) });
      MV.box(g, 2.12, 0.1, 0.15, null, 0, 2.46, 0, { material: MV.mat(0x7a5a3a, { rough: 0.85 }) });
      MV.textPlane(g, ['우리 마을', { text: 'LLM 펫 보금자리 15채', size: 0.5, color: '#5b4a34', weight: 600 }],
        1.78, 0, 1.9, 0.07, { px: 120, color: '#fff6e2', pad: 0.2 });
      return g;
    })();
    // 마을 입구 화분 2개
    [[63.2, 12.4], [63.2, -6.6]].forEach(function (p) {
      MV.cyl(MV.root, 0.3, 0.24, 0.5, 0xc9a276, p[0], 0.25, p[1], { seg: 12, rough: 0.9 });
      MV.flowers(MV.root, p[0], p[1], 0.3, 7, [0xff9db5, 0xffd166, 0xfff3e2], p[0]);
    });
  };

  // 동·서·북 길목(84°·276°·180°) 근처인가
  function gateNear(a, tol) {
    var gates = [84 * D2R, 276 * D2R, 204 * D2R, 156 * D2R];
    for (var i = 0; i < gates.length; i++) {
      var d = Math.abs(((a - gates[i] + Math.PI * 3) % (Math.PI * 2)) - Math.PI);
      if (d < tol) return true;
    }
    return false;
  }

  // 집 한 채의 모양을 바꾼다(로봇이 집을 올리면 성향에 맞는 새 모양).
  MV.setHouseStyle = function (idx, style) {
    var h = MV.houses && MV.houses[idx];
    if (!h || h.style === style) return false;
    var parent = h.group.parent;
    var rot = h.group.rotation.y;
    parent.remove(h.group);
    var owner = idx < 10 ? idx : (10 + (idx % 5));
    var g = MV.makeHouse(parent, {
      x: h.x, z: h.z, color: OWNER[owner % 10], lookAt: [CX, CZ], house: h.slot, style: style
    });
    g.rotation.y = rot;
    h.group = g;
    h.style = style;
    return true;
  };
})();
