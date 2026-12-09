/* works.js : 타원 달리기 트랙 · S자 자동차 서킷 · 차고·수리소 · 상가 거리 · 협동조합 공장 · 마을 은행 */
(function () {
  'use strict';
  var T = window.THREE;
  var MV = window.MV;

  var TRACK = { cx: -33, cz: 0, ax: 11, az: 19, hw: 1.35 };
  var GARAGE = { cx: -47.6, cz: 9.8, hw: 3.4, hd: 2.6 };
  var REPAIR = { cx: -47.6, cz: -9.4, hw: 3.6, hd: 3.0 };
  var FACTORY = { cx: -76, cz: -48, hw: 6.4, hd: 5.2 };   // 북서쪽 — 태양광 단지 바로 위
  var BANK = { cx: 31.5, cz: 15.0, hw: 4.2, hd: 3.2 };

  var CIRCUIT_CTRL = [
    [-56, 74], [-26, 74], [4, 74], [34, 74], [56, 72.5],
    [74, 66], [81, 56], [72, 48], [56, 49.5], [42, 55.5],
    [28, 47.5], [14, 55], [0, 47.5], [-14, 55], [-28, 48],
    [-40, 46.5], [-56, 46.5], [-70, 48], [-86, 51],
    [-100, 57], [-102, 67], [-92, 73.5], [-74, 74]
  ];
  var CIRCUIT_HW = 3.4;
  var PIT = { z: 39.6, x0: -62, x1: -34 };

  function offsetPath(pts, d) {
    var n = pts.length, out = [];
    for (var i = 0; i < n; i++) {
      var p = pts[i], prev = pts[(i - 1 + n) % n], next = pts[(i + 1) % n];
      var dx = next[0] - prev[0], dz = next[1] - prev[1];
      var L = Math.hypot(dx, dz) || 1;
      out.push([p[0] - dz / L * d, p[1] + dx / L * d]);
    }
    return out;
  }
  function frameAt(pts, i) {    var n = pts.length, p = pts[i], prev = pts[(i - 1 + n) % n], next = pts[(i + 1) % n];
    var dx = next[0] - prev[0], dz = next[1] - prev[1];
    var L = Math.hypot(dx, dz) || 1;
    return { p: p, ux: dx / L, uz: dz / L, nx: -dz / L, nz: dx / L };
  }

  function openOffset(pts, d) {
    var n = pts.length, out = [];
    for (var i = 0; i < n; i++) {
      var p = pts[i], prev = pts[Math.max(0, i - 1)], next = pts[Math.min(n - 1, i + 1)];
      var dx = next[0] - prev[0], dz = next[1] - prev[1];
      var L = Math.hypot(dx, dz) || 1;
      out.push([p[0] - dz / L * d, p[1] + dx / L * d]);
    }
    return out;
  }

  function catmullOpen(ctrl, seg) {
    var out = [], n = ctrl.length;
    function get(i) { return ctrl[Math.max(0, Math.min(n - 1, i))]; }
    for (var i = 0; i < n - 1; i++) {
      var p0 = get(i - 1), p1 = get(i), p2 = get(i + 1), p3 = get(i + 2);
      for (var k = 0; k < seg; k++) {
        var t = k / seg, t2 = t * t, t3 = t2 * t;
        var f = function (a, b, c, d) {
          return 0.5 * ((2 * b) + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t2 + (-a + 3 * b - 3 * c + d) * t3);
        };
        out.push([f(p0[0], p1[0], p2[0], p3[0]), f(p0[1], p1[1], p2[1], p3[1])]);
      }
    }
    out.push(ctrl[n - 1]);
    return out;
  }

  // 계단식 관중석 — ry=0 이면 남쪽(+z)을 바란다
  function grandstand(cx, cz, len, rows, ry) {
    var g = MV.group(MV.root, cx, 0, cz, ry || 0);
    var col = [0xf4826a, 0x6fa8f0, 0xffd166, 0x8fd6b4];
    for (var r = 0; r < rows; r++) {
      MV.box(g, len, 0.42 + r * 0.62, 1.65, null, 0, (0.42 + r * 0.62) / 2, -r * 1.55,
        { material: MV.mat(r % 2 ? 0xbfb3a0 : 0xcabda9, { rough: 0.9 }) });
      var n = Math.floor(len / 1.15);
      for (var s = 0; s < n; s++) {
        if ((s * 7 + r * 3) % 5 === 0) continue;
        MV.sph(g, 0.13, col[(s + r) % 4], -len / 2 + 0.7 + s * 1.15, 0.62 + r * 0.62, -r * 1.55 + 0.35, { wseg: 6, hseg: 5 });
      }
    }
    // 앞 펜스 · 뒷 담
    MV.box(g, len, 0.62, 0.14, null, 0, 0.71, 0.86, { material: MV.mat(0x8f9a9c, { rough: 0.7 }), shadow: false });
    MV.box(g, len, 1.5, 0.3, null, 0, 0.75, -rows * 1.55 - 0.9, { material: MV.mat(0xa8a091, { rough: 0.9 }) });
    MV.box(g, len + 0.7, 0.34, 0.16, null, 0, 0.42 + rows * 0.62 - 0.1, -rows * 1.55 + 0.72,
      { material: MV.mat(0xd2694f, { rough: 0.75 }) });
    return g;
  }

  var SHOPS = [
    { name: '씽씽 장비', z: -8.0, color: 0xec925c, glyph: '장' },
    { name: '뚝딱 건축', z: -4.8, color: 0xb87060, glyph: '집' },
    { name: '포근 가구', z: -1.6, color: 0xb08a62, glyph: '가' },
    { name: '냠냠 마트', z: 1.6, color: 0x78ba78, glyph: '마' },
    { name: '달콤 카페', z: 4.8, color: 0xec96b2, glyph: '카' },
    { name: '번쩍 충전소', z: 8.0, color: 0x6eaae6, glyph: '⚡' }
  ];

  function ellipsePts(cx, cz, ax, az, n) {
    var pts = [];
    for (var i = 0; i < n; i++) {
      var a = i / n * Math.PI * 2;
      pts.push([cx + Math.cos(a) * ax, cz + Math.sin(a) * az]);
    }
    return pts;
  }

  MV.buildTracks = function () {
    // ---- 타원 달리기 트랙
    var ring = ellipsePts(TRACK.cx, TRACK.cz, TRACK.ax, TRACK.az, 128);
    MV.ribbon(MV.root, ring, TRACK.hw + 0.25, 0.03, 0xc9b48d, { closed: true, rough: 0.95 });
    MV.ribbon(MV.root, ring, TRACK.hw, 0.042, 0xd07a63, { closed: true, rough: 0.9 });
    // 흰 차선
    var lane = ring.map(function (p) { return [TRACK.cx + (p[0] - TRACK.cx) * 0.995, TRACK.cz + (p[1] - TRACK.cz) * 0.995]; });
    MV.ribbon(MV.root, lane, 0.045, 0.05, 0xfff8ec, { closed: true, rough: 0.7 });
    // 결승선 (동쪽 — 마을 쪽)
    var fin = MV.group(MV.root, TRACK.cx + TRACK.ax, 0, 0, 0);
    for (var c = 0; c < 6; c++) {
      MV.box(fin, 0.14, 0.02, TRACK.hw * 2 / 3, null, 0, 0.055, -TRACK.hw + TRACK.hw / 3 + c * (TRACK.hw * 2 / 3),
        { material: MV.mat(c % 2 ? 0x2f2f36 : 0xfdfbf2, { rough: 0.8 }), shadow: false });
    }
    // 관중석 · 심판대
    (function stand() {
      var g = MV.group(MV.root, TRACK.cx + TRACK.ax + 3.0, 0, -2.4, -Math.PI / 2);
      for (var r = 0; r < 3; r++) {
        MV.box(g, 0.75, 0.35 + r * 0.38, 4.2, null, r * -0.8, (0.35 + r * 0.38) / 2, 0,
          { material: MV.mat(0xbfb3a0, { rough: 0.9 }) });
      }
      for (var s = 0; s < 12; s++) {
        MV.sph(g, 0.12, [0xf4826a, 0x6fa8f0, 0xffd166][s % 3], -0.5 - (s % 3) * 0.35, 0.75 + Math.floor(s / 3) * 0.1, -1.7 + (s % 4) * 1.05,
          { wseg: 6, hseg: 5 });
      }
      for (var k = 0; k < 2; k++) MV.cyl(g, 0.09, 0.09, 0.3, 0x8a6642, 1.2, 0.15, k * 0.6 - 0.3, { seg: 8 });
    })();
    // 트랙 안쪽 잔디 숲
    [[-3, -9, 1.7], [3.2, -4, 1.55], [-2.6, 2.5, 1.6], [2.4, 9.5, 1.5], [-1, 12.5, 1.4], [1, -13, 1.45]].forEach(function (p) {
      MV.tree(TRACK.cx + p[0], TRACK.cz + p[1], p[2]);
    });
    for (var lt = 0; lt < 10; lt++) {
      var a = lt / 10 * Math.PI * 2 + 0.3;
      MV.lamp(TRACK.cx + Math.cos(a) * (TRACK.ax + TRACK.hw + 1.3), TRACK.cz + Math.sin(a) * (TRACK.az + TRACK.hw + 1.3), 2.2);
    }

    // ---- 대형 그랑프리 서킷 (마을 남쪽 전체 폭)
    var cps = MV.catmullClosed(CIRCUIT_CTRL, 20);
    MV.circuitPoints = cps;
    // 어깨 · 아스팔트 · 흰 테두리선
    MV.ribbon(MV.root, cps, CIRCUIT_HW + 0.55, 0.03, 0xc9b48d, { closed: true, rough: 0.95 });
    MV.ribbon(MV.root, cps, CIRCUIT_HW, 0.045, 0x5b6069, { closed: true, rough: 0.72 });
    MV.ribbon(MV.root, offsetPath(cps, CIRCUIT_HW - 0.28), 0.1, 0.053, 0xf7f4ea, { closed: true, rough: 0.8 });
    MV.ribbon(MV.root, offsetPath(cps, -(CIRCUIT_HW - 0.28)), 0.1, 0.053, 0xf7f4ea, { closed: true, rough: 0.8 });
    // 커브 경계석 (빨강·흰색 번갈아)
    (function kerbs() {
      var n = cps.length;
      for (var i = 0; i < n; i += 6) {
        var f = frameAt(cps, i), f2 = frameAt(cps, (i + 6) % n);
        var dx = f2.p[0] - f.p[0], dz = f2.p[1] - f.p[1];
        var len = Math.hypot(dx, dz) || 1;
        if (len < 0.5) continue;
        var col = (Math.floor(i / 6) % 2) ? 0xffffff : 0xe05a4a;
        var ry = -Math.atan2(dz, dx);
        for (var s = -1; s <= 1; s += 2) {
          MV.box(MV.root, len * 1.04, 0.05, 0.4, null,
            (f.p[0] + f2.p[0]) / 2 + f.nx * (CIRCUIT_HW + 0.14) * s, 0.062,
            (f.p[1] + f2.p[1]) / 2 + f.nz * (CIRCUIT_HW + 0.14) * s,
            { material: MV.mat(col, { rough: 0.8 }), ry: ry, shadow: false });
        }
      }
    })();

    // 결승선 위치 — 북쪽 스트레이트 (x -48, z 46.5)
    var finI = 0, finBest = 1e9;
    for (var fi = 0; fi < cps.length; fi++) {
      var fd = Math.hypot(cps[fi][0] + 48, cps[fi][1] - 46.5);
      if (fd < finBest) { finBest = fd; finI = fi; }
    }
    (function finishLine() {
      var f = frameAt(cps, finI), segs = 8;
      var w = CIRCUIT_HW * 2 / segs;
      for (var i = 0; i < segs; i++) {
        var off = -CIRCUIT_HW + w / 2 + i * w;
        MV.box(MV.root, 0.62, 0.02, w * 0.98, null, f.p[0] + f.nx * off, 0.058, f.p[1] + f.nz * off,
          { material: MV.mat(i % 2 ? 0x2f2f36 : 0xfdfbf2, { rough: 0.8 }), ry: -Math.atan2(f.uz, f.ux), shadow: false });
      }
    })();
    // 출발 · 결승 게이트
    (function gantry() {
      var f = frameAt(cps, finI);
      var g = MV.group(MV.root, f.p[0], 0, f.p[1], 0);
      [-1, 1].forEach(function (s) {
        MV.box(g, 0.42, 5.8, 0.42, null, 0, 2.9, s * (CIRCUIT_HW + 0.9), { material: MV.mat(0xe8e2d4, { rough: 0.8 }) });
        MV.box(g, 0.8, 0.3, 0.8, null, 0, 0.15, s * (CIRCUIT_HW + 0.9), { material: MV.mat(0xb9b0a0, { rough: 0.9 }) });
      });
      MV.box(g, 0.85, 1.7, (CIRCUIT_HW + 1.3) * 2, null, 0, 5.3, 0, { material: MV.mat(0x2f3b3a, { rough: 0.7 }) });
      MV.textPlane(g, ['START · FINISH'], 7.4, 0.44, 5.3, 0, { px: 150, color: '#fff8e8', pad: 0.28, ry: Math.PI / 2 });
      MV.textPlane(g, ['START · FINISH'], 7.4, -0.44, 5.3, 0, { px: 150, color: '#fff8e8', pad: 0.28, ry: -Math.PI / 2 });
      MV.box(g, 0.5, 0.5, 0.5, null, 0, 6.4, 0, { material: MV.mat(0x2f3b3a, { rough: 0.7 }) });
      for (var l = 0; l < 3; l++) {
        MV.sph(g, 0.19, [0x4a4a52, 0xe05a4a, 0xffd166][l], 0, 5.98, 0, { wseg: 10, hseg: 8 });
      }
    })();

    // ---- 피트 레인 · 피트 박스 (차고에서 내려오는 피트 로드가 바로 닿는다)
    var pitPath = catmullOpen([[-76, 45.2], [-72, 41.8], [-62, 39.6], [-46, 39.2], [-34, 39.4], [-27, 41.6], [-21, 45.2]], 8);
    var pitHW = function (t) {
      var e = Math.min(t, 1 - t) / 0.11;
      return 3.05 * Math.max(0.3, Math.min(1, e));
    };
    MV.ribbon(MV.root, pitPath, pitHW, 0.049, 0xa9afb3, { rough: 0.82 });
    var pitLines = pitPath.slice(6, pitPath.length - 6);
    MV.ribbon(MV.root, openOffset(pitLines, 2.85), 0.08, 0.057, 0xf7f4ea, { rough: 0.8 });
    MV.ribbon(MV.root, openOffset(pitLines, -2.85), 0.08, 0.057, 0xf7f4ea, { rough: 0.8 });
    // 피트 월 (피트 레인과 트랙 사이 낮은 벽)
    for (var pw = 0; pw < 12; pw++) {
      MV.box(MV.root, 3.2, 0.95, 0.3, null, -62.0 + pw * 3.2, 0.48, 42.7,
        { material: MV.mat(pw % 2 ? 0xf4efe2 : 0xe4ddcc, { rough: 0.9 }) });
    }
    MV.textPlane(MV.root, ['PIT LANE'], 4.6, -57.0, 1.42, 42.93, { px: 130, color: '#fff6e6', pad: 0.26, bg: 'rgba(60,68,78,0.92)' });
    MV.textPlane(MV.root, ['PIT LANE'], 4.6, -57.0, 1.42, 42.46, { px: 130, color: '#fff6e6', pad: 0.26, bg: 'rgba(60,68,78,0.92)', ry: Math.PI });
    // 피트 박스 4칸 (팀 차고 — 캐노피 · 뒷벽)
    for (var ps = 0; ps < 4; ps++) {
      var sx = -40.4 + ps * 5.7;
      var pg = MV.group(MV.root, sx, 0, 33.6, 0);
      var team = [0xe05a4a, 0x3f74c8, 0xe0a52a, 0x3f9c78][ps];
      MV.box(pg, 5.6, 0.09, 3.4, null, 0, 0.05, 0, { material: MV.mat(0x9aa0a6, { rough: 0.92 }), shadow: false });
      MV.box(pg, 5.6, 2.9, 0.22, null, 0, 1.45, -1.65, { material: MV.mat(0xe6e2d6, { rough: 0.85 }) });
      [-2.75, 2.75].forEach(function (x) { MV.box(pg, 0.2, 2.9, 3.3, null, x, 1.45, 0, { material: MV.mat(0xe6e2d6, { rough: 0.85 }) }); });
      MV.box(pg, 5.8, 0.18, 3.6, null, 0, 3.02, -0.05, { material: MV.mat(team, { rough: 0.72 }) });
      MV.box(pg, 5.6, 0.34, 0.3, null, 0, 2.82, 1.66, { material: MV.mat(team, { rough: 0.7 }) });
      MV.box(pg, 2.6, 0.6, 0.7, null, -1.2, 0.35, -0.9, { material: MV.mat(0xcfd3d0, { rough: 0.8 }) });
      MV.textPlane(pg, [['1', '2', '3', '4'][ps] + '번 박스'], 1.5, 1.3, 2.55, 1.83, { px: 90, color: '#fffaf0', pad: 0.26, bg: 'rgba(44,52,56,0.9)' });
      if (ps === 1 || ps === 3) MV.makeCar(sx + 0.2, 34.0, Math.PI / 2, [0xe05a4a, 0x6fa8f0][ps === 1 ? 0 : 1]);
      for (var t2 = 0; t2 < 4; t2++) {
        MV.cyl(pg, 0.34, 0.34, 0.22, t2 % 2 ? 0x33333b : 0xdcd8cc, 2.0, 0.11 + t2 * 0.03, -1.15, { seg: 10, rough: 0.9 });
      }
    }
    // 타이어 스택 · 마샬
    [[-20.5, 44.4], [-24.5, 46.2], [-64.0, 45.0], [-68.5, 43.0]].forEach(function (p) {
      for (var i2 = 0; i2 < 3; i2++) {
        MV.cyl(MV.root, 0.42, 0.42, 0.26, i2 % 2 ? 0x3a3a42 : 0xee6a54, p[0] + (i2 % 2) * 0.5, 0.13, p[1] + Math.floor(i2 / 2) * 0.5, { seg: 12, rx: Math.PI / 2, rough: 0.9 });
      }
    });

    // 관중석 — 남쪽 스트레이트 안쪽(마을 쪽을 바라봄)
    grandstand(16, 67.0, 24, 4, 0);
    // 서쪽 헤어핀 — 타이어 월 · 마샬 깃발
    [[-104.5, 56.0], [-107.0, 62.0], [-106.0, 69.0], [-99.0, 77.0], [-91.0, 79.0]].forEach(function (p) {
      for (var i2 = 0; i2 < 3; i2++) {
        MV.cyl(MV.root, 0.42, 0.42, 0.26, i2 % 2 ? 0x3a3a42 : 0xee6a54, p[0] + (i2 % 2) * 0.5, 0.13, p[1] + Math.floor(i2 / 2) * 0.5, { seg: 12, rx: Math.PI / 2, rough: 0.9 });
      }
    });
    [[-107.6, 58.4], [-106.4, 71.6], [88.0, 47.6], [87.0, 70.0]].forEach(function (p, i2) {
      var mg = MV.group(MV.root, p[0], 0, p[1], 0);
      MV.box(mg, 0.7, 0.9, 0.7, null, 0, 0.45, 0, { material: MV.mat(0xf2efe2, { rough: 0.85 }) });
      MV.cyl(mg, 0.05, 0.05, 2.4, 0xcfd3d0, 0.3, 1.2, 0, { seg: 6 });
      MV.box(mg, 0.9, 0.55, 0.04, null, 0.75, 2.1, 0, { material: MV.mat([0xffd166, 0xe05a4a, 0x6fa8f0, 0x8fd6b4][i2], { rough: 0.8 }), shadow: false });
    });

    // 서킷 안쪽 숲
    [[-8, 61, 1.9], [36, 60, 1.8], [50, 61, 1.7], [-24, 62, 1.7], [64, 56, 1.6]].forEach(function (p) {
      MV.tree(p[0], p[1], p[2]);
    });
  };

  // ---------------------------------------------------------------- 자동차
  MV.makeCar = function (x, z, ry, color) {
    var g = MV.group(MV.root, x, 0, z, ry);
    var bodyMat = MV.mat(color, { metal: 0.35, rough: 0.4 });
    MV.rbox(g, 2.1, 0.44, 1.0, 0.16, null, 0, 0.42, 0, { material: bodyMat });
    MV.rbox(g, 1.1, 0.4, 0.88, 0.12, null, -0.1, 0.75, 0, { material: MV.mat(0x2b3038, { metal: 0.6, rough: 0.2 }) });
    MV.rbox(g, 0.6, 0.1, 0.86, 0.04, null, -0.1, 0.94, 0, { material: bodyMat });
    [-0.7, 0.7].forEach(function (wx) {
      [-0.5, 0.5].forEach(function (wz) {
        MV.cyl(g, 0.22, 0.22, 0.16, null, wx, 0.22, wz, { material: MV.mat(0x22222a, { rough: 0.8 }), seg: 12, rx: Math.PI / 2 });
        MV.cyl(g, 0.1, 0.1, 0.18, null, wx, 0.22, wz, { material: MV.mat(0xd8d2c4, { metal: 0.7, rough: 0.3 }), seg: 10, rx: Math.PI / 2 });
      });
    });
    MV.box(g, 0.1, 0.12, 0.7, null, 1.05, 0.5, 0, { material: MV.mat(0xfff3c8, { emissive: 0xffd27a, emissiveIntensity: 0.7, rough: 0.4 }) });
    MV.box(g, 0.1, 0.1, 0.62, null, -1.06, 0.5, 0, { material: MV.mat(0xe05a4a, { emissive: 0x8a1f16, emissiveIntensity: 0.5, rough: 0.4 }) });
    return g;
  };

  // ---------------------------------------------------------------- 차고 · 수리소
  function buildGarage() {
    var g = MV.group(MV.root, GARAGE.cx, 0, GARAGE.cz, 0);
    var wall = MV.mat(0xe6ddc9, { rough: 0.88 });
    var roofMat = MV.mat(0xd9694f, { rough: 0.7 });
    MV.box(g, GARAGE.hw * 2, 3.0, GARAGE.hd * 2, null, 0, 1.5, 0, { material: wall });
    MV.box(g, GARAGE.hw * 2 + 0.5, 0.34, GARAGE.hd * 2 + 0.5, null, 0, 3.2, 0, { material: roofMat });
    // 앞면(서쪽) 셔터 3칸
    for (var i = 0; i < 3; i++) {
      var z = -1.7 + i * 1.7;
      MV.box(g, 0.12, 2.1, 1.4, null, -GARAGE.hw - 0.02, 1.15, z, { material: MV.mat(0x8a93a0, { metal: 0.5, rough: 0.5 }) });
      for (var s = 0; s < 5; s++) MV.box(g, 0.04, 0.05, 1.35, null, -GARAGE.hw - 0.09, 0.35 + s * 0.4, z, { material: MV.mat(0x6f7885, { rough: 0.6 }), shadow: false });
    }
    // 간판
    MV.textPlane(g, ['차고 · 자동차 판매'], 4.4, -GARAGE.hw - 0.1, 2.75, 0, { px: 96, ry: -Math.PI / 2, color: '#fff9ec', pad: 0.26, bg: 'rgba(150,74,54,0.95)' });
    // 주차 자리 6칸 (앞)
    for (var b = 0; b < 5; b++) {
      var bz = GARAGE.cz - 2.6 + b * 1.05;
      MV.box(MV.root, 1.9, 0.02, 0.06, null, GARAGE.cx - 4.2, 0.04, bz + 0.52, { material: MV.mat(0xfff6e2, { rough: 0.8 }), shadow: false });
    }
    [[0, 0xffd166], [1, 0x6fa8f0], [2, 0xf4826a]].forEach(function (p) {
      var bz = GARAGE.cz - 2.6 + p[0] * 1.05 + 0.5;
      MV.makeCar(GARAGE.cx - 4.6, bz, -Math.PI / 2, p[1]);
    });
    // 유리 (동쪽 위) — 실내 작업장
    for (var w = 0; w < 3; w++) {
      MV.box(g, 0.06, 0.5, 0.7, null, GARAGE.hw + 0.01, 2.2, -1.6 + w * 1.6,
        { material: MV.mat(0x9fd4e0, { metal: 0.6, rough: 0.2, emissive: 0x2a4a52, emissiveIntensity: 0.3 }) });
    }
    return g;
  }

  function buildRepair() {
    var g = MV.group(MV.root, REPAIR.cx, 0, REPAIR.cz, 0);
    MV.box(g, REPAIR.hw * 2, 2.9, REPAIR.hd * 2, null, 0, 1.45, 0, { material: MV.mat(0xdfe3e0, { rough: 0.85 }) });
    MV.box(g, REPAIR.hw * 2 + 0.4, 0.28, REPAIR.hd * 2 + 0.4, null, 0, 3.06, 0, { material: MV.mat(0x5f8f9c, { rough: 0.7 }) });
    // 서쪽 큰 문
    MV.box(g, 0.12, 2.2, 2.6, null, -REPAIR.hw - 0.02, 1.15, 0, { material: MV.mat(0x8a93a0, { metal: 0.5, rough: 0.5 }) });
    MV.textPlane(g, ['수리소 · 부품 · 튜닝'], 4.2, -REPAIR.hw - 0.1, 2.7, 0, { px: 96, ry: -Math.PI / 2, color: '#f4fffb', pad: 0.26, bg: 'rgba(56,96,108,0.95)' });
    // 지붕 환기
    MV.cyl(g, 0.4, 0.4, 0.5, 0xb9c4c8, 1.6, 3.3, 1.4, { seg: 10, rough: 0.7 });
    MV.cyl(g, 0.36, 0.36, 0.5, 0xb9c4c8, 1.6, 3.3, -1.4, { seg: 10, rough: 0.7 });
    // 앞 리프트 위 로봇
    MV.makeRobot({ x: REPAIR.cx - 4.6, z: REPAIR.cz + 2.0, face: Math.PI / 2, color: 0x98a6c4 });
    return g;
  }

  // ---------------------------------------------------------------- 상가 거리
  function buildShops() {
    // 거리 광장
    var plaza = MV.roundedRectPoints(17.0, 26.4, -10.4, 10.4, 4.0, 2);
    MV.ribbon(MV.root, plaza, 0.0, 0.0, 0xe9d3a8, { closed: false });
    MV.ribbon(MV.root, plaza, 2.2, 0.018, 0xe9d3a8, { closed: true, rough: 0.97 });

    SHOPS.forEach(function (s, idx) {
      var g = MV.group(MV.root, 23.4, 0, s.z, 0);
      var wall = MV.mat(new T.Color(s.color).lerp(new T.Color(0xffffff), 0.66), { rough: 0.88 });
      var dark = MV.mat(s.color, { rough: 0.7 });
      MV.box(g, 2.3, 2.5, 3.0, null, 0, 1.25, 0, { material: wall });
      MV.box(g, 2.5, 0.24, 3.2, null, 0, 2.6, 0, { material: dark });
      // 차양 (서쪽)
      MV.box(g, 0.9, 0.09, 2.9, null, -1.5, 2.1, 0, { material: MV.mat(s.color, { rough: 0.8 }), rz: -0.16 });
      // 진열창 + 문
      MV.box(g, 0.05, 1.0, 2.0, null, -1.17, 1.15, 0, { material: MV.mat(0xbfe4ea, { metal: 0.5, rough: 0.15 }) });
      MV.box(g, 0.08, 1.9, 0.1, null, -1.2, 0.95, 1.1, { material: dark });
      // 간판
      MV.textPlane(g, [s.name], 2.6, -1.26, 2.32, 0, { px: 120, ry: -Math.PI / 2, color: '#fffaf0', pad: 0.3, bg: 'rgba(60,50,44,0.62)' });
      // 상자·화분
      MV.box(g, 0.5, 0.4, 0.6, null, -1.5, 0.22, -1.1, { material: MV.mat(0xd8b98d, { rough: 0.9 }) });
      MV.box(g, 0.36, 0.3, 0.4, null, -1.5, 0.15, -0.7, { material: MV.mat(0xc7a373, { rough: 0.9 }) });
      MV.cyl(g, 0.16, 0.13, 0.24, 0xd9b28a, -1.45, 0.14, 1.55, { seg: 8 });
      MV.sph(g, 0.2, 0x74bd5c, -1.45, 0.34, 1.55, { wseg: 6, hseg: 5 });
      // 남쪽 옆면 — 마을 정면에서 볼 때도 가게로 읽히게
      MV.box(g, 2.0, 0.9, 0.05, null, 0, 1.35, 1.53, { material: MV.mat(0xbfe4ea, { metal: 0.4, rough: 0.2 }) });
      MV.box(g, 2.1, 0.16, 0.12, null, 0, 2.02, 1.6, { material: MV.mat(s.color, { rough: 0.8 }) });
      MV.sph(g, 0.11, [0xff9d8a, 0xffd166, 0x8fd6b4, 0x9fc2f2][idx % 4], 0.75, 2.4, 1.6, { wseg: 6, hseg: 5 });
      // 지붕 위 표지
      if (idx === 5) {
        MV.cone(g, 0.16, 0.34, 0xffd166, 0, 2.9, 0, { seg: 4, ry: 0.7, material: MV.mat(0xffd166, { emissive: 0x7a5a12, emissiveIntensity: 0.5 }) });
      }
    });
    // 가로등·끈 조명
    for (var i = 0; i < 5; i++) MV.lamp(20.0, -8.8 + i * 4.4, 2.2);
  }

  // ---------------------------------------------------------------- 협동조합 공장
  function buildFactory() {
    var g = MV.group(MV.root, FACTORY.cx, 0, FACTORY.cz, 0);
    var wallH = 3.8;
    var wall = MV.mat(0xe4d9c4, { rough: 0.88 });
    // 실내 바닥 (잔디가 비치지 않게)
    MV.box(g, FACTORY.hw * 2 - 0.3, 0.08, FACTORY.hd * 2 - 0.3, null, 0, 0.05, 0,
      { material: MV.mat(0xbdb7aa, { rough: 0.95 }), shadow: false });
    // 몸체 (뒤 3면 벽 + 앞 유리, 안이 열린 작업장)
    MV.box(g, FACTORY.hw * 2, wallH, 0.34, null, 0, wallH / 2, -FACTORY.hd, { material: wall });
    MV.box(g, 0.34, wallH, FACTORY.hd * 2, null, -FACTORY.hw, wallH / 2, 0, { material: wall });
    MV.box(g, 0.34, wallH, FACTORY.hd * 2, null, FACTORY.hw, wallH / 2, 0, { material: wall });
    // 앞벽 (문 양옆)
    [-1, 1].forEach(function (s) {
      MV.box(g, FACTORY.hw - 1.7, wallH, 0.34, null, s * (1.7 + (FACTORY.hw - 1.7) / 2), wallH / 2, FACTORY.hd, { material: wall });
    });
    MV.box(g, 3.4, 1.2, 0.34, null, 0, wallH - 0.6, FACTORY.hd, { material: wall });
    // 박공 지붕
    var roofShape = new T.Shape();
    roofShape.moveTo(-FACTORY.hw - 0.6, 0);
    roofShape.lineTo(FACTORY.hw + 0.6, 0);
    roofShape.lineTo(0, 2.6);
    roofShape.lineTo(-FACTORY.hw - 0.6, 0);
    var roofGeo = new T.ExtrudeGeometry(roofShape, { depth: FACTORY.hd * 2 + 1.2, bevelEnabled: false });
    roofGeo.translate(0, wallH, -(FACTORY.hd + 0.6));
    var roof = new T.Mesh(roofGeo, MV.mat(0xb85a44, { rough: 0.78 }));
    roof.castShadow = true; roof.receiveShadow = true;
    g.add(roof);
    // 톱니창
    for (var i = 0; i < 4; i++) {
      MV.box(g, 1.2, 0.5, 0.1, null, -3.6 + i * 2.4, wallH + 1.0, FACTORY.hd + 0.02,
        { material: MV.mat(0x9fd4e0, { metal: 0.5, rough: 0.2 }) });
    }
    // 작업장 안쪽 빛 (어둡게 보이지 않게)
    var workLight = new T.PointLight(0xffe6c0, 0.75, 22);
    workLight.position.set(0, 3.1, 0.4);
    g.add(workLight);
    MV.sph(g, 0.16, null, -2.4, 3.3, 0, { material: MV.mat(0xfff4d5, { emissive: 0xffca6e, emissiveIntensity: 1.6, rough: 0.35 }), shadow: false });
    MV.sph(g, 0.16, null, 2.4, 3.3, 0, { material: MV.mat(0xfff4d5, { emissive: 0xffca6e, emissiveIntensity: 1.6, rough: 0.35 }), shadow: false });
    // 문 안쪽 작업장 (컨베이어·기계)
    MV.box(g, 6.4, 0.5, 1.2, null, -1.0, 0.25, 1.4, { material: MV.mat(0x8a93a0, { metal: 0.5, rough: 0.5 }) });
    MV.box(g, 6.4, 0.12, 1.3, null, -1.0, 0.56, 1.4, { material: MV.mat(0x3a3f48, { rough: 0.8 }) });
    for (var b = 0; b < 5; b++) MV.box(g, 0.4, 0.35, 0.5, null, -3.3 + b * 1.2, 0.72, 1.4, { material: MV.mat(0xd8a86a, { rough: 0.85 }) });
    MV.box(g, 1.6, 1.6, 1.4, null, 3.4, 0.8, -1.4, { material: MV.mat(0x7f8794, { metal: 0.5, rough: 0.5 }) });
    MV.cyl(g, 0.2, 0.2, 1.2, 0x9aa3ae, 3.4, 2.0, -1.4, { seg: 10 });
    // 간판 — 공장 앞에 세운 판
    var sb = MV.group(MV.root, FACTORY.cx, 0, FACTORY.cz + FACTORY.hd + 2.2, 0);
    [-2.2, 2.2].forEach(function (x) {
      MV.cyl(sb, 0.09, 0.11, 3.4, 0x8a6642, x, 1.7, 0, { seg: 8, rough: 0.9 });
    });
    MV.box(sb, 5.4, 1.7, 0.14, null, 0, 3.0, 0, { material: MV.mat(0xa8533c, { rough: 0.8 }) });
    MV.textPlane(sb, [{ text: '협동조합 공장', color: '#fff7e6' }, { text: '만들고 · 나누고 · 발전한다', size: 0.5, color: '#ffe0b8', weight: 600 }],
      4.9, 0, 3.0, 0.1, { px: 150, pad: 0.2 });
    // 굴뚝
    MV.cyl(g, 0.46, 0.58, 4.2, 0xc9bca8, -4.6, wallH + 2.4, -3.2, { seg: 12, rough: 0.85 });
    MV.cyl(g, 0.52, 0.52, 0.3, 0x8a7f70, -4.6, wallH + 4.5, -3.2, { seg: 12 });
    // 야적 상자
    [[-7.4, 2.6], [-7.4, 3.4], [-6.8, 3.0], [7.6, 3.2]].forEach(function (p, k) {
      MV.box(g, 0.7, 0.7, 0.7, null, p[0], 0.35 + (k % 2) * 0.0, p[1], { material: MV.mat(0xcfae7e, { rough: 0.9 }), ry: k * 0.3 });
    });
    // 수전실 (전력을 받는 곳) — 배전실 쪽 남서 모서리
    var s = MV.group(MV.root, FACTORY.cx - 6.6, 0, FACTORY.cz + FACTORY.hd + 1.4, 0);
    MV.box(s, 2.2, 2.0, 1.8, null, 0, 1.0, 0, { material: MV.mat(0xbfc7c4, { rough: 0.8 }) });
    MV.box(s, 2.5, 0.16, 2.1, null, 0, 2.06, 0, { material: MV.mat(0x6e7a78, { rough: 0.7 }) });
    MV.textPlane(s, ['수전실'], 1.5, 0, 1.5, 0.92, { px: 110, color: '#f2fffb', pad: 0.26, bg: 'rgba(58,84,80,0.9)' });
    MV.cyl(s, 0.3, 0.3, 0.9, 0x8d9096, 0.7, 0.45, 1.3, { seg: 10 });
    // 공장 마당 포장
    MV.ribbon(MV.root, MV.roundedRectPoints(FACTORY.cx - 10.0, FACTORY.cx + 11.0, FACTORY.cz - 8.0, FACTORY.cz + 8.0, 3.2, 2), 0.0, 0.0, 0x000000, { closed: false, material: MV.mat(0xe6dcc6, { rough: 0.95 }) });
    MV.ribbon(MV.root, MV.roundedRectPoints(FACTORY.cx - 10.0, FACTORY.cx + 11.0, FACTORY.cz - 8.0, FACTORY.cz + 8.0, 3.2, 2), 3.4, 0.02, 0xe6dcc6, { closed: true, rough: 0.95 });
    // 마당 소품 — 적재 상자 · 드럼통 · 소형 트럭
    [[8.7, -2.4, 1.1, 0.2], [9.4, -4.0, 0.9, -0.3], [8.2, -4.6, 0.8, 0.5], [9.0, -6.0, 1.0, 0.1]].forEach(function (p) {
      MV.box(g, p[2], p[2], p[2], null, p[0], p[2] / 2, p[1], { material: MV.mat(0xcfae7e, { rough: 0.9 }), ry: p[3] });
    });
    [[7.5, 4.4], [8.3, 5.1], [7.9, 5.9]].forEach(function (p) {
      MV.cyl(g, 0.42, 0.42, 0.95, null, p[0], 0.48, p[1], { seg: 12, rough: 0.6, material: MV.mat(0x7f9ec4, { rough: 0.6 }) });
    });
    (function truck() {
      var tr = MV.group(g, -1.8, 0, 7.6, 0.12);
      MV.box(tr, 4.3, 0.5, 1.7, null, 0, 0.62, 0, { material: MV.mat(0x4f7fa8, { rough: 0.5, metal: 0.3 }) });
      MV.box(tr, 1.7, 1.4, 1.7, null, 1.9, 1.1, 0, { material: MV.mat(0x5a8fb8, { rough: 0.45, metal: 0.35 }) });
      MV.box(tr, 1.5, 0.55, 1.55, null, 1.95, 1.5, 0, { material: MV.mat(0x9fd4e0, { metal: 0.5, rough: 0.2 }) });
      MV.box(tr, 2.2, 0.9, 1.6, null, -1.0, 1.2, 0, { material: MV.mat(0xcfae7e, { rough: 0.9 }) });
      [[-1.5, 0.86], [1.2, 0.86], [-1.5, -0.86], [1.2, -0.86]].forEach(function (w) {
        MV.cyl(tr, 0.34, 0.34, 0.2, null, w[0], 0.34, w[1], { seg: 12, rx: Math.PI / 2, material: MV.mat(0x2a2a32, { rough: 0.85 }) });
      });
    })();
    return g;
  }

  // ---------------------------------------------------------------- 마을 은행
  function buildBank() {
    var g = MV.group(MV.root, BANK.cx, 0, BANK.cz, 0);
    MV.box(g, BANK.hw * 2, 3.4, BANK.hd * 2, null, 0, 1.7, 0, { material: MV.mat(0xf0e8d6, { rough: 0.8 }) });
    MV.box(g, BANK.hw * 2 + 0.8, 0.32, BANK.hd * 2 + 0.8, null, 0, 3.54, 0, { material: MV.mat(0xd9cdb2, { rough: 0.8 }) });
    // 계단 · 기둥
    MV.box(g, 5.0, 0.28, 1.4, null, 0, 0.14, -BANK.hd - 0.6, { material: MV.mat(0xe4d9c2, { rough: 0.9 }) });
    [-2.6, -0.9, 0.9, 2.6].forEach(function (x) {
      MV.cyl(g, 0.28, 0.3, 2.6, null, x, 1.5, -BANK.hd - 0.5, { material: MV.mat(0xfaf3e2, { rough: 0.75 }), seg: 12 });
    });
    MV.box(g, 7.4, 0.5, 1.2, null, 0, 3.0, -BANK.hd - 0.5, { material: MV.mat(0xe8ddc6, { rough: 0.8 }) });
    // 문 · 창
    MV.box(g, 1.8, 2.0, 0.12, null, 0, 1.05, -BANK.hd - 0.06, { material: MV.mat(0x6a7c86, { metal: 0.5, rough: 0.3 }) });
    [-3.2, 3.2].forEach(function (x) {
      MV.box(g, 1.1, 1.1, 0.1, null, x, 1.7, -BANK.hd - 0.05, { material: MV.mat(0x9fd4e0, { metal: 0.5, rough: 0.15 }) });
    });
    // 동전 표시
    MV.cyl(g, 0.62, 0.62, 0.16, null, 0, 3.98, -BANK.hd + 0.2, { material: MV.mat(0xf2c14e, { metal: 0.7, rough: 0.3 }), seg: 20, rx: Math.PI / 2 });
    MV.textPlane(g, ['마을 은행'], 5.4, 0, 2.6, -BANK.hd - 0.62, { px: 128, color: '#3b3a33', pad: 0.28, bg: 'rgba(250,244,228,0.95)', border: 'rgba(160,145,110,0.8)' });
    return g;
  }

  // ---------------------------------------------------------------- 동북쪽 — 놀이공원 주차장 · 과수원
  function buildEast() {
    // 진입로 (마을 둘레 길 → 주차장)
    MV.ribbon(MV.root, [[68, -24.2], [68, -32]], 2.2, 0.02, 0xe9d3a8, { rough: 0.97 });
    // 주차장 바닥 (동북쪽 · 놀이공원 동쪽)
    MV.box(MV.root, 22, 0.05, 14, null, 73, 0.024, -39, { material: MV.mat(0xb2b4ae, { rough: 0.95 }), shadow: false });
    for (var i = 0; i <= 8; i++) {
      MV.box(MV.root, 0.13, 0.006, 5.4, null, 62.4 + i * 2.6, 0.055, -42.0,
        { material: MV.mat(0xf6f4ea, { rough: 0.8 }), shadow: false });
    }
    [[64.9, 0xf4826a], [67.5, 0x6fa8f0], [72.7, 0xffd166], [75.3, 0x8fd6b4], [80.5, 0xc7a9ef]].forEach(function (c) {
      MV.makeCar(c[0], -42.2, Math.PI / 2, c[1]);
    });
    // 주차장 표지
    (function psign() {
      var g = MV.group(MV.root, 61.4, 0, -31.4, 0);
      [-2.0, 2.0].forEach(function (x) { MV.cyl(g, 0.07, 0.09, 2.2, 0x8a6642, x, 1.1, 0, { seg: 7, rough: 0.9 }); });
      MV.box(g, 4.4, 1.1, 0.1, null, 0, 2.2, 0, { material: MV.mat(0x3f7a6d, { rough: 0.8 }) });
      MV.textPlane(g, ['놀이공원 주차장 P'], 4.0, 0, 2.2, 0.07, { px: 110, color: '#f4fffb', pad: 0.24 });
    })();
    // 공원까지 걷는 길 (주차장 → 정문 광장)
    MV.ribbon(MV.root, [[61.6, -33.6], [48, -30.6], [30, -29.4], [14, -30.2], [3.4, -30.4]], 1.6, 0.022, 0xe9d3a8, { rough: 0.97 });

    // ---- 과수원 (동쪽 빈터)
    var n = 0;
    for (var ix = 0; ix < 4; ix++) {
      for (var iz = 0; iz < 8; iz++) {
        var tx = 50 + ix * 7.4 + ((iz % 2) ? 0.6 : -0.6);
        var tz = -24 + iz * 5.6 + ((ix % 2) ? 0.5 : -0.5);
        MV.tree(tx, tz, 1.15 + ((ix + iz) % 3) * 0.06, { leaf: 0x6cae55, leaf2: 0x5a9a4a });
        n++;
      }
    }
    // 과수원 길 · 울타리
    MV.ribbon(MV.root, [[46, -2], [68, -2], [78, -2]], 1.2, 0.019, 0xe9d3a8, { rough: 0.97 });
    (function osign() {
      var g = MV.group(MV.root, 46, 0, 2.0, -0.5);
      MV.cyl(g, 0.08, 0.1, 2.3, 0x8a6642, 0, 1.15, 0, { seg: 7, rough: 0.9 });
      MV.box(g, 3.0, 0.95, 0.1, null, 0.3, 2.15, 0, { material: MV.mat(0xf7efdc, { rough: 0.85 }) });
      MV.textPlane(g, ['마을 과수원'], 2.6, 0.3, 2.2, 0.07, { px: 110, color: '#3c4a3a', pad: 0.22 });
    })();
    // 그늘 벤치
    [[56, 6], [68, 10], [62, -12]].forEach(function (p, k) {
      MV.bench(p[0], p[1], k * 0.8);
      MV.tree(p[0] + 1.6, p[1] + 0.4, 1.35);
    });
  }

  // ---------------------------------------------------------------- 북쪽 — 놀이공원 정문 광장 · 강변 산책로
  function buildNorthEdge() {
    // 정문 광장 (타원)
    (function gatePlaza() {
      var m = new T.Mesh(new T.CircleGeometry(7.6, 48), MV.mat(0xf1ddb4, { rough: 0.95 }));
      m.rotation.x = -Math.PI / 2;
      m.scale.set(1.15, 0.48, 1);
      m.position.set(2, 0.022, -30.2);
      m.receiveShadow = true;
      MV.root.add(m);
      var ring = new T.Mesh(new T.TorusGeometry(7.6, 0.08, 6, 64), MV.mat(0xdfc79a, { rough: 0.92 }));
      ring.rotation.x = Math.PI / 2;
      ring.scale.set(1.15, 0.48, 1);
      ring.position.set(2, 0.032, -30.2);
      MV.root.add(ring);
    })();

    // 강변 산책로 (북쪽 모서리)
    MV.ribbon(MV.root, [[-100, -79.6], [-60, -80.4], [-20, -80.6], [20, -80.2], [60, -79.4], [88, -78.2]], 1.35, 0.02, 0xe3d0a8, { rough: 0.97 });
    for (var i = 0; i < 17; i++) {
      var x = -98 + i * 11.6;
      var z = -81.8 - Math.sin(i * 1.3) * 0.6;
      MV.tree(x, z, 1.25 + (i % 3) * 0.1, { leaf: 0x74b26a, leaf2: 0x639f5a });
      if (i % 2 === 0) MV.lamp(x + 5.4, -78.6, 2.4);
    }
    // 서쪽 들판 안내
    (function fieldSign() {
      var g = MV.group(MV.root, -34, 0, -46.0, 0.4);
      MV.cyl(g, 0.08, 0.1, 2.2, 0x8a6642, 0, 1.1, 0, { seg: 7, rough: 0.9 });
      MV.box(g, 3.2, 0.9, 0.1, null, 0.3, 2.05, 0, { material: MV.mat(0xf7efdc, { rough: 0.85 }) });
      MV.textPlane(g, ['← 강변 산책로'], 2.7, 0.3, 2.1, 0.07, { px: 100, color: '#3c4a3a', pad: 0.22 });
    })();
  }

  // ---------------------------------------------------------------- 마을 광장 (옛 공장 자리)
  function buildSquare() {
    // 바닥
    MV.ribbon(MV.root, MV.roundedRectPoints(26.5, 44.0, -24.5, -6.0, 5.5, 2), 0.0, 0.0, 0, { closed: false, material: MV.mat(0xe9d3a8, { rough: 0.97 }) });
    MV.ribbon(MV.root, MV.roundedRectPoints(26.5, 44.0, -24.5, -6.0, 5.5, 2), 3.4, 0.02, 0xe9d3a8, { closed: true, rough: 0.97 });
    MV.ribbon(MV.root, MV.roundedRectPoints(28.6, 41.8, -22.6, -7.6, 4.6, 2), 0.0, 0.0, 0, { closed: false, material: MV.mat(0xf0dfbb, { rough: 0.96 }) });
    // 음악당 (팔각 정자)
    (function bandstand() {
      var g = MV.group(MV.root, 35.2, 0, -15.4, 0.35);
      MV.cyl(g, 3.4, 3.6, 0.5, null, 0, 0.25, 0, { material: MV.mat(0xe4d3b0, { rough: 0.9 }), seg: 24 });
      MV.cyl(g, 3.05, 3.05, 0.34, null, 0, 0.65, 0, { material: MV.mat(0xd3bd93, { rough: 0.9 }), seg: 24 });
      for (var i = 0; i < 8; i++) {
        var a = i / 8 * Math.PI * 2;
        MV.cyl(g, 0.11, 0.13, 3.0, 0xfaf3e2, Math.cos(a) * 2.75, 2.3, Math.sin(a) * 2.75, { seg: 8, rough: 0.8 });
      }
      MV.cyl(g, 3.05, 3.05, 0.2, 0xf0e0c0, 0, 3.75, 0, { seg: 24, rough: 0.85 });
      var roof = new T.Mesh(MV.coneGeo(3.7, 1.5, 8), MV.mat(0xd9694f, { rough: 0.72 }));
      roof.position.y = 4.6;
      roof.rotation.y = Math.PI / 8;
      roof.castShadow = true;
      g.add(roof);
      MV.sph(g, 0.2, null, 0, 5.45, 0, { material: MV.mat(0xffd166, { metal: 0.6, rough: 0.4 }) });
      // 무대 조명
      MV.cyl(g, 0.05, 0.05, 2.4, 0x8a7f70, -1.6, 1.9, 1.6, { seg: 6 });
      var lampL = new T.Mesh(MV.sphGeo(0.18, 10, 8),
        new T.MeshStandardMaterial({ color: 0xfff6de, emissive: 0xffca6e, emissiveIntensity: 1.0, roughness: 0.35 }));
      lampL.position.set(-1.6, 3.15, 1.6);
      g.add(lampL);
      return g;
    })();
    // 광장 나무 · 벤치 · 꽃
    [[29.2, -20.4, 1.25], [41.2, -20.2, 1.2], [29.4, -9.6, 1.15], [41.4, -10.0, 1.2], [35.2, -22.2, 1.1]].forEach(function (p) {
      var pit = new T.Mesh(new T.CircleGeometry(1.35, 24), MV.mat(0x8cc96e, { rough: 0.98 }));
      pit.rotation.x = -Math.PI / 2;
      pit.position.set(p[0], 0.025, p[1]);
      pit.receiveShadow = true;
      MV.root.add(pit);
      MV.tree(p[0], p[1], p[2]);
    });
    [[31.2, -15.4, Math.PI / 2], [39.2, -15.4, -Math.PI / 2], [35.2, -11.0, 0], [35.2, -20.0, Math.PI]].forEach(function (b) {
      MV.bench(b[0], b[1], b[2]);
    });
    var cols = [0xff9db5, 0xffd166, 0xfff8f0, 0xc79bf0, 0xff8f6b];
    for (var f = 0; f < 10; f++) {
      var a2 = f / 10 * Math.PI * 2 + 0.4;
      for (var k = 0; k < 2; k++) {
        MV.sph(MV.root, 0.2, cols[(f + k) % 5], 35.2 + Math.cos(a2) * (4.4 + k * 0.45), 0.09,
          -15.4 + Math.sin(a2) * (4.4 + k * 0.45), { rough: 0.85, wseg: 7, hseg: 5, shadow: false });
      }
    }
    MV.lamp(28.4, -8.4, 2.4);
    MV.lamp(42.0, -21.6, 2.4);
    // 표지
    (function sqSign() {
      var g = MV.group(MV.root, 26.6, 0, -12.0, -1.35);
      MV.cyl(g, 0.08, 0.1, 2.2, 0x8a6642, 0, 1.1, 0, { seg: 7, rough: 0.9 });
      MV.box(g, 3.2, 0.95, 0.1, null, 0.3, 2.1, 0, { material: MV.mat(0xf7efdc, { rough: 0.85 }) });
      MV.textPlane(g, ['마을 광장'], 2.7, 0.3, 2.14, 0.07, { px: 110, color: '#3c4a3a', pad: 0.22 });
    })();
  }

  // ---------------------------------------------------------------- 마을 텃밭 (태양광 단지와 타원 트랙 사이)
  function buildGarden() {
    var g0 = { x0: -84, x1: -62, z0: -19, z1: 19 };
    MV.ribbon(MV.root, MV.roundedRectPoints(g0.x0, g0.x1, g0.z0, g0.z1, 3, 2), 0.0, 0.0, 0, { closed: false });
    // 흙 이랑 6구획
    var soil = MV.mat(0x9c7148, { rough: 0.96 });
    var crop = MV.mat(0x76b95c, { rough: 0.9 });
    for (var r = 0; r < 3; r++) {
      for (var c = 0; c < 2; c++) {
        var px = -80.0 + c * 10.4, pz = -13.5 + r * 10.6;
        MV.box(MV.root, 8.6, 0.12, 7.4, null, px, 0.06, pz, { material: soil, shadow: false });
        for (var k = 0; k < 5; k++) {
          MV.box(MV.root, 0.7, 0.16, 6.8, null, px - 3.4 + k * 1.7, 0.14, pz, { material: crop, shadow: false });
        }
        MV.box(MV.root, 9.0, 0.18, 0.16, null, px, 0.16, pz - 3.8, { material: MV.mat(0xcbb68c, { rough: 0.95 }), shadow: false });
        MV.box(MV.root, 9.0, 0.18, 0.16, null, px, 0.16, pz + 3.8, { material: MV.mat(0xcbb68c, { rough: 0.95 }), shadow: false });
      }
    }
    // 가운데 길
    MV.ribbon(MV.root, [[-84.5, 0.6], [-72, 0.6], [-62, 0.6]], 1.2, 0.02, 0xe9d3a8, { rough: 0.97 });
    // 농기구 창고
    (function shed() {
      var s = MV.group(MV.root, -66.6, 0, -18.0, 0.1);
      MV.box(s, 3.6, 2.0, 2.6, null, 0, 1.0, 0, { material: MV.mat(0xcbb894, { rough: 0.9 }) });
      MV.box(s, 4.0, 0.2, 3.0, null, 0, 2.08, 0, { material: MV.mat(0x7f9a6a, { rough: 0.8 }) });
      MV.box(s, 0.9, 1.7, 0.08, null, 0, 0.86, 1.32, { material: MV.mat(0x8a6a48, { rough: 0.85 }) });
    })();
    // 물통
    [[-63.8, -16.6], [-63.8, -15.4]].forEach(function (p) {
      MV.cyl(MV.root, 0.42, 0.42, 0.85, 0x7f9ec4, p[0], 0.42, p[1], { seg: 12, rough: 0.7 });
    });
    // 표지
    (function gsign() {
      var g = MV.group(MV.root, -62.6, 0, 4.0, -1.15);
      MV.cyl(g, 0.08, 0.1, 2.1, 0x8a6642, 0, 1.05, 0, { seg: 7, rough: 0.9 });
      MV.box(g, 2.9, 0.85, 0.1, null, 0.28, 1.95, 0, { material: MV.mat(0xf7efdc, { rough: 0.85 }) });
      MV.textPlane(g, ['마을 텃밭'], 2.4, 0.28, 1.98, 0.07, { px: 105, color: '#3c4a3a', pad: 0.22 });
    })();
    // 둘레 꿏나무
    [[-84.6, -17.0], [-84.6, 17.4], [-61.4, 17.6]].forEach(function (p) { MV.tree(p[0], p[1], 1.3); });
  }

  MV.buildWorks = function () {
    MV.buildTracks();
    buildGarage();
    buildRepair();
    buildShops();
    buildFactory();
    buildBank();
    buildEast();
    buildSquare();
    buildNorthEdge();
    buildGarden();

    // ---- 구역 연결 길
    // 마을 → 놀이공원 정문 (북쪽)
    MV.ribbon(MV.root, [[2, -17.6], [2, -23], [2, -27.6], [2, -30.4]], 2.3, 0.019, 0xe9d3a8, { rough: 0.97 });
    // 상가 → 마을 광장
    MV.ribbon(MV.root, [[23.4, -9.6], [26.2, -10.4], [29.4, -12.0]], 1.5, 0.019, 0xe9d3a8, { rough: 0.97 });
    // 은행 → 마을 광장
    MV.ribbon(MV.root, [[31.5, 11.6], [32.6, 4.0], [34.0, -5.0]], 1.4, 0.019, 0xe9d3a8, { rough: 0.97 });
    // 광장 → 과수원
    MV.ribbon(MV.root, [[44.0, -6.6], [45.6, -3.2], [46.4, -2.0]], 1.4, 0.019, 0xe9d3a8, { rough: 0.97 });
    // 둘레 길 → 협동조합 공장 (북서쪽)
    MV.ribbon(MV.root, [[-74, -23.6], [-74, -32], [-74, -41.0]], 2.0, 0.019, 0xe9d3a8, { rough: 0.97 });
    // 상가 → 은행
    MV.ribbon(MV.root, [[24.0, 9.0], [28.0, 10.6], [31.5, 11.6]], 1.5, 0.019, 0xe9d3a8, { rough: 0.97 });
    // 은행 → 단지
    MV.ribbon(MV.root, [[31.0, 18.0], [26, 21.4], [21.0, 21.6]], 1.4, 0.019, 0xe9d3a8, { rough: 0.97 });
    MV.ribbon(MV.root, [[2.6, 21.6], [11.8, 21.4], [21.0, 21.6]], 1.4, 0.019, 0xe9d3a8, { rough: 0.97 });
    // 차고·수리소 ↔ 타원 트랙
    MV.ribbon(MV.root, [[-44.2, 0], [-51.0, 0], [-56.0, 2.6], [-58.2, 5.2]], 1.6, 0.019, 0xe9d3a8, { rough: 0.97 });
    MV.ribbon(MV.root, [[-52.4, -14.5], [-52.4, 0], [-52.4, 14.0]], 1.5, 0.019, 0xe9d3a8, { rough: 0.97 });
    // 차고 → 서킷 피트 레인 (피트 로드)
    MV.ribbon(MV.root, [[-47.6, 13.2], [-47.6, 26], [-47.6, 35], [-47.6, 39.2]], 1.95, 0.019, 0xe9d3a8, { rough: 0.97 });
    MV.textPlane(MV.root, ['→ 피트 레인'], 3.2, -52.4, 2.3, 30.0, { px: 100, color: '#fffaf0', pad: 0.24, bg: 'rgba(70,78,88,0.9)', ry: -Math.PI / 2 });
    // 대지 둘레 길
    MV.ribbon(MV.root, MV.roundedRectPoints(-86, 80, -24, 28.5, 9, 3), 1.5, 0.016, 0xdfcba2, { closed: true, rough: 0.98 });

    // ---- 자동차 서킷 위 차 세 대
    var cps = MV.circuitPoints;
    function carAt(i, color) {
      var f = frameAt(cps, i);
      MV.makeCar(f.p[0], f.p[1], -Math.atan2(f.uz, f.ux), color);
    }
    carAt(Math.floor(cps.length * 0.035), 0xf4826a);
    carAt(Math.floor(cps.length * 0.30), 0x6fa8f0);
    carAt(Math.floor(cps.length * 0.56), 0xffd166);
  };
})();
