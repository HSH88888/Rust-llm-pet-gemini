/* harbor.js : 강 · 항구(선착장) · 유람선 — v4.2.0
 *
 * 사용자가 사진에 표시한 **왼쪽 강변과 공원 사이 공터**에 항구를 만들고, 강물 위에 유람선을
 * 띄웠다. 강은 예전에 원경(core.js distantForest)에서 마을 북쪽 100m 를 동서로 흘렀는데,
 * 놀이공원을 4배로 넓히면서 그 자리를 공원이 차지해 **마을 대지 서쪽 가장자리를 따라 남북으로**
 * 흐르게 옮겼다. 좌표는 모두 layout.rs 의 RIVER_* · HARBOR* · SHIP_* · CRUISE_* 와 같은 값이다.
 */
(function () {
  'use strict';
  var T = window.THREE;
  var MV = window.MV;
  var RIDES = MV.rides = window.MV.rides || (window.MV.rides = {});

  // ---------------------------------------------------------------- 강
  var RIVER_PTS = [
    [-118.0, -260.0], [-126.0, -212.0], [-132.0, -170.0], [-135.0, -128.0],
    [-135.0, -92.0], [-134.0, -56.0], [-136.0, -18.0], [-142.0, 20.0],
    [-154.0, 60.0], [-172.0, 106.0], [-198.0, 156.0], [-238.0, 220.0]
  ];
  var RIVER_HALF_W = 17.0;

  var HARBOR = { x: -105.0, z: -76.0, hw: 3.4, hd: 2.6 };
  var QUAY = { x0: -118.0, x1: -113.0, z0: -82.0, z1: -56.0, y: 0.32 };
  var STAND = { x: -107.4, z: -69.0 };
  var DOCK = { x: -123.0, z: -69.0 };
  var SHIP_LEN = 16.0, SHIP_HALF_W = 2.6;

  // 운항표 — layout.rs CRUISE_* 와 같은 값(정박 10 · 북상 18 · 먼 나루 8 · 남하 18 · 정박 6)
  var DOCK_S = 10.0, RUN_S = 18.0, FAR_S = 8.0, BACK_S = 18.0, END_S = 6.0;
  var CYCLE = DOCK_S + RUN_S + FAR_S + BACK_S + END_S;
  var ROUTE = [[-123.0, -69.0], [-129.0, -98.0], [-133.0, -128.0], [-133.5, -150.0]];

  function routePoint(u) {
    var seg = [], total = 0, i;
    for (i = 0; i < 3; i++) {
      var d = Math.hypot(ROUTE[i + 1][0] - ROUTE[i][0], ROUTE[i + 1][1] - ROUTE[i][1]);
      seg.push(d); total += d;
    }
    var want = Math.max(0, Math.min(1, u)) * total;
    for (i = 0; i < 3; i++) {
      if (want <= seg[i] || i === 2) {
        var t = seg[i] > 1e-3 ? Math.max(0, Math.min(1, want / seg[i])) : 0;
        return [ROUTE[i][0] + (ROUTE[i + 1][0] - ROUTE[i][0]) * t,
          ROUTE[i][1] + (ROUTE[i + 1][1] - ROUTE[i][1]) * t];
      }
      want -= seg[i];
    }
    return ROUTE[3];
  }

  /** 유람선 위치(월드 x,z)와 뱃머리 방향 yaw — layout::cruise_pose 와 같은 식. */
  function cruisePose(clock) {
    var t = ((clock % CYCLE) + CYCLE) % CYCLE;
    var u, north;
    if (t < DOCK_S) { u = 0; north = true; }
    else if (t < DOCK_S + RUN_S) { u = (t - DOCK_S) / RUN_S; north = true; }
    else if (t < DOCK_S + RUN_S + FAR_S) { u = 1; north = true; }
    else if (t < DOCK_S + RUN_S + FAR_S + BACK_S) { u = 1 - (t - DOCK_S - RUN_S - FAR_S) / BACK_S; north = false; }
    else { u = 0; north = false; }
    var s = u * u * (3 - 2 * u);
    var a = routePoint(s), b = routePoint(Math.min(1, s + 0.02)), c = routePoint(Math.max(0, s - 0.02));
    var dx = b[0] - c[0], dz = b[1] - c[1];
    if (!north) { dx = -dx; dz = -dz; }
    var yaw = (Math.abs(dx) + Math.abs(dz) < 1e-4) ? Math.PI : Math.atan2(dx, dz);
    return { x: a[0], z: a[1], yaw: yaw };
  }
  MV.cruisePose = cruisePose;

  // ---------------------------------------------------------------- 강물 그리기
  function riverLine() {
    var pts = [];
    var curve = new T.CatmullRomCurve3(RIVER_PTS.map(function (p) {
      return new T.Vector3(p[0], 0, p[1]);
    }), false, 'catmullrom', 0.5);
    var n = 160;
    for (var i = 0; i <= n; i++) {
      var q = curve.getPoint(i / n);
      pts.push([q.x, q.z]);
    }
    return pts;
  }

  function river() {
    var pts = riverLine();
    // 둑(모래) → 얕은 물 → 넓은 수면
    MV.ribbon(MV.far, pts, RIVER_HALF_W + 2.2, 0.012, 0xdccd96, { rough: 1 });
    MV.ribbon(MV.far, pts, RIVER_HALF_W + 0.4, 0.03, 0xa6e0ee, { rough: 0.5 });
    var water = MV.ribbon(MV.far, pts, RIVER_HALF_W, 0.045, 0x5fb6d4, { rough: 0.16, metal: 0.42 });
    water.material.transparent = true;
    water.material.opacity = 0.95;
    MV.river = water;
    // 물결 — 잔잔한 흰 줄 몇 개
    var rippleMat = new T.MeshBasicMaterial({ color: 0xeaf7ff, transparent: true, opacity: 0.35 });
    for (var k = 0; k < 26; k++) {
      var t = (k * 0.037) % 1;
      var p = pts[Math.floor(t * (pts.length - 1))];
      var side = (k % 2 ? 1 : -1) * (3 + (k % 5) * 2.4);
      MV.box(MV.far, 2.4 + (k % 3) * 1.6, 0.01, 0.12, null, p[0] + side, 0.06, p[1] + (k % 4) * 1.2, { material: rippleMat, ry: 0.4, shadow: false });
    }
  }

  // ---------------------------------------------------------------- 부두 · 대합실 · 유람선
  function quay() {
    var g = MV.group(MV.root, 0, 0, 0, 0);
    var w = QUAY.x1 - QUAY.x0, d = QUAY.z1 - QUAY.z0;
    var cx = (QUAY.x0 + QUAY.x1) / 2, cz = (QUAY.z0 + QUAY.z1) / 2;
    var wood = MV.mat(0xb98f5e, { rough: 0.9 });
    var woodDark = MV.mat(0x8d6a44, { rough: 0.9 });
    // 데크 — 콘크리트 기단 + 나무 판
    MV.box(g, w + 0.6, 0.34, d + 0.6, null, cx, 0.17, cz, { material: MV.mat(0xd9d2c4, { rough: 0.92 }) });
    MV.box(g, w, 0.14, d, null, cx, QUAY.y, cz, { material: wood });
    for (var z = QUAY.z0 + 0.5; z < QUAY.z1 - 0.3; z += 0.62) {
      MV.box(g, w - 0.1, 0.05, 0.5, null, cx, QUAY.y + 0.1, z, { material: woodDark, shadow: false });
    }
    // 물속 말뚝
    for (var pz = QUAY.z0 + 1.4; pz < QUAY.z1 - 0.6; pz += 3.4) {
      [-0.5, 0.5].forEach(function (s) {
        MV.cyl(g, 0.16, 0.18, 2.2, 0x6f5236, QUAY.x0 + s * w * 0.9, 0.2, pz, { seg: 7, material: MV.mat(0x6f5236, { rough: 0.95 }) });
      });
    }
    // 계류 말뚝(볼라드) — 배를 매는 자리
    for (var bz = QUAY.z0 + 3.0; bz < QUAY.z1 - 1.0; bz += 5.2) {
      MV.cyl(g, 0.16, 0.2, 0.5, null, QUAY.x0 + 0.5, QUAY.y + 0.32, bz, { seg: 10, material: MV.mat(0x4a4f57, { metal: 0.4, rough: 0.6 }) });
      MV.sph(g, 0.2, 0x3d434a, QUAY.x0 + 0.5, QUAY.y + 0.58, bz, { wseg: 8, hseg: 6, material: MV.mat(0x3d434a, { metal: 0.4, rough: 0.55 }) });
    }
    // 난간 (부두 둘레)
    for (var rz = QUAY.z0 + 0.4; rz <= QUAY.z1 - 0.4; rz += 2.0) {
      MV.cyl(g, 0.05, 0.05, 1.0, 0xe8dcc4, QUAY.x1 - 0.25, QUAY.y + 0.5, rz, { seg: 6 });
    }
    MV.box(g, 0.09, 0.09, d - 0.4, null, QUAY.x1 - 0.25, QUAY.y + 1.0, cz, { material: MV.mat(0xe8dcc4, { rough: 0.8 }), shadow: false });
    // 건널판(갱웨이) — 부두에서 배로
    MV.box(g, 3.4, 0.1, 1.5, null, QUAY.x0 - 1.4, QUAY.y + 0.3, DOCK.z, { material: woodDark, rz: 0.04 });
    // 짐수레 · 벤치 · 가로등
    MV.bench(QUAY.x1 - 1.6, QUAY.z0 + 3.2, -Math.PI / 2);
    MV.bench(QUAY.x1 - 1.6, QUAY.z1 - 3.4, -Math.PI / 2);
    MV.lamp(STAND.x + 2.4, STAND.z - 5.0, 2.6);
    MV.lamp(STAND.x + 2.4, STAND.z + 5.0, 2.6);
    MV.box(g, 1.1, 0.7, 0.8, null, QUAY.x1 - 2.2, QUAY.y + 0.5, QUAY.z1 - 7.0, { material: MV.mat(0xc08a55, { rough: 0.9 }), ry: 0.4 });
    return g;
  }

  function hall() {
    var g = MV.group(MV.root, HARBOR.x, 0, HARBOR.z, 0);
    var wall = MV.mat(0xfdf4e2, { rough: 0.86 });
    var roof = MV.mat(0x3f7f8c, { rough: 0.7 });
    var wood = MV.mat(0xa9774d, { rough: 0.85 });
    // 대합실 본체 — 문은 남쪽(정면)
    MV.box(g, HARBOR.hw * 2, 2.6, HARBOR.hd * 2, null, 0, 1.3, 0, { material: wall });
    MV.box(g, HARBOR.hw * 2 + 1.2, 0.22, HARBOR.hd * 2 + 1.2, null, 0, 2.7, 0, { material: roof });
    MV.box(g, HARBOR.hw * 2 + 1.4, 0.16, HARBOR.hd * 2 + 1.4, null, 0, 2.88, 0, { material: MV.mat(0xfff0d8, { rough: 0.8 }) });
    // 앞 창구 · 문
    MV.box(g, 2.0, 1.6, 0.1, null, 0, 0.8, HARBOR.hd + 0.02, { material: MV.mat(0x5b7f8a, { rough: 0.5 }) });
    MV.box(g, 1.4, 0.8, 0.08, null, -1.4, 1.5, HARBOR.hd + 0.05, { material: MV.mat(0x9fd4e0, { metal: 0.45, rough: 0.15 }) });
    MV.textPlane(g, ['매표'], 1.2, -1.4, 2.2, HARBOR.hd + 0.07, { px: 90, color: '#37414a', pad: 0.2, bg: 'rgba(255,246,226,0.95)' });
    // 간판 '항구'
    MV.box(g, 4.6, 0.9, 0.16, null, 0, 3.5, HARBOR.hd - 0.2, { material: MV.mat(0x26424a, { rough: 0.7 }) });
    MV.textPlane(g, [{ text: '항구', size: 0.8, color: '#f4fff8' }, { text: '유람선 선착장', size: 0.3, color: '#bfe6ea' }],
      4.3, 0, 3.5, HARBOR.hd - 0.1, { px: 130, pad: 0.2 });
    MV.textPlane(g, ['항구'], 4.3, 0, 3.5, HARBOR.hd - 0.3, { px: 130, color: '#f4fff8', pad: 0.2, ry: Math.PI });
    [-1.8, 1.8].forEach(function (x) {
      MV.cyl(g, 0.07, 0.07, 2.8, 0xe8dcc4, x, 1.4, HARBOR.hd - 0.2, { seg: 6 });
    });
    // 벤치 · 짐 · 게시판
    MV.bench(HARBOR.x + HARBOR.hw + 1.6, HARBOR.z + 0.4, -Math.PI / 2);
    MV.box(g, 1.2, 0.6, 0.6, null, 2.2, 0.3, HARBOR.hd + 1.6, { material: wood, ry: 0.3 });
    MV.box(g, 1.0, 1.4, 0.08, null, -2.6, 0.9, HARBOR.hd + 1.4, { material: MV.mat(0xf4efe2, { rough: 0.85 }), ry: 0.2 });
    MV.textPlane(g, ['유람선 시간표'], 0.9, -2.6, 1.1, HARBOR.hd + 1.45, { px: 80, color: '#3b3a33', pad: 0.18 });
    return g;
  }

  /** 유람선 — 선체 · 1층 선실 창문 · 2층 갑판 난간 · 굴뚝 · 뱃머리. 로컬 +z 가 뱃머리. */
  function cruiseShip() {
    var g = new T.Group();
    var white = MV.mat(0xfbfdff, { rough: 0.55 });
    var hullRed = MV.mat(0xb0403a, { rough: 0.7 });
    var deck = MV.mat(0xd8c9a8, { rough: 0.85 });
    var trim = MV.mat(0x2e5f74, { rough: 0.6 });
    var glass = MV.mat(0x9ed3e2, { metal: 0.5, rough: 0.12, emissive: 0x2b4650, emissiveIntensity: 0.3 });
    var steel = MV.mat(0xdfe4e8, { metal: 0.55, rough: 0.35 });
    // 선체 — 아래는 붉은 배 밑, 위는 흰 배
    MV.rbox(g, SHIP_HALF_W * 2, 1.15, SHIP_LEN - 1.4, 1.0, null, 0, 0.75, -0.2, { material: hullRed });
    MV.rbox(g, SHIP_HALF_W * 2 - 0.5, 0.5, SHIP_LEN - 1.0, 0.9, null, 0, 1.4, -0.2, { material: white });
    // 뱃머리 — 뾰족한 앞코
    var bow = new T.Mesh(MV.coneGeo(1.5, 2.1, 4), white);
    bow.rotation.x = Math.PI / 2;
    bow.position.set(0, 1.05, SHIP_LEN / 2 - 1.9);
    bow.scale.set(1.6, 1, 0.62);
    g.add(bow);
    MV.cyl(g, 0.05, 0.07, 1.6, 0xdfe4e8, 0, 2.3, SHIP_LEN / 2 - 1.4, { seg: 6, material: steel });
    MV.box(g, 0.66, 0.4, 0.03, null, 0.24, 2.9, SHIP_LEN / 2 - 1.4, { material: MV.mat(0xe0616a, { rough: 0.8 }), shadow: false });
    // 1층 갑판 바닥
    MV.box(g, SHIP_HALF_W * 2 - 0.2, 0.14, SHIP_LEN - 1.2, null, 0, 1.52, -0.2, { material: deck });
    // 1층 선실 (앞쪽) — 창문 줄
    MV.rbox(g, 3.9, 1.25, 6.4, 0.35, null, 0, 2.2, 2.2, { material: white });
    for (var k = 0; k < 5; k++) {
      var wz = 0.0 + k * 1.15;
      [-1.96, 1.96].forEach(function (sx) {
        MV.box(g, 0.06, 0.5, 0.72, null, sx, 2.35, wz, { material: glass, shadow: false });
      });
    }
    MV.box(g, 3.5, 0.5, 0.06, null, 0, 2.35, 5.42, { material: glass, shadow: false });
    // 2층 갑판 바닥 + 난간
    MV.box(g, 4.4, 0.14, 8.4, null, 0, 2.92, -0.6, { material: deck });
    for (var rz = -4.8; rz <= 3.6; rz += 1.05) {
      [-2.16, 2.16].forEach(function (sx) {
        MV.cyl(g, 0.04, 0.04, 0.9, 0xf4f7fa, sx, 3.44, rz, { seg: 5, material: steel, shadow: false });
      });
    }
    [-2.16, 2.16].forEach(function (sx) {
      MV.box(g, 0.06, 0.06, 8.6, null, sx, 3.88, -0.6, { material: MV.mat(0xf4f7fa, { rough: 0.5 }), shadow: false });
      MV.box(g, 0.06, 0.06, 8.6, null, sx, 3.5, -0.6, { material: MV.mat(0xf4f7fa, { rough: 0.5 }), shadow: false });
    });
    MV.box(g, 4.4, 0.06, 0.06, null, 0, 3.88, -4.84, { material: MV.mat(0xf4f7fa, { rough: 0.5 }), shadow: false });
    // 조타실 (2층 앞)
    MV.rbox(g, 3.0, 1.0, 2.6, 0.25, null, 0, 3.5, 3.0, { material: white });
    MV.box(g, 2.4, 0.42, 0.06, null, 0, 3.62, 4.32, { material: glass, shadow: false });
    MV.box(g, 3.2, 0.12, 2.8, null, 0, 4.02, 3.0, { material: trim, shadow: false });
    // 굴뚝
    MV.cyl(g, 0.55, 0.62, 1.5, null, 0, 4.4, -1.4, { seg: 14, material: trim });
    MV.cyl(g, 0.58, 0.58, 0.34, 0x262a30, 0, 5.05, -1.4, { seg: 14, material: MV.mat(0x262a30, { rough: 0.75 }) });
    MV.box(g, 0.9, 0.14, 0.9, null, 0, 3.64, -1.4, { material: MV.mat(0x8d3a34, { rough: 0.8 }) });
    // 구명튜브 · 펜더
    [0.0, 1.0].forEach(function (s) {
      var ring = new T.Mesh(new T.TorusGeometry(0.42, 0.12, 6, 14), MV.mat(0xff8f6b, { rough: 0.7 }));
      ring.position.set(2.55, 1.6, 1.2 - s * 5.4);
      ring.rotation.y = Math.PI / 2;
      g.add(ring);
    });
    [-2.5, 2.5].forEach(function (sx) {
      [2.4, -2.6].forEach(function (z) {
        MV.cyl(g, 0.22, 0.22, 0.5, 0x2b2b33, sx, 1.0, z, { seg: 8, rz: Math.PI / 2, material: MV.mat(0x2b2b33, { rough: 0.85 }),
          shadow: false });
      });
    });
    // 갑판 의자
    [[-1.4, -3.6], [1.4, -3.7]].forEach(function (p) {
      MV.box(g, 0.8, 0.5, 0.7, null, p[0], 3.28, p[1], { material: MV.mat(0xc06a4a, { rough: 0.75 }) });
    });
    MV.root.add(g);
    return g;
  }

  MV.buildHarbor = function () {
    river();
    quay();
    hall();
    var ship = cruiseShip();
    var home = cruisePose(0);
    ship.position.set(home.x, 0, home.z);
    ship.rotation.y = home.yaw;
    RIDES.cruise = { g: ship, dock: DOCK, len: SHIP_LEN, halfW: SHIP_HALF_W };
    return ship;
  };

  MV.HARBOR = { x: HARBOR.x, z: HARBOR.z, stand: STAND, dock: DOCK, quay: QUAY, river: RIVER_PTS, riverHalf: RIVER_HALF_W };
})();
