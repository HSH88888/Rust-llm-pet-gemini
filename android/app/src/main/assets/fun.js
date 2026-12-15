/* fun.js : 놀이공원 — v4.2.0 **4배 확장** · 정문 · 중앙 분수 광장 · 노점 거리 ·
 *          롤러코스터(트랙 2배 + 하차 통로) · 대관람차 · 회전목마 · 바이킹 ·
 *          자이로드롭 · 범퍼카 경기장(넓은 사각형 · 실제형 차량 · 주행 물리) */
(function () {
  'use strict';
  var T = window.THREE;
  var MV = window.MV;

  // 대지 북쪽 — v4.2.0 에서 **가로 2배 · 세로 2배**(면적 4배)로 넓혔다.
  //  layout.rs 의 AMUSE_* 와 반드시 같은 값이어야 한다(정문 (2,−34.5) 는 그대로).
  var PARK = { cx: 8, cz: -79, a: 80, b: 45 };
  // 정문이 타원 위에 앉는 각도 — atan2(0.9889, −0.075) ≈ 94.3°
  var GATE_T = 1.6459;
  var PLAZA = { cx: 8, cz: -58, r: 11.0 };
  var FERRIS = { cx: 58, cz: -92, r: 8.0, hub: 9.6, cabins: 12 };
  var CAROUSEL = { cx: 46, cz: -50, r: 5.6 };
  // 범퍼카 경기장 — 넓은 사각형, 입구는 동쪽(광장 쪽). layout.rs BUMPER_* 와 같은 값.
  var BUMPER = { cx: -16, cz: -56, hw: 11.5, hd: 8.5 };
  var RIDES = MV.rides = window.MV.rides = {};

  // 롤러코스터 레일 제어점 — (x, z, 높이). layout.rs COASTER_CTRL 과 같은 값.
  //  v4.2.0 — 트랙 길이 124m → 247m(약 2배).
  var COASTER_CTRL = [
    [-40.0, -60.0, 3.0], [-58.0, -64.0, 6.5], [-66.0, -84.0, 17.0],
    [-58.0, -102.0, 7.0], [-38.0, -112.0, 21.0], [-14.0, -116.0, 8.0],
    [6.0, -110.0, 18.0], [2.0, -94.0, 6.0], [-14.0, -88.0, 13.0],
    [-32.0, -84.0, 5.5], [-38.0, -70.0, 9.0], [-30.0, -60.0, 4.0]
  ];
  var STATION = { x: -40.0, z: -60.0 };
  var EXIT = { x: -34.0, z: -55.0 };

  function ex(t) { return PARK.cx + Math.cos(t) * PARK.a; }
  function ez(t) { return PARK.cz + Math.sin(t) * PARK.b; }
  function tangentAt(t) {
    var dx = -PARK.a * Math.sin(t), dz = PARK.b * Math.cos(t);
    var L = Math.hypot(dx, dz) || 1;
    return [dx / L, dz / L];
  }
  function normalAt(t) {
    var dx = Math.cos(t) / PARK.a, dz = Math.sin(t) / PARK.b;
    var L = Math.hypot(dx, dz) || 1;
    return [dx / L, dz / L];
  }
  var GATE = (function () {
    var n = normalAt(GATE_T);
    return { x: ex(GATE_T), z: ez(GATE_T), yaw: Math.atan2(n[0], n[1]), n: n };
  })();

  // 임의 두 점을 잇는 원기둥 빔
  function beam(parent, a, b, r, color, o) {
    o = o || {};
    var av = new T.Vector3(a[0], a[1], a[2]), bv = new T.Vector3(b[0], b[1], b[2]);
    var d = new T.Vector3().subVectors(bv, av);
    var L = d.length();
    var m = MV.cyl(parent, r, r, L, color, (av.x + bv.x) / 2, (av.y + bv.y) / 2, (av.z + bv.z) / 2, o);
    m.quaternion.setFromUnitVectors(new T.Vector3(0, 1, 0), d.normalize());
    return m;
  }

  function rideSign(x, z, yaw, text, w) {
    w = w || 3.0;
    var g = MV.group(MV.root, x, 0, z, yaw);
    MV.cyl(g, 0.08, 0.1, 2.1, 0x8a6642, 0, 1.05, 0, { seg: 7, rough: 0.9 });
    MV.box(g, w, 0.78, 0.1, null, 0, 2.05, 0, { material: MV.mat(0xa8533c, { rough: 0.8 }) });
    MV.box(g, w + 0.16, 0.09, 0.16, null, 0, 2.48, 0, { material: MV.mat(0x7d3d2c, { rough: 0.8 }) });
    MV.textPlane(g, [text], w - 0.18, 0, 2.05, 0.06, { px: 110, color: '#fff7e6', pad: 0.2 });
    MV.textPlane(g, [text], w - 0.18, 0, 2.05, -0.06, { px: 110, color: '#fff7e6', pad: 0.2, ry: Math.PI });
    return g;
  }

  // ---------------------------------------------------------------- 바닥 · 울타리
  function ground() {
    var outer = new T.Mesh(new T.CircleGeometry(1, 96), MV.mat(0xf0dcb2, { rough: 0.95 }));
    outer.rotation.x = -Math.PI / 2;
    outer.scale.set(PARK.a + 1.8, PARK.b + 1.8, 1);
    outer.position.set(PARK.cx, 0.018, PARK.cz);
    outer.receiveShadow = true;
    MV.root.add(outer);

    var inner = new T.Mesh(new T.CircleGeometry(1, 96), MV.mat(0xf7e7c4, { rough: 0.95 }));
    inner.rotation.x = -Math.PI / 2;
    inner.scale.set(PARK.a - 2.6, PARK.b - 2.0, 1);
    inner.position.set(PARK.cx, 0.024, PARK.cz);
    inner.receiveShadow = true;
    MV.root.add(inner);

    // 정문 대로 — 정문에서 중앙 분수 광장까지
    MV.ribbon(MV.root, [[GATE.x - 0.4, GATE.z + 0.6], [7.2, -38.0], [12.0, -42.0], [PLAZA.cx, PLAZA.cz]], 2.9, 0.03, 0xf2e0bc, { rough: 0.95 });
    MV.ribbon(MV.root, [[GATE.x - 0.4, GATE.z + 0.6], [7.2, -38.0], [12.0, -42.0], [PLAZA.cx, PLAZA.cz]], 2.45, 0.034, 0xf9efd4, { rough: 0.95 });
    // 중앙 분수 광장 바닥
    var pl = new T.Mesh(new T.CircleGeometry(PLAZA.r, 96), MV.mat(0xf9efd4, { rough: 0.94 }));
    pl.rotation.x = -Math.PI / 2;
    pl.position.set(PLAZA.cx, 0.031, PLAZA.cz);
    pl.receiveShadow = true;
    MV.root.add(pl);
    var plRing = new T.Mesh(new T.TorusGeometry(PLAZA.r, 0.11, 5, 88), MV.mat(0xdfc79a, { rough: 0.92 }));
    plRing.rotation.x = Math.PI / 2;
    plRing.position.set(PLAZA.cx, 0.04, PLAZA.cz);
    MV.root.add(plRing);

    // 광장에서 각 놀이기구로 가는 길 — layout.rs 의 road_lines 와 같은 선
    var ways = [
      [[8.0, -47.0], [-1.5, -56.0]],
      [[8.0, -47.0], [-2.0, -42.0], [-16.0, -40.0], [-28.0, -44.0], [-34.0, -52.0], [-40.0, -55.0]],
      [[8.0, -47.0], [22.0, -50.0], [36.0, -46.0], [46.0, -43.0]],
      [[8.0, -69.0], [20.0, -76.0], [34.0, -82.0], [48.8, -86.0]],
      [[8.0, -69.0], [12.0, -86.0], [16.8, -104.6]],
      [[8.0, -69.0], [24.0, -88.0], [38.0, -96.0], [41.0, -105.4]],
      [[8.0, -47.0], [26.0, -37.0], [46.0, -30.0]],
      [[2.0, -34.5], [-1.5, -56.0]]
    ];
    ways.forEach(function (w) {
      MV.ribbon(MV.root, w, 1.7, 0.028, 0xf9efd4, { rough: 0.95 });
    });
  }

  function fence() {
    var postMat = MV.mat(0xf2e6cc, { rough: 0.85 });
    // 4배로 넓힌 둘레(약 400m) — 4.5m 간격으로 기둥을 세운다.
    var N = 180;
    for (var i = 0; i < N; i++) {
      var t = i / N * Math.PI * 2;
      var da = Math.abs(((t - GATE_T) % (Math.PI * 2)));
      if (da > Math.PI) da = Math.PI * 2 - da;
      if (da < 0.085) continue;                       // 정문 자리
      var x = ex(t), z = ez(t);
      MV.cyl(MV.root, 0.075, 0.095, 1.15, null, x, 0.575, z, { material: postMat, seg: 6, rough: 0.85 });
      if (i % 2 === 0) {
        var t2 = (i + 1) / N * Math.PI * 2;
        var x2 = ex(t2), z2 = ez(t2);
        var len = Math.hypot(x2 - x, z2 - z);
        var mx = (x + x2) / 2, mz = (z + z2) / 2;
        var ry = -Math.atan2(z2 - z, x2 - x);
        MV.box(MV.root, len * 1.02, 0.055, 0.055, null, mx, 0.92, mz, { material: postMat, ry: ry, shadow: false });
        MV.box(MV.root, len * 1.02, 0.055, 0.055, null, mx, 0.55, mz, { material: postMat, ry: ry, shadow: false });
      }
    }
  }

  // ---------------------------------------------------------------- 정문 · 매표소
  function gate() {
    var g = MV.group(MV.root, GATE.x, 0, GATE.z, GATE.yaw);
    var cream = MV.mat(0xf6e6c8, { rough: 0.8 });
    var coral = MV.mat(0xf07a63, { rough: 0.68 });
    [-3.6, 3.6].forEach(function (x) {
      MV.box(g, 0.8, 5.4, 0.8, null, x, 2.7, 0, { material: cream });
      MV.box(g, 1.1, 0.26, 1.1, null, x, 5.5, 0, { material: coral });
      MV.box(g, 1.0, 0.2, 1.0, null, x, 0.12, 0, { material: MV.mat(0xdccaa8, { rough: 0.9 }) });
    });
    MV.box(g, 7.9, 1.5, 0.55, null, 0, 5.1, 0, { material: coral });
    MV.box(g, 8.3, 0.16, 0.72, null, 0, 5.94, 0, { material: MV.mat(0xffd166, { rough: 0.7 }) });
    MV.textPlane(g, [{ text: '놀이공원', size: 1.05, color: '#fffaf0' },
      { text: '테마파크 · 다섯 가지 놀이기구 · 항구 유람선', size: 0.4, color: '#ffe9c2', weight: 600 }],
      6.6, 0, 5.05, 0.3, { px: 150, pad: 0.2 });
    // 문 안쪽 입장 게이트 3칸
    [-1.5, 0, 1.5].forEach(function (x) {
      MV.box(g, 0.12, 1.1, 0.5, null, x, 0.55, 0.2, { material: MV.mat(0x8f9a9c, { rough: 0.6 }) });
    });
    // 깃발 장식
    for (var i = 0; i < 9; i++) {
      var fx = -3.4 + i * 0.85;
      MV.sph(g, 0.14, [0xff9d8a, 0xffd166, 0x8fd6b4, 0x9fc2f2, 0xc7a9ef][i % 5], fx, 4.28, 0.34, { wseg: 6, hseg: 5 });
    }

    // 매표소 — v4.2.0 자리 (12, −40)
    var t = MV.group(MV.root, 12.0, 0, -40.0, -0.55);
    MV.box(t, 2.4, 2.1, 2.0, null, 0, 1.05, 0, { material: MV.mat(0xfff0d8, { rough: 0.85 }) });
    MV.box(t, 2.8, 0.22, 2.4, null, 0, 2.24, 0, { material: MV.mat(0x6fa8f0, { rough: 0.7 }) });
    MV.box(t, 1.7, 0.8, 0.08, null, 0, 1.45, 1.02, { material: MV.mat(0x9fd4e0, { metal: 0.5, rough: 0.15 }) });
    MV.textPlane(t, ['매표소'], 1.5, 0, 0.92, 1.04, { px: 100, color: '#37342e', pad: 0.22, bg: 'rgba(255,246,226,0.95)' });
    MV.textPlane(t, ['매표소'], 1.5, 0, 1.98, 1.04, { px: 100, color: '#36404a', pad: 0.22, bg: 'rgba(255,246,226,0.95)' });
  }

  // ---------------------------------------------------------------- 중앙 분수 광장
  function centerFountain() {
    var g = MV.group(MV.root, PLAZA.cx, 0, PLAZA.cz, 0);
    var stone = MV.mat(0xf6ecd8, { rough: 0.8 });
    var stoneDark = MV.mat(0xdcc7a6, { rough: 0.86 });
    var waterMat = new T.MeshStandardMaterial({ color: 0x8fd6e6, roughness: 0.12, metalness: 0.5 });
    // 큰 원형 수반
    MV.cyl(g, 2.7, 2.9, 0.5, null, 0, 0.25, 0, { material: stone, seg: 48 });
    MV.cyl(g, 2.62, 2.62, 0.1, null, 0, 0.5, 0, { material: waterMat, seg: 48 });
    var rim = new T.Mesh(new T.TorusGeometry(2.74, 0.13, 10, 56), stoneDark);
    rim.rotation.x = Math.PI / 2; rim.position.y = 0.53; rim.castShadow = true;
    g.add(rim);
    // 2단 구조
    MV.cyl(g, 0.55, 0.75, 0.8, null, 0, 0.9, 0, { material: stoneDark, seg: 22 });
    MV.cyl(g, 1.5, 1.1, 0.22, null, 0, 1.36, 0, { material: stone, seg: 32 });
    MV.cyl(g, 1.42, 1.42, 0.08, null, 0, 1.46, 0, { material: waterMat, seg: 32 });
    var bowlRim = new T.Mesh(new T.TorusGeometry(1.5, 0.09, 8, 40), stoneDark);
    bowlRim.rotation.x = Math.PI / 2; bowlRim.position.y = 1.45;
    g.add(bowlRim);
    MV.cyl(g, 0.16, 0.24, 0.9, null, 0, 1.9, 0, { material: stoneDark, seg: 16 });
    var jet = new T.Mesh(MV.cylGeo(0.05, 0.12, 2.2, 10),
      new T.MeshStandardMaterial({ color: 0xeafaff, roughness: 0.05, metalness: 0.4, transparent: true, opacity: 0.72 }));
    jet.position.y = 3.0;
    g.add(jet);
    MV.sph(g, 0.24, null, 0, 4.12, 0, { material: new T.MeshBasicMaterial({ color: 0xf4feff, transparent: true, opacity: 0.85 }) });
    for (var d = 0; d < 22; d++) {
      var a = d / 22 * Math.PI * 2;
      var rr = 0.5 + (d % 4) * 0.36;
      MV.sph(g, 0.045, null, Math.cos(a) * rr, 3.5 + (d % 3) * 0.24, Math.sin(a) * rr,
        { material: new T.MeshBasicMaterial({ color: 0xf4feff, transparent: true, opacity: 0.85 }) });
    }
    // 물줄기 4방향
    for (var s = 0; s < 4; s++) {
      var sa = s / 4 * Math.PI * 2 + 0.4;
      var jet2 = MV.cyl(g, 0.03, 0.05, 1.0, null, Math.cos(sa) * 1.0, 0.9, Math.sin(sa) * 1.0,
        { material: new T.MeshStandardMaterial({ color: 0xeafaff, roughness: 0.06, transparent: true, opacity: 0.6 }), seg: 6 });
      jet2.rotation.z = Math.cos(sa) * 0.25;
      jet2.rotation.x = -Math.sin(sa) * 0.25;
    }
    // 광장 벤치 · 가로등 · 꽃
    for (var b = 0; b < 8; b++) {
      var ba = b / 8 * Math.PI * 2 + 0.2;
      MV.bench(PLAZA.cx + Math.cos(ba) * 7.6, PLAZA.cz + Math.sin(ba) * 7.6, -ba + Math.PI / 2);
    }
    for (var l = 0; l < 6; l++) {
      var la = l / 6 * Math.PI * 2 + 1.0;
      MV.lamp(PLAZA.cx + Math.cos(la) * 9.3, PLAZA.cz + Math.sin(la) * 9.3, 2.8);
    }
    var cols = [0xff9db5, 0xffd166, 0xfff8f0, 0xc79bf0, 0xff8f6b];
    for (var f = 0; f < 20; f++) {
      var fa = (f * 2.399) % (Math.PI * 2), fr = 4.0 + (f % 5) * 0.7;
      MV.sph(g, 0.14, cols[f % 5], Math.cos(fa) * fr, 0.08, Math.sin(fa) * fr, { rough: 0.85, wseg: 6, hseg: 4, shadow: false });
    }
    rideSign(PLAZA.cx + 14.0, PLAZA.cz + 3.0, -0.9, '중앙 분수 광장', 4.2);
  }

  // ---------------------------------------------------------------- 노점 거리
  function stallRow() {
    var cols = [[0xff9d8a, 0xfff3d8], [0x8fd6b4, 0xf4fff8], [0xffd166, 0xfff8e2],
      [0x9fc2f2, 0xf2f8ff], [0xc7a9ef, 0xfaf4ff]];
    var start = [GATE.x + 1.2, GATE.z - 3.0], end = [PLAZA.cx - 1.0, PLAZA.cz + 3.6];
    var vx = end[0] - start[0], vz = end[1] - start[1];
    var L = Math.hypot(vx, vz);
    vx /= L; vz /= L;
    var nx = -vz, nz = vx;
    var ts = [0.16, 0.36, 0.56, 0.76];
    ts.forEach(function (t, i) {
      var px = start[0] + (end[0] - start[0]) * t + nx * 4.6;
      var pz = start[1] + (end[1] - start[1]) * t + nz * 4.6;
      var yaw = Math.atan2(-nx, -nz);          // 진열대가 대로를 향한다
      var g = MV.group(MV.root, px, 0, pz, yaw);
      var c = cols[i % 5];
      // 본체 · 카운터
      MV.box(g, 2.6, 0.95, 1.5, null, 0, 0.48, 0, { material: MV.mat(0xe8d8b8, { rough: 0.9 }) });
      MV.box(g, 2.7, 0.12, 1.6, null, 0, 0.98, 0, { material: MV.mat(0xc9ab7e, { rough: 0.9 }) });
      MV.box(g, 2.2, 0.5, 0.1, null, 0, 1.16, 0.72, { material: MV.mat(0xd8b98d, { rough: 0.9 }) });
      // 기둥 4개 · 줄무늬 차양
      [[-1.25, -0.65], [1.25, -0.65], [-1.25, 0.65], [1.25, 0.65]].forEach(function (p) {
        MV.cyl(g, 0.045, 0.045, 2.3, 0xf6ecd8, p[0], 1.15, p[1], { seg: 6 });
      });
      for (var k = 0; k < 5; k++) {
        MV.box(g, 0.54, 0.09, 1.8, null, -1.08 + k * 0.54, 2.3, 0,
          { material: MV.mat(k % 2 ? c[0] : c[1], { rough: 0.8 }), rx: 0.05 });
      }
      MV.box(g, 2.9, 0.14, 0.1, null, 0, 2.42, 0.92, { material: MV.mat(c[0], { rough: 0.8 }) });
      // 진열 상품
      MV.sph(g, 0.2, 0xffd166, -0.7, 1.12, 0.5, { wseg: 7, hseg: 6 });
      MV.sph(g, 0.17, 0xff8f6b, -0.2, 1.1, 0.52, { wseg: 7, hseg: 6 });
      MV.box(g, 0.3, 0.3, 0.3, null, 0.4, 1.14, 0.5, { material: MV.mat(0x8fd6b4, { rough: 0.8 }), ry: 0.3 });
      MV.sph(g, 0.15, 0xc7a9ef, 0.9, 1.1, 0.5, { wseg: 7, hseg: 6 });
      // 간판
      MV.textPlane(g, [['풍선 · 솜사탕', '군것질', '기념품', '아이스크림'][i % 4]], 1.9, 0, 1.72, 0.76,
        { px: 90, color: '#4a3a2a', pad: 0.24, bg: 'rgba(255,247,232,0.94)' });
    });
    // 노점 거리 안내 · 깃발 줄
    rideSign(GATE.x + 3.6, GATE.z - 7.6, GATE.yaw + 0.9, '노점 거리', 3.2);
    for (var f = 0; f < 7; f++) {
      var t2 = 0.1 + f * 0.11;
      var fx = start[0] + (end[0] - start[0]) * t2;
      var fz = start[1] + (end[1] - start[1]) * t2;
      MV.cyl(MV.root, 0.03, 0.03, 0.02, 0xf6ecd8, fx, 3.4, fz, { seg: 4 });
      MV.sph(MV.root, 0.1, [0xff9d8a, 0xffd166, 0x8fd6b4, 0x9fc2f2, 0xc7a9ef][f % 5], fx, 3.36, fz,
        { wseg: 6, hseg: 5, shadow: false });
    }
  }

  // ---------------------------------------------------------------- 대관람차
  function ferrisWheel() {
    var g = MV.group(MV.root, FERRIS.cx, 0, FERRIS.cz, 0.28);
    var steel = MV.mat(0xe4e8ec, { metal: 0.55, rough: 0.35 });
    var accent = MV.mat(0xff8f7a, { rough: 0.6 });
    // 기단 · 다리 (A자)
    MV.cyl(g, 6.2, 6.4, 0.3, null, 0, 0.15, 0, { material: MV.mat(0xcdc6b6, { rough: 0.92 }), seg: 28 });
    [-1, 1].forEach(function (s) {
      [-4.0, 4.0].forEach(function (z) {
        beam(g, [s * 2.6, 0.2, z], [s * 0.5, FERRIS.hub, 0], 0.17, 0xe4e8ec, { material: steel, seg: 8 });
      });
    });
    MV.box(g, 1.4, 0.5, 8.6, null, 0, 0.24, 0, { material: MV.mat(0xbfc7cc, { rough: 0.9 }) });
    // 보조 기둥·가새 — 원경에서 성기지 않게
    [-1, 1].forEach(function (sx) {
      [-4.0, -1.4, 1.4, 4.0].forEach(function (z) {
        beam(g, [sx * 2.6, 0.2, z], [sx * 0.9, FERRIS.hub * 0.55, z * 0.5], 0.07, 0xe4e8ec, { material: steel, seg: 5 });
      });
      beam(g, [sx * 2.6, 0.4, -4.0], [sx * 2.6, 0.4, 4.0], 0.06, 0xdfe4e8, { seg: 5, shadow: false });
      beam(g, [sx * 2.2, FERRIS.hub * 0.75, -2.2], [sx * 2.2, FERRIS.hub * 0.75, 2.2], 0.05, 0xdfe4e8, { seg: 5, shadow: false });
    });
    // 바퀴 테 2개 (양쪽) — 회전하는 wheel 그룹에 담는다(앱이 돌린다).
    var wheel = MV.group(g, 0, FERRIS.hub, 0, 0);
    [-0.75, 0.75].forEach(function (dz) {
      var rim = new T.Mesh(new T.TorusGeometry(FERRIS.r, 0.22, 6, 48), steel);
      rim.position.set(0, 0, dz);
      rim.castShadow = true;
      wheel.add(rim);
      var rim2 = new T.Mesh(new T.TorusGeometry(FERRIS.r - 0.7, 0.08, 5, 40), steel);
      rim2.position.set(0, 0, dz);
      wheel.add(rim2);
    });
    MV.cyl(g, 0.55, 0.55, 1.9, null, 0, FERRIS.hub, 0, { material: steel, seg: 14, rx: Math.PI / 2 });
    var cabs = [];
    for (var i = 0; i < FERRIS.cabins; i++) {
      var a = i / FERRIS.cabins * Math.PI * 2;
      var px = Math.cos(a) * FERRIS.r, py = FERRIS.hub + Math.sin(a) * FERRIS.r;
      [-0.75, 0.75].forEach(function (dz) {
        var spoke = beam(wheel, [0, 0, dz * 0.35], [px, py - FERRIS.hub, dz], 0.07, 0xe4e8ec, { material: steel, seg: 6 });
      });
      var cab = MV.group(wheel, px, py - FERRIS.hub, 0, 0);
      cabs.push(cab);
      MV.cyl(cab, 0.035, 0.035, 0.6, 0x8d949b, 0, -0.32, 0, { seg: 6 });
      var col = [0xff8f7a, 0xffd166, 0x8fd6b4, 0x9fc2f2, 0xc7a9ef][i % 5];
      MV.rbox(cab, 1.35, 1.15, 1.35, 0.2, null, 0, -1.12, 0, { material: MV.mat(col, { rough: 0.55 }) });
      MV.box(cab, 0.95, 0.36, 0.06, null, 0, -0.92, 0.58, { material: MV.mat(0x35424e, { metal: 0.5, rough: 0.2 }), shadow: false });
      MV.box(cab, 0.95, 0.36, 0.06, null, 0, -0.92, -0.58, { material: MV.mat(0x35424e, { metal: 0.5, rough: 0.2 }), shadow: false });
      MV.box(cab, 0.06, 0.36, 0.95, null, 0.58, -0.92, 0, { material: MV.mat(0x35424e, { metal: 0.5, rough: 0.2 }), shadow: false });
      MV.box(cab, 0.06, 0.36, 0.95, null, -0.58, -0.92, 0, { material: MV.mat(0x35424e, { metal: 0.5, rough: 0.2 }), shadow: false });
      MV.sph(cab, 0.1, 0xffe9b8, 0, -0.62, 0, { wseg: 6, hseg: 5, shadow: false });
    }
    MV.cyl(g, 0.07, 0.07, 1.6, 0xcdd4d8, 0, FERRIS.hub + FERRIS.r + 0.7, 0, { seg: 6 });
    MV.box(g, 1.2, 0.66, 0.05, null, 0.6, FERRIS.hub + FERRIS.r + 1.3, 0, { material: accent, shadow: false });
    MV.textPlane(g, ['대관람차'], 2.5, 0.6, FERRIS.hub + FERRIS.r + 1.3, 0.04, { px: 90, color: '#fff6e6', pad: 0.2, bg: 'rgba(180,70,54,0.92)' });
    // 승강장
    var q = MV.group(g, -FERRIS.r - 2.4, 0, 0, 0);
    MV.box(q, 3.0, 0.24, 4.0, null, 0, 0.12, 0, { material: MV.mat(0xd9c8a4, { rough: 0.9 }) });
    [-1.9, 1.9].forEach(function (z) {
      MV.cyl(q, 0.06, 0.06, 1.0, 0xf4efe2, 0, 0.5, z, { seg: 6 });
      MV.cyl(q, 0.06, 0.06, 1.0, 0xf4efe2, 1.4, 0.5, z, { seg: 6 });
    });
    rideSign(FERRIS.cx - 11.0, FERRIS.cz + 2.0, 0.4, '대관람차', 3.2);
    RIDES.ferris = { wheel: wheel, g: g, hub: FERRIS.hub, r: FERRIS.r, cabins: FERRIS.cabins, cabs: cabs };
  }

  // ---------------------------------------------------------------- 회전목마
  function carousel() {
    var g = MV.group(MV.root, CAROUSEL.cx, 0, CAROUSEL.cz, 0.35);
    var R = CAROUSEL.r;
    MV.cyl(g, R + 2.2, R + 2.4, 0.16, null, 0, 0.08, 0, { material: MV.mat(0xf4e7cc, { rough: 0.9 }), seg: 40 });
    MV.cyl(g, R + 0.4, R + 0.5, 0.4, null, 0, 0.26, 0, { material: MV.mat(0xe8dcc0, { rough: 0.85 }), seg: 32 });
    MV.cyl(g, R, R, 0.18, null, 0, 0.52, 0, { material: MV.mat(0xd9c8a4, { rough: 0.85 }), seg: 32 });
    MV.cyl(g, 0.34, 0.34, 5.6, 0xf4e7cc, 0, 2.9, 0, { seg: 12 });
    var roof = new T.Mesh(MV.coneGeo(R + 0.15, 1.95, 16), MV.mat(0xff9d8a, { rough: 0.7 }));
    roof.position.y = 5.9;
    roof.castShadow = true;
    g.add(roof);
    var roof2 = new T.Mesh(MV.coneGeo(2.62, 1.03, 16), MV.mat(0xfff3d8, { rough: 0.7 }));
    roof2.position.y = 6.37;
    g.add(roof2);
    MV.cyl(g, R + 0.35, R + 0.35, 0.55, 0xfff3d8, 0, 4.92, 0, { seg: 32, rough: 0.8 });
    for (var sc = 0; sc < 24; sc++) {
      var sa = sc / 24 * Math.PI * 2;
      MV.sph(g, 0.24, sc % 2 ? 0xffd166 : 0xfff3d8, Math.cos(sa) * (R + 0.32), 4.66, Math.sin(sa) * (R + 0.32), { wseg: 6, hseg: 5 });
    }
    MV.cone(g, 0.4, 0.55, 0xf2c14e, 0, 7.15, 0, { seg: 12 });
    var spin = MV.group(g, 0, 0, 0, 0);
    for (var h = 0; h < 8; h++) {
      var ha = h / 8 * Math.PI * 2;
      var horse = MV.group(spin, Math.cos(ha) * 3.4, 0, Math.sin(ha) * 3.4, -ha + Math.PI / 2);
      var hc = [0xfff3d8, 0xffd8c4, 0xdff0ff, 0xffe9b8, 0xe8dcff, 0xd6f2df, 0xffe0d0, 0xe0f4ff][h];
      MV.cyl(horse, 0.038, 0.038, 2.6, 0xd8c8a8, 0, 1.7, 0, { seg: 6 });
      MV.rbox(horse, 1.1, 0.46, 0.36, 0.15, null, 0, 1.2, 0, { material: MV.mat(hc, { rough: 0.6 }) });
      MV.rbox(horse, 0.32, 0.46, 0.28, 0.11, null, 0.6, 1.5, 0, { material: MV.mat(hc, { rough: 0.6 }), rz: -0.4 });
      MV.box(horse, 0.09, 0.54, 0.09, null, 0.4, 0.78, 0.12, { material: MV.mat(hc, { rough: 0.6 }) });
      MV.box(horse, 0.09, 0.54, 0.09, null, -0.4, 0.78, -0.12, { material: MV.mat(hc, { rough: 0.6 }) });
      MV.box(horse, 0.38, 0.11, 0.32, null, -0.02, 1.42, 0, { material: MV.mat(0xe0616a, { rough: 0.6 }) });
    }
    rideSign(CAROUSEL.cx - 7.6, CAROUSEL.cz + 3.4, 0.6, '회전목마', 3.2);
    RIDES.carousel = { spin: spin, g: g, r: 3.4, horses: 8 };
  }

  // ---------------------------------------------------------------- 롤러코스터
  function coaster() {
    var g = MV.group(MV.root, 0, 0, 0);
    var pts = COASTER_CTRL.map(function (p) { return new T.Vector3(p[0], p[2], p[1]); });
    var curve = new T.CatmullRomCurve3(pts, true, 'catmullrom', 0.5);
    RIDES.coaster = { curve: curve, cars: [] };
    var rail = new T.Mesh(new T.TubeGeometry(curve, 700, 0.2, 5, true),
      MV.mat(0xe8edf0, { metal: 0.55, rough: 0.32 }));
    rail.castShadow = true;
    g.add(rail);
    var spinePts = [];
    for (var q = 0; q < 140; q++) {
      var pp = curve.getPointAt(q / 140);
      spinePts.push(new T.Vector3(pp.x, pp.y - 0.36, pp.z));
    }
    var spine = new T.Mesh(new T.TubeGeometry(new T.CatmullRomCurve3(spinePts, true), 320, 0.14, 4, true),
      MV.mat(0xd35a42, { metal: 0.35, rough: 0.5 }));
    spine.castShadow = true;
    g.add(spine);
    // 지지 기둥 — 트랙이 높은 곳마다 바닥까지
    for (var i = 0; i < 130; i++) {
      var t = i / 130;
      var p = curve.getPointAt(t);
      if (p.y < 2.2) continue;
      beam(g, [p.x, 0, p.z], [p.x, p.y - 0.5, p.z], 0.09, 0xb2bcc4, { seg: 5, rough: 0.8, shadow: false });
      MV.cyl(g, 0.32, 0.36, 0.14, 0x9aa3ab, p.x, 0.07, p.z, { seg: 6, rough: 0.9, shadow: false });
      if (p.y > 8) {
        beam(g, [p.x, p.y * 0.5, p.z], [p.x + 1.1, p.y - 0.8, p.z], 0.05, 0xbfc7cc, { seg: 4, shadow: false });
      }
    }
    // 역 (서남쪽) — 트랙 t=0 이 여기서 서고, 승강장은 트랙 옆 나란힌 데크
    var stYaw = Math.atan2(-28, -4) + Math.PI / 2;   // 트랙 진행 방향에 나란힌다
    var st = MV.group(g, STATION.x, 0, STATION.z, stYaw);
    MV.box(st, 4.6, 0.45, 3.2, null, 0, 0.22, 0, { material: MV.mat(0xcbbfa8, { rough: 0.9 }) });
    MV.box(st, 4.9, 0.14, 3.5, null, 0, 2.5, 1.2, { material: MV.mat(0xff9d8a, { rough: 0.7 }) });
    [[-2.1, 1.4], [2.1, 1.4], [-2.1, 2.4], [2.1, 2.4]].forEach(function (c) {
      MV.cyl(st, 0.09, 0.09, 2.5, 0xe8dcc4, c[0], 1.25, c[1], { seg: 8 });
    });
    MV.textPlane(st, ['롤러코스터'], 3.0, 0, 2.95, 2.6, { px: 110, color: '#fff6e8', pad: 0.24, bg: 'rgba(150,70,54,0.92)' });
    // ---- 내려오는 길: 승강장 → 경사로 → 공원 보행로 (v4.2.0)
    (function wayDown() {
      var down = MV.group(MV.root, STATION.x, 0, STATION.z, 0);
      var dx = EXIT.x - STATION.x, dz = EXIT.z - STATION.z;
      var len = Math.hypot(dx, dz) || 1;
      var ramp = MV.group(down, dx * 0.5, 0, dz * 0.5, Math.atan2(dx, dz));
      // 계단 경사로 (0.45m 플랫폼 → 지면)
      MV.box(ramp, 1.8, 0.12, len + 0.6, null, 0, 0.24, 0, { material: MV.mat(0xd9c8a4, { rough: 0.9 }), rx: -0.12 });
      for (var s = 0; s < 6; s++) {
        MV.box(ramp, 1.8, 0.08, 0.34, null, 0, 0.40 - s * 0.055, -len / 2 + 0.5 + s * (len / 7), { material: MV.mat(0xe4d3b0, { rough: 0.9 }), shadow: false });
      }
      // 용케 난간
      [-0.95, 0.95].forEach(function (x) {
        MV.box(ramp, 0.07, 0.07, len + 0.4, null, x, 0.92, 0, { material: MV.mat(0xe8dcc4, { rough: 0.8 }), rx: -0.12, shadow: false });
      });
      // 출구 안내 — '내려가는 길'
      MV.box(down, 1.9, 0.5, 0.12, null, dx + 0.9, 1.55, dz + 0.4, { material: MV.mat(0x2f5d4a, { rough: 0.7 }), ry: Math.atan2(dx, dz) });
      MV.textPlane(down, ['내려가는 길 · 출구'], 1.8, dx + 0.9, 1.55, dz + 0.47, { px: 96, color: '#f4fff8', pad: 0.2, bg: 'rgba(47,93,74,0.92)' });
      MV.cyl(down, 0.06, 0.08, 1.5, 0x8a6642, dx + 0.9, 0.75, dz + 0.4, { seg: 6 });
    })();
    // 열차 4칸
    for (var c2 = 0; c2 < 4; c2++) {
      var t2 = (0.015 + c2 * 0.012) % 1;
      var p2 = curve.getPointAt(t2);
      var tan = curve.getTangentAt(t2);
      var yaw = Math.atan2(tan.x, tan.z);
      var car = MV.group(g, p2.x, p2.y + 0.16, p2.z, yaw);
      // 레일 경사를 차체에 그대로 — `animateRides` 가 매 프레임 같은 식으로 맞춘다(v4.1.2).
      car.rotation.order = 'YXZ';
      car.rotation.x = -Math.asin(Math.max(-0.995, Math.min(0.995, tan.y)));
      RIDES.coaster.cars.push(car);
      var col = [0xe05a4a, 0xffd166, 0x6fa8f0, 0x8fd6b4][c2];
      MV.rbox(car, 0.66, 0.44, 1.1, 0.12, null, 0, 0.2, 0, { material: MV.mat(col, { rough: 0.5 }) });
      MV.box(car, 0.54, 0.1, 0.74, null, 0, 0.46, -0.05, { material: MV.mat(0x2f3640, { rough: 0.6 }), shadow: false });
      [-0.32, 0.32].forEach(function (w) {
        MV.cyl(car, 0.1, 0.1, 0.09, null, w, 0.0, 0.32, { material: MV.mat(0x2a2a32), seg: 8, rz: Math.PI / 2 });
        MV.cyl(car, 0.1, 0.1, 0.09, null, w, 0.0, -0.32, { material: MV.mat(0x2a2a32), seg: 8, rz: Math.PI / 2 });
      });
    }
    // 역 간판이 곧 놀이기구 이름표 역할을 한다.
  }

  // ---------------------------------------------------------------- 바이킹 (해적선)
  function viking() {
    var g = MV.group(MV.root, 22, 0, -108, 0.12);
    var wood = MV.mat(0x9a6a45, { rough: 0.85 });
    var woodDark = MV.mat(0x6f4a30, { rough: 0.85 });
    var woodDeck = MV.mat(0xb07a4e, { rough: 0.82 });
    var steel = MV.mat(0xdfe4e8, { metal: 0.5, rough: 0.4 });
    var accent = MV.mat(0xd94f3d, { rough: 0.65 });
    var H = 11.8;
    MV.box(g, 19, 0.5, 9.4, null, 0, 0.25, 0, { material: MV.mat(0xd9c8a4, { rough: 0.92 }) });
    MV.box(g, 4.8, 0.28, 9.6, null, 0, 0.62, 0, { material: MV.mat(0xc9b48d, { rough: 0.92 }) });
    // A자 지지대 두 쌍 (배의 앞·뒤)
    [-4.2, 4.2].forEach(function (z) {
      [-5.6, 5.6].forEach(function (x) {
        beam(g, [x, 0.5, z], [0, H, z], 0.24, 0xdfe4e8, { material: steel, seg: 8 });
      });
      beam(g, [-3.9, 5.1, z], [3.9, 5.1, z], 0.13, 0xdfe4e8, { material: steel, seg: 6 });
      beam(g, [-2.5, 8.6, z], [2.5, 8.6, z], 0.11, 0xdfe4e8, { material: steel, seg: 6 });
      MV.box(g, 1.0, 0.36, 1.4, null, 0, 0.68, z, { material: MV.mat(0xbfb6a2, { rough: 0.9 }) });
    });
    // 회전축 (앞뒤 방향)
    MV.cyl(g, 0.36, 0.36, 7.0, null, 0, H, 0, { material: steel, seg: 12, rx: Math.PI / 2 });

    // 배 — 축에 매달려 약 30도 기울어진 상태
    var ship = MV.group(g, 0, H, 0, 0);
    ship.rotation.z = 0.52;
    RIDES.viking = { ship: ship, h: H };
    [-2.9, 2.9].forEach(function (z) {
      beam(ship, [0, 0.1, z], [0, -6.1, z], 0.13, 0xbfc7cc, { material: steel, seg: 8 });
      beam(ship, [0, 0.1, z], [-1.9, -5.2, z], 0.07, 0xbfc7cc, { material: steel, seg: 6 });
    });
    var hull = MV.group(ship, 0, -6.9, 0, 0);
    // 선체 — 아래로 볼록한 타원 + 갑판
    MV.sph(hull, 1, null, 0, -0.35, 0, { sx: 5.15, sy: 1.05, sz: 1.5, material: MV.mat(0x7a4a2e, { rough: 0.85 }), wseg: 16, hseg: 10 });
    MV.box(hull, 10.2, 0.3, 2.8, null, 0, 0.32, 0, { material: wood });
    MV.box(hull, 10.5, 0.2, 3.0, null, 0, 0.5, 0, { material: woodDeck });
    [-1.42, 1.42].forEach(function (sz) {
      MV.box(hull, 10.3, 0.42, 0.14, null, 0, 0.62, sz, { material: woodDark });
      for (var d = 0; d < 4; d++) {
        MV.box(hull, 10.2, 0.05, 0.05, null, 0, 0.15 - d * 0.22, sz * 0.98, { material: woodDark, shadow: false });
      }
    });
    for (var d = 0; d < 5; d++) {
      MV.box(hull, 0.32, 0.02, 2.6, null, -4.2 + d * 2.1, 0.61, 0, { material: woodDark, shadow: false });
    }
    // 뱃머리 · 고물 — 위로 솟은 판
    [1, -1].forEach(function (s) {
      MV.box(hull, 0.42, 2.6, 2.6, null, s * 5.15, 1.55, 0, { material: wood, rz: s * -0.22 });
      MV.sph(hull, 0.42, 0xd9b06a, s * 6.05, 2.78, 0, { wseg: 8, hseg: 6 });
      MV.box(hull, 0.46, 0.18, 2.75, null, s * 5.1, 2.8, 0, { material: accent, rz: s * -0.22, shadow: false });
    });
    // 좌석 4열 + 사람
    for (var r = 0; r < 4; r++) {
      var bx = -3.6 + r * 2.1;
      MV.box(hull, 0.28, 0.7, 2.2, null, bx, 0.86, 0, { material: MV.mat(0xa8774f, { rough: 0.85 }) });
      [-0.72, 0, 0.72].forEach(function (sz, k) {
        MV.sph(hull, 0.2, [0xf4826a, 0x6fa8f0, 0xffd166, 0x8fd6b4][(r + k) % 4], bx + 0.32, 1.14, sz,
          { wseg: 7, hseg: 6, shadow: false });
      });
    }
    // 돛대 · 네모 돛 · 깃발
    MV.cyl(hull, 0.1, 0.14, 4.9, null, 0, 2.9, 0, { material: woodDark, seg: 8 });
    MV.box(hull, 0.1, 0.1, 3.3, null, 0, 4.85, 0, { material: woodDark, shadow: false });
    var sail = new T.Mesh(new T.PlaneGeometry(2.95, 2.5), MV.mat(0xfff3d8, { rough: 0.85, side: T.DoubleSide }));
    sail.position.set(0, 3.55, 0);
    sail.rotation.y = Math.PI / 2;
    hull.add(sail);
    MV.box(hull, 0.05, 0.42, 2.95, null, 0.055, 2.8, 0, { material: accent, shadow: false });
    MV.box(hull, 0.05, 0.55, 0.95, null, 0.02, 5.35, 0.55, { material: MV.mat(0x2b2b33, { rough: 0.7 }), shadow: false });
    MV.sph(hull, 0.07, 0xffd166, 0.02, 5.6, 0, { wseg: 6, hseg: 5 });
    rideSign(13.4, -99.4, 0.9, '바이킹', 3.0);
  }

  // ---------------------------------------------------------------- 자이로드롭
  function dropTower() {
    var g = MV.group(MV.root, 44, 0, -108, 0.2);
    var steel = MV.mat(0xe8ecef, { metal: 0.55, rough: 0.38 });
    var accent = MV.mat(0xe05a4a, { rough: 0.65 });
    var H = 24.0;
    MV.cyl(g, 3.4, 3.8, 0.5, null, 0, 0.25, 0, { material: MV.mat(0xd9c8a4, { rough: 0.92 }), seg: 24 });
    MV.cyl(g, 2.9, 2.9, 0.12, null, 0, 0.55, 0, { material: MV.mat(0xbfb6a2, { rough: 0.9 }), seg: 24 });
    // 타워 몸체 (네 기둥 + 격자)
    var half = 0.95;
    [[-half, -half], [half, -half], [-half, half], [half, half]].forEach(function (c) {
      beam(g, [c[0], 0.5, c[1]], [c[0] * 0.55, H, c[1] * 0.55], 0.13, 0xe8ecef, { material: steel, seg: 6 });
    });
    for (var s = 0; s < 12; s++) {
      var y0 = 1.6 + s * 1.85, y1 = y0 + 1.85;
      var w0 = 0.95 - 0.4 * (s / 12), w1 = 0.95 - 0.4 * ((s + 1) / 12);
      [[-1, -1], [1, -1], [-1, 1], [1, 1]].forEach(function (c, ci) {
        beam(g, [c[0] * w0, y0, c[1] * w0], [c[0] * w1, y1, c[1] * w1], 0.055, 0xdfe4e8, { seg: 4, shadow: false });
      });
      beam(g, [-w0, y0, -w0], [w0, y1, -w0], 0.035, 0xdfe4e8, { seg: 4, shadow: false });
      beam(g, [w0, y0, w0], [-w0, y1, w0], 0.035, 0xdfe4e8, { seg: 4, shadow: false });
    }
    // 정상 캡 · 신호등
    MV.cyl(g, 1.0, 0.7, 0.5, null, 0, H + 0.25, 0, { material: steel, seg: 12 });
    MV.cone(g, 0.55, 0.9, 0xe05a4a, 0, H + 0.9, 0, { seg: 10, material: accent });
    MV.sph(g, 0.16, null, 0, H + 1.45, 0, { material: MV.mat(0xff4d3d, { emissive: 0xff2a1a, emissiveIntensity: 1.1, rough: 0.4 }) });
    // 낙하 캐빈 (링 + 좌석)
    var car = MV.group(g, 0, 13.0, 0, 0);
    RIDES.drop = { car: car, h: H };
    var ring = new T.Mesh(new T.TorusGeometry(2.6, 0.2, 8, 40), steel);
    ring.rotation.x = Math.PI / 2;
    car.add(ring);
    MV.cyl(car, 2.55, 2.55, 0.1, null, 0, -0.16, 0, { material: MV.mat(0x424a52, { rough: 0.8 }), seg: 30 });
    for (var i = 0; i < 10; i++) {
      var a = i / 10 * Math.PI * 2;
      var px = Math.cos(a) * 2.6, pz = Math.sin(a) * 2.6;
      MV.box(car, 0.5, 0.62, 0.5, null, px, 0.28, pz, { material: MV.mat(0xd35a42, { rough: 0.7 }), ry: -a });
      MV.sph(car, 0.15, [0xffd166, 0xfff3d8, 0x9fc2f2][i % 3], px, 0.68, pz, { wseg: 6, hseg: 5, shadow: false });
      beam(g, [px * 0.45, 0.55, pz * 0.45], [px * 0.95, 0.35, pz * 0.95], 0.05, 0xdfe4e8, { seg: 4, shadow: false });
    }
    rideSign(37.6, -101.6, 0.8, '자이로드롭', 3.2);
  }

  // ---------------------------------------------------------------- 범퍼카 장
  // ---------------------------------------------------------------- 범퍼카 경기장
  //  v4.2.0 — 사용자가 사진으로 표시한 넓은 초록 공터로 옮기고 **23 × 17m 사각 경기장**으로
  //  키웠다. 차는 실제 범퍼카처럼 두꺼운 고무 범퍼 링·둥근 차체·헤드라이트·운전석·천장
  //  전선까지 닿는 집전봉을 갖췄고, 주행 물리는 pet3d.js 가 굴린다(벽 반사·차끼리 탄성 충돌).
  var BUMPER_CARS = 8;
  var CEIL_Y = 4.2;                     // 천장 전선 철망 높이

  function bumperCar(parent, color) {
    var car = new T.Group();
    parent.add(car);
    var rubber = MV.mat(0x23262b, { rough: 0.88 });
    var body = MV.mat(color, { rough: 0.42, metal: 0.12 });
    var pale = MV.mat(0xfff3d8, { rough: 0.55 });
    // 두꺼운 검은 고무 범퍼 링 (차를 한 바퀴 두른다)
    var ring = new T.Mesh(new T.TorusGeometry(0.92, 0.17, 8, 26), rubber);
    ring.rotation.x = Math.PI / 2;
    ring.scale.set(1.0, 1.12, 1.0);
    ring.position.y = 0.36;
    ring.castShadow = true;
    car.add(ring);
    var ring2 = new T.Mesh(new T.TorusGeometry(0.92, 0.1, 6, 24), MV.mat(0x3a3f47, { rough: 0.8 }));
    ring2.rotation.x = Math.PI / 2;
    ring2.scale.set(1.0, 1.12, 1.0);
    ring2.position.y = 0.6;
    car.add(ring2);
    // 둥근 차체 — 아래판·몸통·앞코
    MV.rbox(car, 1.5, 0.26, 1.62, 0.22, null, 0, 0.24, 0, { material: body });
    MV.rbox(car, 1.32, 0.46, 1.5, 0.28, null, 0, 0.52, -0.02, { material: body });
    MV.sph(car, 0.62, color, 0, 0.44, 0.55, { wseg: 12, hseg: 8, sx: 1.05, sy: 0.62, sz: 0.7, material: body });
    // 앞 헤드라이트 2개 + 그릴
    [-0.34, 0.34].forEach(function (x) {
      MV.cyl(car, 0.11, 0.11, 0.08, null, x, 0.5, 0.86, { seg: 10, rx: Math.PI / 2, material: MV.mat(0xfff4c4, { emissive: 0xffe9a0, emissiveIntensity: 0.7, rough: 0.3 }) });
    });
    MV.box(car, 0.62, 0.14, 0.05, null, 0, 0.32, 0.88, { material: MV.mat(0x3a3f47, { rough: 0.6 }), shadow: false });
    // 운전석 — 시트·등받이·핸들
    MV.rbox(car, 0.62, 0.14, 0.56, 0.06, null, 0, 0.72, -0.28, { material: pale });
    MV.rbox(car, 0.62, 0.5, 0.14, 0.06, null, 0, 0.96, -0.58, { material: pale });
    var wheel = new T.Mesh(new T.TorusGeometry(0.2, 0.035, 6, 16), MV.mat(0x2b2b33, { rough: 0.7 }));
    wheel.rotation.x = 1.15;
    wheel.position.set(0, 0.92, 0.16);
    car.add(wheel);
    MV.cyl(car, 0.03, 0.03, 0.3, 0x2b2b33, 0, 0.78, 0.22, { seg: 6, rx: 0.5, material: MV.mat(0x2b2b33, { rough: 0.7 }), shadow: false });
    // 뒤쪽에서 천장 전선까지 닿는 집전봉(폴대)
    MV.cyl(car, 0.05, 0.06, CEIL_Y - 0.75, 0x9aa3ab, 0, 0.75 + (CEIL_Y - 0.75) / 2, -0.78, { seg: 6, material: MV.mat(0x9aa3ab, { metal: 0.6, rough: 0.4 }) });
    MV.box(car, 0.3, 0.09, 0.12, null, 0, CEIL_Y - 0.04, -0.78, { material: MV.mat(0xd0d6dc, { metal: 0.7, rough: 0.3 }), shadow: false });
    // 바퀴 4개 (범퍼 링 아래로 살짝)
    [[-0.62, -0.55], [0.62, -0.55], [-0.62, 0.55], [0.62, 0.55]].forEach(function (w) {
      MV.cyl(car, 0.17, 0.17, 0.12, null, w[0], 0.17, w[1], { seg: 10, rz: Math.PI / 2, material: MV.mat(0x2a2a32, { rough: 0.85 }) });
    });
    return car;
  }

  function bumperCars() {
    var g = MV.group(MV.root, BUMPER.cx, 0, BUMPER.cz, 0);
    var W = BUMPER.hw * 2, D = BUMPER.hd * 2;
    var hw = BUMPER.hw, hd = BUMPER.hd;
    var wallMat = MV.mat(0xf4efe2, { rough: 0.85 });
    var steel = MV.mat(0xcfd6dc, { metal: 0.45, rough: 0.5 });
    var red = MV.mat(0xe05a4a, { rough: 0.65 });
    // 금속 바닥판 — 넓은 철판에 판금 이음매
    MV.box(g, W, 0.1, D, null, 0, 0.05, 0, { material: MV.mat(0x596069, { rough: 0.72, metal: 0.35 }), shadow: false });
    MV.box(g, W - 0.6, 0.02, D - 0.6, null, 0, 0.11, 0, { material: MV.mat(0x6c747e, { rough: 0.55, metal: 0.45 }), shadow: false });
    for (var px = -hw + 2.3; px < hw - 1; px += 2.3) {
      MV.box(g, 0.05, 0.02, D - 0.8, null, px, 0.125, 0, { material: MV.mat(0x4c535b, { rough: 0.7 }), shadow: false });
    }
    // 안전 펜스 — 4면(동쪽은 가운데가 출입구). 위에 빨간 범퍼 띠
    function fenceRun(cx, cz, len, alongZ) {
      var w = alongZ ? 0.3 : len, d = alongZ ? len : 0.3;
      MV.box(g, w, 1.0, d, null, cx, 0.5, cz, { material: wallMat });
      MV.box(g, w + (alongZ ? 0.14 : 0), 0.16, d + (alongZ ? 0 : 0.14), null, cx, 1.05, cz, { material: red });
      MV.box(g, w + (alongZ ? 0.2 : 0), 0.3, d + (alongZ ? 0 : 0.2), null, cx, 0.16, cz, { material: MV.mat(0x8f9a9c, { rough: 0.8 }) });
      var n = Math.max(1, Math.round(len / 2.6));
      for (var k = 0; k <= n; k++) {
        var t = -len / 2 + (k * len / n);
        MV.box(g, alongZ ? 0.14 : 0.08, 1.15, alongZ ? 0.08 : 0.14, null,
          cx + (alongZ ? 0 : t), 0.58, cz + (alongZ ? t : 0), { material: steel, shadow: false });
      }
    }
    fenceRun(0, -hd, W + 0.3, false);
    fenceRun(0, hd, W + 0.3, false);
    fenceRun(-hw, 0, D + 0.3, true);
    var gate = 3.6;                       // 동쪽 출입구 폭
    fenceRun(hw, -(D + gate) / 4, (D - gate) / 2, true);
    fenceRun(hw, (D + gate) / 4, (D - gate) / 2, true);
    // 기둥 — 천장 철망을 받친다
    var posts = [[-hw + 0.4, -hd + 0.4], [hw - 0.4, -hd + 0.4], [-hw + 0.4, hd - 0.4], [hw - 0.4, hd - 0.4],
      [0, -hd + 0.4], [0, hd - 0.4], [-hw + 0.4, 0], [hw - 0.4, 0]];
    posts.forEach(function (c) {
      MV.box(g, 0.22, CEIL_Y, 0.22, null, c[0], CEIL_Y / 2, c[1], { material: steel });
      MV.box(g, 0.42, 0.1, 0.42, null, c[0], 0.16, c[1], { material: MV.mat(0x9aa3ab, { rough: 0.8 }), shadow: false });
    });
    // 천장 전선 철망 — 테두리 빔 + 촘촘한 철사
    [[0, -hd + 0.4, W - 0.8, 0.16], [0, hd - 0.4, W - 0.8, 0.16],
      [-hw + 0.4, 0, 0.16, D - 0.8], [hw - 0.4, 0, 0.16, D - 0.8]].forEach(function (b) {
      MV.box(g, b[2], 0.2, b[3], null, b[0], CEIL_Y, b[1], { material: steel });
    });
    var wireMat = MV.mat(0xc9c1b2, { metal: 0.5, rough: 0.45 });
    for (var wx = -hw + 1.4; wx < hw - 0.8; wx += 1.9) {
      MV.box(g, 0.05, 0.05, D - 1.0, null, wx, CEIL_Y - 0.12, 0, { material: wireMat, shadow: false });
    }
    for (var wz = -hd + 1.4; wz < hd - 0.8; wz += 1.9) {
      MV.box(g, W - 1.0, 0.05, 0.05, null, 0, CEIL_Y - 0.16, wz, { material: wireMat, shadow: false });
    }
    // 출입구 아치 · 간판 · 차양 (동쪽)
    [-gate / 2 - 0.5, gate / 2 + 0.5].forEach(function (z) {
      MV.box(g, 0.22, 3.4, 0.22, null, hw - 0.3, 1.7, z, { material: steel });
    });
    MV.box(g, 0.3, 0.7, gate + 1.6, null, hw - 0.3, 3.5, 0, { material: MV.mat(0x2f3b3a, { rough: 0.7 }) });
    MV.textPlane(g, ['범퍼카'], 3.0, hw - 0.16, 3.5, 0, { px: 130, color: '#fff8e8', pad: 0.24, ry: Math.PI / 2 });
    MV.textPlane(g, ['범퍼카'], 3.0, hw - 0.44, 3.5, 0, { px: 130, color: '#fff8e8', pad: 0.24, ry: -Math.PI / 2 });
    for (var st = 0; st < 4; st++) {
      MV.box(g, 1.3, 0.07, 1.5, null, hw + 0.9, 3.1, -1.8 + st * 1.2,
        { material: MV.mat(st % 2 ? 0xf4fff8 : 0x6fc4a0, { rough: 0.8 }), shadow: false });
    }
    // 깃발 줄
    for (var fb = 0; fb < 16; fb++) {
      MV.sph(g, 0.11, [0xff9d8a, 0xffd166, 0x9fc2f2, 0xc7a9ef][fb % 4], -hw + 0.8 + fb * 1.4, CEIL_Y + 0.24, -hd + 0.4,
        { wseg: 6, hseg: 5, shadow: false });
    }
    // 안내 표지판 (경기장 밖 · 출입구 앞)
    rideSign(BUMPER.cx + hw + 6.5, BUMPER.cz + 12.0, -1.35, '범퍼카', 3.0);

    // 범퍼카 8대 — 경기장 안에 흩어 놓는다(주행은 pet3d.js).
    var carCols = [0xf4826a, 0x6fa8f0, 0xffd166, 0x8fd6b4, 0xc7a9ef, 0xff9d8a, 0xe0616a, 0x8fd6e6];
    var home = [[-6.5, -3.4, 0.4], [-2.2, 2.6, 2.1], [2.0, -2.4, 4.0], [6.2, 2.8, 1.2],
      [-4.0, 4.2, 5.0], [4.6, -4.6, 3.1], [0.2, 0.2, 0.9], [-8.0, 1.2, 2.6]];
    var cars = [];
    for (var i = 0; i < BUMPER_CARS; i++) {
      var car = bumperCar(g, carCols[i % carCols.length]);
      car.position.set(home[i % home.length][0], 0, home[i % home.length][1]);
      car.rotation.y = home[i % home.length][2];
      car.userData.bumper = i;
      cars.push(car);
    }
    RIDES.bumper = {
      g: g, cars: cars, home: home, arena: { cx: BUMPER.cx, cz: BUMPER.cz, hw: hw, hd: hd },
      ceilY: CEIL_Y, sparks: null, state: null
    };
  }

  // ---------------------------------------------------------------- 장미 정원 (동쪽)
  function roseGarden() {
    var cx = 62.0, cz = -58.0, R = 6.4;
    var lawn = new T.Mesh(new T.CircleGeometry(R, 48), MV.mat(0x8cc96e, { rough: 0.98 }));
    lawn.rotation.x = -Math.PI / 2;
    lawn.position.set(cx, 0.028, cz);
    lawn.receiveShadow = true;
    MV.root.add(lawn);
    var ring = new T.Mesh(new T.TorusGeometry(R, 0.1, 6, 64), MV.mat(0x74ae5c, { rough: 0.98 }));
    ring.rotation.x = Math.PI / 2;
    ring.position.set(cx, 0.036, cz);
    MV.root.add(ring);
    var pathMat = MV.mat(0xf0dcb2, { rough: 0.95 });
    var disc = new T.Mesh(new T.CircleGeometry(1.5, 32), pathMat);
    disc.rotation.x = -Math.PI / 2;
    disc.position.set(cx, 0.034, cz);
    MV.root.add(disc);
    // 십자 산책로
    MV.ribbon(MV.root, [[cx - R, cz], [cx + R, cz]], 0.55, 0.035, 0xf0dcb2, { rough: 0.95 });
    MV.ribbon(MV.root, [[cx, cz - R], [cx, cz + R]], 0.55, 0.035, 0xf0dcb2, { rough: 0.95 });
    // 꽃 두름 4군데
    var roseCols = [0xff6f91, 0xffd166, 0xfff0f4, 0xe06fa8, 0xff9d6b];
    for (var q = 0; q < 4; q++) {
      var a0 = q * Math.PI / 2 + Math.PI / 4;
      for (var rr = 2.4; rr <= 4.6; rr += 0.75) {
        var n = Math.round(rr * 3.2);
        for (var i = 0; i < n; i++) {
          var a = a0 + (i / (n - 1) - 0.5) * 0.95;
          MV.sph(MV.root, 0.17 + (rr % 0.75) * 0.06, roseCols[(q + i) % 5],
            cx + Math.cos(a) * rr, 0.09, cz + Math.sin(a) * rr,
            { wseg: 7, hseg: 5, rough: 0.85, shadow: false });
          MV.sph(MV.root, 0.13, 0x6fae5f, cx + Math.cos(a) * (rr - 0.28), 0.05, cz + Math.sin(a) * (rr - 0.28),
            { wseg: 6, hseg: 4, rough: 0.95, shadow: false });
        }
      }
    }
    // 중앙 해시계
    MV.cyl(MV.root, 0.34, 0.44, 0.55, null, cx, 0.28, cz, { seg: 12, material: MV.mat(0xe4d3b0, { rough: 0.9 }) });
    MV.cyl(MV.root, 0.62, 0.62, 0.14, null, cx, 0.6, cz, { seg: 20, material: MV.mat(0xf2c14e, { metal: 0.6, rough: 0.35 }) });
    var needle = MV.box(MV.root, 1.1, 0.06, 0.09, null, cx, 0.69, cz, { material: MV.mat(0x6b5a49, { metal: 0.6, rough: 0.4 }), ry: 0.7 });
    needle.rotation.z = 0.32;
    // 아치 4개
    [0, 1, 2, 3].forEach(function (k) {
      var a = k * Math.PI / 2;
      var g = MV.group(MV.root, cx + Math.cos(a) * (R - 0.1), 0, cz + Math.sin(a) * (R - 0.1), -a);
      var arch = new T.Mesh(new T.TorusGeometry(1.35, 0.1, 8, 24, Math.PI), MV.mat(0xfaf3e2, { rough: 0.8 }));
      arch.position.y = 1.35;
      arch.castShadow = true;
      g.add(arch);
      [-1.35, 1.35].forEach(function (x) {
        MV.cyl(g, 0.11, 0.13, 1.4, 0xfaf3e2, x, 0.7, 0, { seg: 8, rough: 0.8 });
      });
      for (var f = 0; f < 5; f++) {
        var fa = Math.PI * (0.18 + f * 0.16);
        MV.sph(g, 0.13, roseCols[f % 5], Math.cos(fa) * 1.35, 1.35 + Math.sin(fa) * 1.35, 0.05,
          { wseg: 6, hseg: 5, shadow: false });
      }
    });
    // 벤치 · 가로등
    [[0.7, 0.7], [-0.7, 0.7], [0.7, -0.7], [-0.7, -0.7]].forEach(function (d) {
      MV.bench(cx + d[0] * 1.9, cz + d[1] * 1.9, Math.atan2(d[0], d[1]));
    });
    MV.lamp(cx + 4.4, cz - 3.4, 2.4);
    MV.lamp(cx - 4.4, cz + 3.4, 2.4);
    rideSign(cx - 2.0, cz + 7.2, 0.1, '장미 정원', 3.0);
  }

  // ---------------------------------------------------------------- 유아 물놀이 마당 (남동쪽 광장)
  function splashPad() {
    var cx = 26.0, cz = -42.0;
    var pad = new T.Mesh(new T.CircleGeometry(3.7, 40), MV.mat(0x9fe0e8, { rough: 0.55 }));
    pad.rotation.x = -Math.PI / 2;
    pad.position.set(cx, 0.036, cz);
    pad.receiveShadow = true;
    MV.root.add(pad);
    [[3.7, 0xffd166], [2.8, 0x9fc2f2], [1.9, 0x8fd6b4]].forEach(function (r) {
      var ring = new T.Mesh(new T.TorusGeometry(r[0], 0.09, 6, 48), MV.mat(r[1], { rough: 0.6 }));
      ring.rotation.x = Math.PI / 2;
      ring.position.set(cx, 0.045, cz);
      MV.root.add(ring);
    });
    // 물줄기 · 물방울
    for (var i = 0; i < 9; i++) {
      var a = i / 9 * Math.PI * 2 + 0.3;
      var r2 = 1.0 + (i % 3) * 0.85;
      var px = cx + Math.cos(a) * r2, pz = cz + Math.sin(a) * r2;
      MV.cyl(MV.root, 0.035, 0.05, 0.8 + (i % 3) * 0.35, null, px, (0.8 + (i % 3) * 0.35) / 2 + 0.05, pz,
        { seg: 6, material: new T.MeshStandardMaterial({ color: 0xeafaff, roughness: 0.05, transparent: true, opacity: 0.62 }) });
      MV.sph(MV.root, 0.09, null, px, 1.15 + (i % 3) * 0.35, pz,
        { material: new T.MeshBasicMaterial({ color: 0xf4feff, transparent: true, opacity: 0.9 }) });
    }
    // 아이들 · 벤치
    [[32.2, -39.6], [35.6, -37.4], [33.2, -36.8]].forEach(function (p, k) {
      MV.sph(MV.root, 0.2, [0xff9d8a, 0x9fc2f2, 0xffd166][k], p[0], 0.28, p[1], { wseg: 7, hseg: 6, shadow: false });
      MV.cyl(MV.root, 0.13, 0.16, 0.2, 0xffffff, p[0], 0.12, p[1], { seg: 8, material: MV.mat(0xf4fff8, { rough: 0.8 }), shadow: false });
    });
    MV.bench(cx - 4.9, cz - 1.4, Math.PI / 2);
    MV.bench(cx + 5.0, cz + 3.2, -Math.PI / 2);
    MV.lamp(cx + 4.4, cz - 2.6, 2.4);
    rideSign(cx - 6.4, cz + 3.4, Math.PI / 2 + 0.2, '유아 물놀이', 2.8);
  }

  // ---------------------------------------------------------------- 마무리 (나무·가로등·풍선)
  function decoration() {
    // 울타리 안쪽 나무 — 4배로 넓힌 둘레를 따라(정문·경기장·기구 자리는 비운다)
    var clear = [
      [FERRIS.cx, FERRIS.cz, FERRIS.r + 4.5], [CAROUSEL.cx, CAROUSEL.cz, CAROUSEL.r + 3.4],
      [22, -108, 12.5], [44, -108, 6.0], [PLAZA.cx, PLAZA.cz, PLAZA.r + 2.5],
      [64, -58, 8.5], [26, -42, 5.5], [-16, -44, 15.5]
    ];
    for (var i = 0; i < 60; i++) {
      var t = i / 60 * Math.PI * 2;
      var da = Math.abs(((t - GATE_T) % (Math.PI * 2)));
      if (da > Math.PI) da = Math.PI * 2 - da;
      if (da < 0.14) continue;
      var x = PARK.cx + Math.cos(t) * (PARK.a - 4.6);
      var z = PARK.cz + Math.sin(t) * (PARK.b - 3.8);
      var skip = false;
      for (var c = 0; c < clear.length; c++) {
        var q = clear[c];
        if (Math.hypot(x - q[0], z - q[1]) < q[2]) { skip = true; break; }
      }
      if (skip) continue;
      // 코스터 레일 아래·옆은 비운다
      for (var r = 0; r < COASTER_CTRL.length; r++) {
        var cp = COASTER_CTRL[r];
        if (Math.hypot(x - cp[0], z - cp[1]) < 4.2) { skip = true; break; }
      }
      if (skip) continue;
      MV.tree(x, z, 1.2 + (i % 3) * 0.1);
    }
    // 광장 주변 가로등
    [[8.0, -45.6], [20.0, -49.0], [8.0, -71.0], [22.0, -62.0]].forEach(function (p) { MV.lamp(p[0], p[1], 2.6); });
    // 풍선 다발
    [[4.6, -37.6], [30.0, -47.0], [16.0, -66.0]].forEach(function (p) {
      var g = MV.group(MV.root, p[0], 0, p[1], 0);
      MV.cyl(g, 0.03, 0.03, 2.1, 0xe8dcc4, 0, 1.05, 0, { seg: 5 });
      var cols = [0xff9db5, 0xffd166, 0x9fc2f2, 0x8fd6b4, 0xc7a9ef];
      for (var i = 0; i < 5; i++) {
        var a = i / 5 * Math.PI * 2;
        MV.sph(g, 0.3, cols[i], Math.cos(a) * 0.32, 2.2 + (i % 2) * 0.3, Math.sin(a) * 0.32, { wseg: 8, hseg: 6 });
      }
    });
    // 정문 밖 버스 정류장 · 관광 안내
    (function busStop() {
      var g = MV.group(MV.root, 14.5, 0, -28.5, 0.2);
      MV.box(g, 4.2, 0.12, 1.9, null, 0, 0.06, 0, { material: MV.mat(0xd9cdb2, { rough: 0.92 }), shadow: false });
      [-2.0, 2.0].forEach(function (x) { MV.box(g, 0.12, 2.6, 0.12, null, x, 1.3, -0.8, { material: MV.mat(0x6f7a80, { metal: 0.5, rough: 0.5 }) }); });
      MV.box(g, 4.6, 0.14, 2.2, null, 0, 2.62, -0.5, { material: MV.mat(0xd35a42, { rough: 0.8 }) });
      MV.box(g, 4.2, 0.5, 0.1, null, 0, 2.3, 0.4, { material: MV.mat(0xf4efe2, { rough: 0.85 }) });
      MV.textPlane(g, ['놀이공원 · 버스'], 3.6, 0, 2.3, 0.46, { px: 120, color: '#fff8e8', pad: 0.2, bg: 'rgba(150,70,54,0.9)' });
      MV.box(g, 2.2, 0.08, 0.42, null, 0, 0.52, -0.55, { material: MV.mat(0xc08a55, { rough: 0.88 }) });
      MV.box(g, 0.9, 1.6, 0.06, null, 1.4, 1.0, 0.55, { material: MV.mat(0x9fd4e0, { metal: 0.4, rough: 0.2 }) });
      MV.flatten(g);
    })();
    // 광장 둘레 벤치·화분
    [[16.0, -44.0], [18.5, -55.0]].forEach(function (p, k) {
      MV.bench(p[0], p[1], -0.7);
      MV.cyl(MV.root, 0.26, 0.2, 0.4, 0xb98a62, p[0] + 0.9, 0.2, p[1] + 0.6, { seg: 12, rough: 0.9 });
      MV.flowers(MV.root, p[0] + 0.9, p[1] + 0.6, 0.26, 6, [0xff9db5, 0xffd166, 0xfff3e2], k + 3);
    });
    // 빈 광장 그늘 벤치와 화원
    [[30.0, -70.0, 0.4], [66.0, -44.0, -1.2], [52.0, -74.0, 2.0], [0.0, -74.0, 0.2]].forEach(function (b, i) {
      MV.bench(b[0], b[1], b[2]);
      MV.tree(b[0] + 1.4, b[1] - 1.1, 1.25 + (i % 2) * 0.1);
    });
    var roses = [0xff9db5, 0xffd166, 0xfff8f0, 0xc79bf0, 0xff8f6b];
    [[36.0, -62.0], [58.0, -66.0], [30.0, -90.0]].forEach(function (c, i) {
      for (var k = 0; k < 6; k++) {
        var a = k / 6 * Math.PI * 2;
        MV.sph(MV.root, 0.19, roses[(i + k) % 5], c[0] + Math.cos(a) * 0.75, 0.08, c[1] + Math.sin(a) * 0.75,
          { wseg: 7, hseg: 5, rough: 0.85, shadow: false });
      }
    });
  }

  MV.buildAmusement = function () {
    var g = MV.group(MV.root, 0, 0, 0, 0);
    ground();
    fence();
    gate();
    centerFountain();
    stallRow();
    ferrisWheel();
    carousel();
    coaster();
    viking();
    dropTower();
    bumperCars();
    roseGarden();
    splashPad();
    decoration();
    return g;
  };
})();
