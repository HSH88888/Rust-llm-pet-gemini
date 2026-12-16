/* works.js : 타원 달리기 트랙 · S자 자동차 서킷 · 차고·수리소 · 상가 거리 · 협동조합 공장 · 마을 은행 */
(function () {
  'use strict';
  var T = window.THREE;
  var MV = window.MV;

  var TRACK = { cx: -33, cz: 0, ax: 11, az: 19, hw: 1.35 };
  var GARAGE = { cx: -47.6, cz: 9.8, hw: 3.4, hd: 2.6 };
  var REPAIR = { cx: -47.6, cz: -9.4, hw: 3.6, hd: 3.0 };
  var FACTORY = { cx: -76, cz: -48, hw: 6.4, hd: 5.2 };   // 북서쪽 — 태양광 단지 바로 위
  var BANK = { cx: 71.0, cz: 21.2, hw: 4.2, hd: 3.2 };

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
    { name: '씽씽 장비', z: -12.25, color: 0xec925c, glyph: '장' },
    { name: '뚝딱 건축', z: -7.35, color: 0xb87060, glyph: '집' },
    { name: '포근 가구', z: -2.45, color: 0xb08a62, glyph: '가' },
    { name: '냠냠 마트', z: 2.45, color: 0x78ba78, glyph: '마' },
    { name: '달콤 카페', z: 7.35, color: 0xec96b2, glyph: '카' },
    { name: '번쩍 충전소', z: 12.25, color: 0x6eaae6, glyph: '⚡' }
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
    // 바닥 레인 라인 — 클로드 판(`Rust-llm-pet-claude` buildTrack)과 **같은 배치**(v4.2.1).
    //  가운데에서 ±0.45m 두 줄(레인 구분)과 가장자리 ±(hw−0.075) 두 줄(경계), 모두 폭 6cm.
    //  타원은 두 반축을 함께 밀어 평행 곡선을 만든다(클로드 판의 ovalRing 과 같은 결).
    (function laneLines() {
      var LINE = 0xfff8ec;
      function ovalAt(off) { return ellipsePts(TRACK.cx, TRACK.cz, TRACK.ax + off, TRACK.az + off, 128); }
      [-1, 1].forEach(function (s) {
        MV.ribbon(MV.root, ovalAt(s * 0.45), 0.055, 0.050, LINE, { closed: true, rough: 0.7 });
        MV.ribbon(MV.root, ovalAt(s * (TRACK.hw - 0.075)), 0.06, 0.051, LINE, { closed: true, rough: 0.7 });
      });
    })();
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
    // ---- 바닥 — 층마다 높이를 벌리고 polygonOffset 으로 깊이를 밀어 낸다(v4.2.1)
    //
    //  예전에는 어깨 0.030 · 아스팔트 0.045 · 선 0.053 으로 1~2cm 차이뿐이었고, 카메라 near 0.1 ·
    //  far 2000 에서는 100m 밖 깊이 정밀도가 그보다 거칠어서 아래 잔디·마을 길이 비집고 올라왔다
    //  (사용자 스크린샷의 노란 줄무늬 = Z-fighting). 이제 층 간격을 4~5cm 로 벌리고, 위층일수록
    //  polygonOffset 을 한 단계씩 더 밀어 어떤 각도·거리에서도 아래 면이 올라오지 못하게 한다.
    //  모든 층은 곡선 법선을 따라 뽑은 **연속 리본**(삼각형 띠) 하나다 — 직선 조각을 이어 붙이던
    //  예전 연석은 커브에서 서로 겹치고 삐져나왔다.
    function surfMat(color, rough, off) {
      return MV.mat(color, { rough: rough, polyOffset: off });
    }
    var MAT_SHOULDER = surfMat(0xc9b48d, 0.95, null);
    var MAT_ASPHALT = surfMat(0x5b6069, 0.72, [-1, -1]);
    var MAT_LINE = surfMat(0xfdfbf2, 0.78, [-2, -2]);
    var MAT_KERB_A = surfMat(0xe05a4a, 0.8, [-3, -3]);
    var MAT_KERB_B = surfMat(0xfdfbf2, 0.8, [-3, -3]);
    // 어깨 — 아스팔트보다 4.5cm 낮다
    MV.ribbon(MV.root, cps, CIRCUIT_HW + 0.55, 0.030, null, { closed: true, material: MAT_SHOULDER });
    // 아스팔트 — 폭 6.8m
    MV.ribbon(MV.root, cps, CIRCUIT_HW, 0.075, null, { closed: true, material: MAT_ASPHALT });
    // 흰 경계선 — 가장자리 안쪽 0.28m
    MV.ribbon(MV.root, offsetPath(cps, CIRCUIT_HW - 0.28), 0.12, 0.090, null, { closed: true, material: MAT_LINE });
    MV.ribbon(MV.root, offsetPath(cps, -(CIRCUIT_HW - 0.28)), 0.12, 0.090, null, { closed: true, material: MAT_LINE });
    // 레인 구분선 — 점선 두 줄. 조깅 트랙과 같은 흰색·같은 결로 깔아 두 트랙이 한 규칙으로 읽힌다.
    (function laneDashes() {
      var step = 9, on = 5;
      for (var side = -1; side <= 1; side += 2) {
        var pts = offsetPath(cps, side * CIRCUIT_HW * 0.5);
        for (var i = 0; i < pts.length; i += step * 2) {
          var seg = pts.slice(i, Math.min(pts.length, i + on));
          if (seg.length > 1) MV.ribbon(MV.root, seg, 0.1, 0.090, null, { material: MAT_LINE });
        }
      }
    })();
    // 커브 연석 — 빨강·흰색을 4점(약 5m)마다 번갈아, 끝을 한 점씩 겹쳐 이어 붙인 연속 리본.
    //  상자(MV.box)를 회전해 늘어놓으면 커브에서 이웃 상자끼리 어긋나 톱니처럼 삐져나온다.
    (function kerbs() {
      var RUN = 4;
      for (var s = -1; s <= 1; s += 2) {
        var pts = offsetPath(cps, s * (CIRCUIT_HW + 0.16));
        var k = 0;
        for (var i = 0; i < pts.length; i += RUN) {
          var seg = pts.slice(i, Math.min(pts.length, i + RUN + 1));
          if (seg.length < 2) continue;
          MV.ribbon(MV.root, seg, 0.24, 0.096, null, { material: (k++ % 2) ? MAT_KERB_B : MAT_KERB_A });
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
        MV.box(MV.root, 0.62, 0.02, w * 0.98, null, f.p[0] + f.nx * off, 0.104, f.p[1] + f.nz * off,
          { material: MV.mat(i % 2 ? 0x2f2f36 : 0xfdfbf2, { rough: 0.8 }), ry: -Math.atan2(f.uz, f.ux), shadow: false });
      }
    })();
    // 출발 · 결승 게이트 — 트랙 위를 가로지르는 시설이라 `trackTrim` 으로 표시한다(검사 제외).
    //  다리 간격은 반폭+1.3m 로 넓혀 주행선(여유 1.2m) 밖에 세운다(v4.2.0).
    (function gantry() {
      var f = frameAt(cps, finI);
      var g = MV.group(MV.root, f.p[0], 0, f.p[1], 0);
      g.userData.trackTrim = true;
      [-1, 1].forEach(function (s) {
        MV.box(g, 0.42, 5.8, 0.42, null, 0, 2.9, s * (CIRCUIT_HW + 1.35), { material: MV.mat(0xe8e2d4, { rough: 0.8 }) });
        MV.box(g, 0.8, 0.3, 0.8, null, 0, 0.15, s * (CIRCUIT_HW + 1.35), { material: MV.mat(0xb9b0a0, { rough: 0.9 }) });
      });
      MV.box(g, 0.85, 1.7, (CIRCUIT_HW + 1.75) * 2, null, 0, 5.3, 0, { material: MV.mat(0x2f3b3a, { rough: 0.7 }) });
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
    // 피트 월 (피트 레인과 트랙 사이 낮은 벽) — 트랙 시설로 표시
    var pitWall = MV.group(MV.root, 0, 0, 0, 0);
    pitWall.userData.trackTrim = true;
    for (var pw = 0; pw < 12; pw++) {
      MV.box(pitWall, 3.2, 0.95, 0.3, null, -62.0 + pw * 3.2, 0.48, 42.7,
        { material: MV.mat(pw % 2 ? 0xf4efe2 : 0xe4ddcc, { rough: 0.9 }) });
    }
    MV.textPlane(pitWall, ['PIT LANE'], 4.6, -57.0, 1.42, 42.93, { px: 130, color: '#fff6e6', pad: 0.26, bg: 'rgba(60,68,78,0.92)' });
    MV.textPlane(pitWall, ['PIT LANE'], 4.6, -57.0, 1.42, 42.46, { px: 130, color: '#fff6e6', pad: 0.26, bg: 'rgba(60,68,78,0.92)', ry: Math.PI });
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
    // 타이어 스택 · 마샬 — 트랙 밖(북쪽 스트레이트 바깥)으로 물렸다(v4.2.0)
    [[-44.0, 52.2], [-40.0, 52.2], [-36.0, 52.2], [-32.0, 52.4]].forEach(function (p) {
      for (var i2 = 0; i2 < 3; i2++) {
        MV.cyl(MV.root, 0.42, 0.42, 0.26, i2 % 2 ? 0x3a3a42 : 0xee6a54, p[0] + (i2 % 2) * 0.5, 0.13, p[1] + Math.floor(i2 / 2) * 0.5, { seg: 12, rx: Math.PI / 2, rough: 0.9 });
      }
    });

    // 관중석 — 남쪽 스트레이트 안쪽(마을 쪽을 바라봄)
    grandstand(16, 67.0, 24, 4, 0);
    // 서쪽 헤어핀 — 타이어 월 · 마샬 깃발 (타이어는 헤어핀 바깥으로)
    [[-110.0, 56.0], [-112.0, 62.0], [-111.0, 69.0], [-104.0, 77.0], [-96.0, 79.0]].forEach(function (p) {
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

    // 서킷 안쪽 나무 — v4.2.0: 서킷 위에 걸치던 5그루는 **동쪽 산림욕장**으로 옮겼다.
    // 서킷 인필드 나무는 관중석 뒤·연못 옆 트랙 밖 빈 자리로.
    [[31, 64, 1.7], [52, 64, 1.6]].forEach(function (p) {
      MV.tree(p[0], p[1], p[2]);
    });
    // ---- 서킷 인필드 채우기 (팀 텐트 · 연못 · 건초 · 마샬 초소)
    (function infield() {
      // 팀 텐트 2동 — v4.2.0: 트랙 위에 걸치던 자리에서 인필드 안쪽으로 물렸다.
      [[34, 65, 0.2], [55, 63, -0.25]].forEach(function (t, k) {
        var g = MV.group(MV.root, t[0], 0, t[1], t[2]);
        var col = [0xe05a4a, 0x3f74c8][k];
        MV.box(g, 4.0, 0.06, 2.6, null, 0, 0.04, 0, { material: MV.mat(0xb9b3a4, { rough: 0.95 }), shadow: false });
        MV.box(g, 4.4, 0.12, 3.0, null, 0, 2.3, 0, { material: MV.mat(col, { rough: 0.8 }) });
        [[-2.0, -1.2], [2.0, -1.2], [-2.0, 1.2], [2.0, 1.2]].forEach(function (c) {
          MV.cyl(g, 0.06, 0.06, 2.3, 0xd8d2c4, c[0], 1.15, c[1], { seg: 6, material: MV.mat(0xd8d2c4, { metal: 0.4, rough: 0.6 }) });
        });
        MV.box(g, 1.8, 0.7, 0.7, null, 0, 0.4, 0.9, { material: MV.mat(0xcfd3d0, { rough: 0.85 }) });
        MV.box(g, 0.6, 0.5, 0.6, null, -1.6, 0.3, 0.9, { material: MV.mat(0x3a3f48, { rough: 0.8 }) });
        MV.textPlane(g, [k ? 'TEAM BLUE' : 'TEAM RED'], 2.4, 0, 1.55, 1.35, { px: 110, color: '#fff8ec', pad: 0.2, bg: 'rgba(44,50,58,0.85)' });
        MV.flatten(g);
      });
      // 작은 연못 · 갈대
      var pond = new T.Mesh(new T.CircleGeometry(4.2, 36),
        new T.MeshStandardMaterial({ color: 0x7fc4d8, roughness: 0.1, metalness: 0.45 }));
      pond.rotation.x = -Math.PI / 2;
      pond.scale.set(1.5, 0.9, 1);
      pond.position.set(44, 0.03, 64);
      MV.root.add(pond);
      var rim = new T.Mesh(new T.TorusGeometry(4.2, 0.22, 6, 40), MV.mat(0xc9b48d, { rough: 0.95 }));
      rim.rotation.x = Math.PI / 2;
      rim.scale.set(1.5, 0.9, 1);
      rim.position.set(44, 0.05, 64);
      MV.root.add(rim);
      var reeds = [];
      for (var i = 0; i < 26; i++) {
        var a = i / 26 * Math.PI * 2;
        reeds.push({ x: 44 + Math.cos(a) * 4.5, y: 0.32, z: 64 + Math.sin(a) * 2.6, ry: a, sx: 1, sy: 1, sz: 1 });
      }
      MV.inst(MV.root, MV.coneGeo(0.05, 0.62, 3), MV.mat(0x6aa85a, { rough: 0.9 }), reeds, { shadow: false });
      // 건초 더미 · 타이어 — 트랙 밖으로
      [[58, 64], [60, 62.6], [30, 63]].forEach(function (p, i) {
        MV.cyl(MV.root, 0.55, 0.55, 1.1, null, p[0], 0.55, p[1], { seg: 10, rx: Math.PI / 2, material: MV.mat(0xd9c07a, { rough: 0.95 }), ry: i });
      });
      [[12, 66], [13.4, 66.8]].forEach(function (p) {
        for (var k = 0; k < 3; k++) {
          MV.cyl(MV.root, 0.35, 0.35, 0.24, null, p[0], 0.12 + k * 0.26, p[1], { seg: 10, material: MV.mat(0x2e2e36, { rough: 0.9 }) });
        }
      });
      // 마샬 초소 — 서킷 위에 서 있던 것을 트랙 밖(동쪽 빈 자리)으로 옮겼다(v4.2.0).
      (function hut() {
        var g = MV.group(MV.root, 70, 0, 56, -0.5);
        MV.box(g, 1.8, 1.9, 1.8, null, 0, 0.95, 0, { material: MV.mat(0xe8e2d0, { rough: 0.9 }) });
        MV.box(g, 2.0, 0.14, 2.0, null, 0, 1.98, 0, { material: MV.mat(0xd35a42, { rough: 0.8 }) });
        MV.box(g, 1.5, 0.5, 0.06, null, 0, 1.3, 0.92, { material: MV.mat(0x9fd4e0, { metal: 0.4, rough: 0.2 }) });
        MV.flatten(g);
      })();
    })();

    // ---- 피트 레인 끝을 트랙 가장자리로 자연스럽게 잇는 진입·진출 램프
    [[-76, 45.2, -70, 47.6], [-21, 45.2, -28, 47.9]].forEach(function (r) {
      var g = MV.group(MV.root, 0, 0, 0, 0);
      MV.ribbon(g, [[r[0], r[1]], [r[0] + (r[2] - r[0]) * 0.5, r[1] + (r[3] - r[1]) * 0.5], [r[2], r[3]]], 2.6, 0.048, 0xa9afb3, { rough: 0.85 });
      MV.ribbon(g, [[r[0], r[1]], [r[2], r[3]]], 0.08, 0.054, 0xf7f4ea, { rough: 0.8 });
    });

    // ---- 스폰서 보드 (남쪽 스트레이트 바깥)
    (function boards() {
      var names = ['RUST PET GRAND PRIX', '순수 러스트', 'SOLAR COOP', 'LLM 펫'];
      names.forEach(function (name, i) {
        var x = -44 + i * 30, z = 84.5;
        var g = MV.group(MV.root, x, 0, z, Math.PI);
        MV.box(g, 7.0, 1.5, 0.24, null, 0, 1.1, 0, { material: MV.mat([0x2f4f6a, 0xc4503c, 0x3f7a6d, 0x8a6a48][i], { rough: 0.8 }) });
        MV.box(g, 7.2, 0.14, 0.3, null, 0, 1.9, 0, { material: MV.mat(0xf4efe2, { rough: 0.8 }), shadow: false });
        [-2.6, 2.6].forEach(function (px) { MV.cyl(g, 0.08, 0.1, 0.7, 0x6f7a80, px, 0.35, 0, { seg: 6 }); });
        MV.textPlane(g, [name], 5.6, 0, 1.15, -0.14, { px: 120, color: '#fff8ec', pad: 0.2, ry: Math.PI });
        MV.flatten(g);
      });
    })();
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

  // 로봇이 타는 카트 — 자동차 경기·그랑프리에서 로봇이 **운전석에 올라타고** 달린다.
  //  v4.1.0 — 차체·바퀴를 키우고(길이 1.9m · 바퀴 r0.26) 운전석을 원점에 두어,
  //  로봇(발자국 0.86×0.66m)이 좌석 안에 자연스럽게 선다. **정면은 +X**
  //  (pet3d.js 가 화면에서 `rotation.y = face - π/2` 로 90° 돌려 쓴다).
  //  v4.2.0 — 핸들 원판(`steer.rim`)과 앞바퀴 2개(`axle`)를 차체 굽기에서 **떼어 내**
  //  조향각만큼 돌린다. 굽기(flatten) 뒤에 붙이므로 구운 차체에 섞이지 않는다.
  MV.makeKart = function (parent, color) {
    var g = new T.Group();
    var body = MV.mat(color || 0xe0603c, { metal: 0.3, rough: 0.45 });
    var dark = MV.mat(0x2a2c33, { metal: 0.55, rough: 0.4 });
    var chrome = MV.mat(0xd8dde2, { metal: 0.8, rough: 0.25 });
    var tire = MV.mat(0x22232a, { rough: 0.85 });
    // 바닥판 · 운전석 통
    MV.rbox(g, 1.9, 0.16, 1.2, 0.10, null, 0, 0.22, 0, { material: body });
    MV.rbox(g, 1.06, 0.26, 0.80, 0.08, null, -0.02, 0.30, 0, { material: dark });
    // 좌석 등받이 · 좌석 바닥
    MV.rbox(g, 0.12, 0.46, 0.66, 0.05, null, -0.46, 0.60, 0, { material: body });
    MV.rbox(g, 0.52, 0.06, 0.62, 0.03, null, -0.22, 0.44, 0, { material: MV.mat(0x33363f, { rough: 0.7 }) });
    // 앞 코 · 앞날개 · 뒤 스포일러
    MV.rbox(g, 0.62, 0.16, 0.96, 0.08, null, 0.80, 0.32, 0, { material: body });
    MV.box(g, 0.14, 0.05, 1.16, null, 1.06, 0.20, 0, { material: dark, shadow: false });
    MV.box(g, 0.24, 0.06, 1.26, null, -0.94, 0.68, 0, { material: body });
    [-0.58, 0.58].forEach(function (z) {
      MV.box(g, 0.07, 0.30, 0.07, null, -0.94, 0.55, z, { material: dark, shadow: false });
    });
    // 옆 통(사이드 포드)
    [-0.62, 0.62].forEach(function (z) {
      MV.rbox(g, 0.86, 0.20, 0.20, 0.06, null, -0.02, 0.34, z, { material: body });
    });
    // 뒷바퀴 2 — 차체와 함께 굽는다(앞바퀴는 아래에서 조향 그룹으로 따로 단다)
    [-0.66].forEach(function (wx) {
      [0.62, -0.62].forEach(function (wz) {
        MV.cyl(g, 0.26, 0.26, 0.18, null, wx, 0.26, wz, { material: tire, seg: 14, rx: Math.PI / 2 });
        MV.cyl(g, 0.11, 0.11, 0.20, null, wx, 0.26, wz, { material: chrome, seg: 10, rx: Math.PI / 2 });
      });
    });
    // 계기판 — 로봇 가슴 앞(+X)
    MV.box(g, 0.04, 0.20, 0.04, null, 0.50, 0.50, 0, { material: chrome, shadow: false });
    MV.box(g, 0.05, 0.13, 0.5, null, 0.60, 0.42, 0, { material: MV.mat(0x1c1e24, { rough: 0.5 }), shadow: false });
    // 롤 바
    [-0.36, 0.36].forEach(function (z) {
      MV.box(g, 0.06, 0.52, 0.06, null, -0.58, 0.72, z, { material: chrome, shadow: false });
    });
    MV.box(g, 0.06, 0.06, 0.78, null, -0.58, 0.98, 0, { material: chrome, shadow: false });
    // 번호판 · 헤드라이트
    MV.box(g, 0.03, 0.13, 0.26, null, 1.10, 0.38, 0,
      { material: MV.mat(0xfff4d5, { emissive: 0xffd98a, emissiveIntensity: 0.6, rough: 0.4 }), shadow: false });
    MV.box(g, 0.03, 0.10, 0.30, null, -1.02, 0.42, 0,
      { material: MV.mat(0xe0574a, { emissive: 0x7a1a12, emissiveIntensity: 0.5, rough: 0.4 }), shadow: false });
    MV.flatten(g);

    // ---- 조향 그룹 (핸들 · 앞바퀴) — 구운 차체 뒤에 붙여 화면에서 돌린다
    var axle = new T.Group();                       // 앞바퀴 조향축 묶음
    g.add(axle);
    var fronts = [];
    [0.60, -0.60].forEach(function (wz) {
      var hub = new T.Group();
      hub.position.set(0.66, 0.26, wz);
      axle.add(hub);
      MV.cyl(hub, 0.26, 0.26, 0.18, null, 0, 0, 0, { material: tire, seg: 14, rx: Math.PI / 2 });
      MV.cyl(hub, 0.11, 0.11, 0.20, null, 0, 0, 0, { material: chrome, seg: 10, rx: Math.PI / 2 });
      fronts.push(hub);
    });
    var steer = new T.Group();                      // 기둥 머리에 눕혀 단 핸들
    steer.position.set(0.40, 0.70, 0);
    steer.rotation.x = -2.27;                       // 운전자 쪽으로 40° 눕힌 각(정지) — 원판이 로봇을 본다
    g.add(steer);
    var rim = new T.Group();                        // 이 그룹이 로컬 Z(핸들 축)로 돈다
    steer.add(rim);
    // 테두리(토러스) · 살 3개 · 가운데 볼트 — 작은 화면에서도 핸들로 읽히게
    var ring = new T.Mesh(new T.TorusGeometry(0.15, 0.026, 6, 20), MV.mat(0x5a6068, { metal: 0.25, rough: 0.55 }));
    ring.castShadow = false;
    rim.add(ring);
    for (var sp = 0; sp < 3; sp++) {
      MV.box(rim, 0.28, 0.028, 0.022, null, 0, 0, 0, { material: MV.mat(0xcfd3d0, { metal: 0.35, rough: 0.45 }), rz: sp * Math.PI / 3, shadow: false });
    }
    MV.cyl(rim, 0.048, 0.048, 0.045, 0xffcf5a, 0, 0, 0, { seg: 10, rx: Math.PI / 2, material: MV.mat(0xffcf5a, { metal: 0.3, rough: 0.4 }) });
    g.userData.axle = axle;
    g.userData.frontWheels = fronts;
    g.userData.steer = steer;
    g.userData.rim = rim;
    g.userData.wheelBase = 1.44;                    // 앞·뒤 바퀴 축 간격(m)
    (parent || MV.root).add(g);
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
    // 앞 리프트 위 로봇 (정비 중)
    (function repBot() {
      var rb = MV.group(MV.root, REPAIR.cx - 4.7, 0.62, REPAIR.cz + 1.9, Math.PI / 2);
      MV.rbox(rb, 0.68, 0.42, 0.46, 0.08, null, 0, 0.2, 0, { material: MV.mat(0x9aa6c4, { metal: 0.35, rough: 0.5 }) });
      MV.box(rb, 0.5, 0.1, 0.4, null, 0, 0.44, 0, { material: MV.mat(0x2b2b33, { metal: 0.6, rough: 0.4 }) });
      MV.rbox(rb, 0.46, 0.26, 0.34, 0.06, null, 0, 0.62, 0.02, { material: MV.mat(0x9aa6c4, { metal: 0.35, rough: 0.5 }) });
      [-0.12, 0.12].forEach(function (x) {
        MV.cyl(rb, 0.06, 0.06, 0.06, 0x101018, x, 0.62, 0.19, { seg: 8, rx: Math.PI / 2, material: MV.mat(0x101018, { metal: 0.7, rough: 0.2 }) });
      });
      MV.sph(rb, 0.06, null, 0, 0.22, 0.24, { material: MV.mat(0xfff0c4, { emissive: 0x8fd6ff, emissiveIntensity: 1.4, rough: 0.3 }) });
      [-1, 1].forEach(function (s) {
        MV.box(rb, 0.24, 0.2, 0.5, null, s * 0.3, -0.06, 0, { material: MV.mat(0x2b2b33, { metal: 0.7, rough: 0.4 }) });
        MV.cyl(rb, 0.08, 0.08, 0.06, 0x2b2b33, s * 0.42, -0.05, 0.15, { seg: 10, rz: Math.PI / 2, material: MV.mat(0x2b2b33, { metal: 0.7, rough: 0.4 }) });
        MV.cyl(rb, 0.08, 0.08, 0.06, 0x2b2b33, s * 0.42, -0.05, -0.15, { seg: 10, rz: Math.PI / 2, material: MV.mat(0x2b2b33, { metal: 0.7, rough: 0.4 }) });
      });
      MV.flatten(rb);
    })();
    return g;
  }

  // ---------------------------------------------------------------- 상가 거리
  // 상가 6칸 — 클로드판 축척(한 칸 6.9m 폭 · 4.8m 깊이 · 3.2m 높이)
  //  설계 단위: 폭(z) 4.6 · 깊이(x) 3.2 · 벽높이 2.1
  var SHOP_W = 4.6, SHOP_D = 3.2, SHOP_H = 2.1;
  function shopZ(i) { return (i - 2.5) * (SHOP_W + 0.3); }

  function shopGoods(g, idx, col) {
    // 업종별 소품 — 가게 앞(서쪽 x=-SHOP_D/2 부근)에 진열한다.
    var fx = -SHOP_D / 2 - 0.15;
    if (idx === 0) {                      // 씽씽 장비 — 공구 상자·사다리·드릴
      MV.box(g, 0.5, 0.28, 0.7, null, fx - 0.3, 0.14, -1.5, { material: MV.mat(0xd8a13a, { rough: 0.7 }) });
      MV.box(g, 0.42, 0.24, 0.6, null, fx - 0.28, 0.4, -1.45, { material: MV.mat(0xc4882e, { rough: 0.7 }), ry: 0.12 });
      var ld = MV.group(g, fx - 0.34, 0, 1.35, 0.06);
      [-0.16, 0.16].forEach(function (x) {
        MV.box(ld, 0.06, 1.6, 0.06, null, x, 0.8, 0, { material: MV.mat(0xc9a26a, { rough: 0.85 }), rx: 0.1 });
      });
      for (var r = 0; r < 5; r++) MV.box(ld, 0.38, 0.045, 0.06, null, 0, 0.2 + r * 0.3, 0, { material: MV.mat(0xd8b98d, { rough: 0.85 }) });
      MV.box(g, 0.22, 0.16, 0.3, null, fx - 0.1, 0.08, -0.6, { material: MV.mat(0x4f6f8a, { rough: 0.6 }) });
    } else if (idx === 1) {               // 뚝딱 건축 — 벽돌·판재·손수레
      var bricks = [];
      for (var b = 0; b < 14; b++) {
        bricks.push({ x: fx - 0.2 - (b % 2) * 0.22, y: 0.06 + Math.floor(b / 4) * 0.12, z: -1.9 + (b % 4) * 0.24, ry: (b % 3) * 0.1 });
      }
      MV.inst(g, MV.boxGeo(0.2, 0.11, 0.22), MV.mat(0xb5694f, { rough: 0.95 }), bricks, { shadow: false });
      for (var pl = 0; pl < 5; pl++) {
        MV.box(g, 0.14, 0.06, 1.6, null, fx - 0.24, 0.04 + pl * 0.07, 0.5, { material: MV.mat(0xd8b98d, { rough: 0.9 }), ry: 0.03 * pl });
      }
      MV.box(g, 0.44, 0.3, 0.62, null, fx - 0.5, 0.26, 1.5, { material: MV.mat(0x8a9199, { metal: 0.4, rough: 0.6 }) });
      MV.cyl(g, 0.16, 0.16, 0.06, 0x33343a, fx - 0.52, 0.14, 1.32, { seg: 10, rx: Math.PI / 2, material: MV.mat(0x33343a, { rough: 0.9 }) });
    } else if (idx === 2) {               // 포근 가구 — 소파·의자·스탠드
      var sg = MV.group(g, fx - 0.26, 0, -0.9, 1.57);
      MV.rbox(sg, 1.0, 0.3, 0.6, 0.1, null, 0, 0.3, 0, { material: MV.mat(0xc98a6a, { rough: 0.85 }) });
      MV.rbox(sg, 1.0, 0.42, 0.18, 0.08, null, 0, 0.55, -0.22, { material: MV.mat(0xc98a6a, { rough: 0.85 }) });
      [-0.42, 0.42].forEach(function (x) { MV.rbox(sg, 0.16, 0.34, 0.58, 0.07, null, x, 0.42, 0, { material: MV.mat(0xb87a5c, { rough: 0.85 }) }); });
      MV.cyl(g, 0.22, 0.22, 0.06, 0xd9c8a8, fx - 0.3, 0.4, 1.2, { seg: 12, material: MV.mat(0xf0e2c4, { rough: 0.8 }) });
      MV.cyl(g, 0.04, 0.04, 0.4, 0x8a6a48, fx - 0.3, 0.2, 1.2, { seg: 6 });
      MV.cone(g, 0.18, 0.2, 0xfff0c8, fx - 0.3, 0.62, 1.2, { seg: 8, material: MV.mat(0xfff0c8, { emissive: 0xffcf7a, emissiveIntensity: 0.5, rough: 0.7 }) });
    } else if (idx === 3) {               // 냠냠 마트 — 과일 상자·채소 바구니
      var fruitCols = [0xe2604c, 0xf2a03c, 0xd8c23a, 0x8fb84a, 0x9a5fb0];
      for (var cr = 0; cr < 4; cr++) {
        var cz = -1.75 + cr * 0.62;
        MV.box(g, 0.62, 0.28, 0.5, null, fx - 0.28, 0.2, cz, { material: MV.mat(0xc9a26a, { rough: 0.92 }) });
        var fr = [];
        for (var f2 = 0; f2 < 6; f2++) fr.push({ x: fx - 0.5 + (f2 % 2) * 0.2, y: 0.4, z: cz - 0.16 + Math.floor(f2 / 2) * 0.16, s: 0.9 });
        MV.inst(g, MV.sphGeo(0.085, 7, 6), MV.mat(fruitCols[cr], { rough: 0.75 }), fr, { shadow: false });
      }
      // 채소 바구니 + 가격 팻말
      MV.cyl(g, 0.34, 0.28, 0.26, 0xb08a5a, fx - 0.4, 0.13, 1.5, { seg: 12, rough: 0.9 });
      var veg = [];
      for (var v2 = 0; v2 < 7; v2++) veg.push({ x: fx - 0.4 + Math.cos(v2) * 0.18, y: 0.28, z: 1.5 + Math.sin(v2) * 0.18, s: 1.1, sy: 0.8 });
      MV.inst(g, MV.sphGeo(0.09, 6, 5), MV.mat(0x6aa83c, { rough: 0.85 }), veg, { shadow: false });
      MV.box(g, 0.02, 0.24, 0.02, null, fx - 0.1, 0.14, 1.86, { material: MV.mat(0xd8c8a8, { rough: 0.9 }), shadow: false });
      MV.box(g, 0.16, 0.12, 0.01, null, fx - 0.1, 0.24, 1.86, { material: MV.mat(0xfffaf0, { rough: 0.9 }), shadow: false });
    } else if (idx === 4) {               // 달콤 카페 — 야외 테이블·의자·칠판
      [[0.4, -1.5], [0.4, 1.35]].forEach(function (p, k) {
        var tg = MV.group(g, fx - 0.55, 0, p[1], 0);
        MV.cyl(tg, 0.34, 0.34, 0.05, null, 0, 0.5, 0, { material: MV.mat(0xf6ecd8, { rough: 0.8 }), seg: 14 });
        MV.cyl(tg, 0.04, 0.04, 0.5, 0x7d8794, 0, 0.25, 0, { seg: 6, material: MV.mat(0x7d8794, { metal: 0.5, rough: 0.5 }) });
        MV.cyl(tg, 0.2, 0.24, 0.03, 0x6b5a49, 0, 0.02, 0, { seg: 10 });
        MV.cyl(tg, 0.05, 0.045, 0.07, 0xfff8ec, 0, 0.56, 0, { seg: 10, material: MV.mat(0xfff8ec, { rough: 0.5 }) });
        MV.cyl(tg, 0.045, 0.04, 0.05, 0xc98a4a, 0, 0.615, 0, { seg: 10, material: MV.mat(0x6b4226, { rough: 0.6 }) });
        [-1, 1].forEach(function (s2) {
          var ch = MV.group(tg, s2 * 0.5, 0, 0, 0);
          MV.box(ch, 0.3, 0.04, 0.3, null, 0, 0.3, 0, { material: MV.mat(0xd8b98d, { rough: 0.85 }) });
          MV.box(ch, 0.05, 0.34, 0.3, null, s2 * 0.13, 0.5, 0, { material: MV.mat(0xd8b98d, { rough: 0.85 }) });
          [[-0.11, -0.11], [0.11, 0.11], [-0.11, 0.11]].forEach(function (l) {
            MV.box(ch, 0.03, 0.3, 0.03, null, l[0], 0.15, l[1], { material: MV.mat(0x8a6642, { rough: 0.85 }) });
          });
        });
      });
      var cb = MV.group(g, fx - 0.1, 0, 2.0, 0.3);
      MV.box(cb, 0.06, 0.8, 0.5, null, 0, 0.55, 0, { material: MV.mat(0x2f3238, { rough: 0.9 }) });
      MV.box(cb, 0.07, 0.52, 0.36, null, -0.01, 0.6, 0, { material: MV.mat(0x24262b, { rough: 0.95 }) });
      [-0.3, 0.3].forEach(function (z) { MV.box(cb, 0.05, 0.15, 0.05, null, 0, 0.08, z, { material: MV.mat(0x6b5a49, { rough: 0.9 }) }); });
    } else {                              // 번쩍 충전소 — 충전 기둥·케이블
      var eg = MV.group(g, fx - 0.55, 0, -1.2, 0);
      MV.rbox(eg, 0.5, 1.1, 0.34, 0.08, null, 0, 0.55, 0, { material: MV.mat(0xf2f4f6, { rough: 0.6 }) });
      MV.box(eg, 0.42, 0.3, 0.06, null, 0, 0.86, 0.2, { material: MV.mat(0x2b3a44, { metal: 0.4, rough: 0.3 }), shadow: false });
      MV.box(eg, 0.16, 0.16, 0.04, null, 0, 0.86, 0.24, { material: MV.mat(0xffd166, { emissive: 0xffb020, emissiveIntensity: 1.1, rough: 0.4 }), shadow: false });
      MV.cyl(eg, 0.02, 0.02, 0.6, 0x2f3238, 0.18, 0.7, 0.3, { seg: 6, rx: 0.5, ry: 0.4, material: MV.mat(0x33363c, { rough: 0.8 }) });
      MV.box(eg, 0.2, 0.26, 0.14, null, 0.18, 0.42, 0.62, { material: MV.mat(0x33363c, { rough: 0.8 }) });
      MV.cyl(g, 0.28, 0.3, 0.14, 0xfff3c8, fx - 0.9, 0.07, 1.4, { seg: 12, material: MV.mat(0xe8e2d4, { rough: 0.9 }) });
    }
  }

  function buildShops() {
    // ---- 보도 · 광장 (마을 타원 동쪽 끝에서 가게 앞까지) — v3.4 상가를 대지 맨 오른쪽으로 밀었다
    var walk = MV.roundedRectPoints(66.6, 73.2, -16.4, 16.4, 3.0, 1.6);
    MV.ribbon(MV.root, walk, 2.6, 0.014, 0xd6ba83, { closed: true, rough: 0.98 });
    MV.ribbon(MV.root, walk, 2.3, 0.02, 0xe6d0a2, { closed: true, rough: 0.97 });
    // 보도 타일 결 (두 줄)
    var tiles = [];
    for (var t = 0; t < 34; t++) {
      for (var c = 0; c < 2; c++) tiles.push({ x: 65.1 + c * 1.5, y: 0.024, z: -15.2 + t * 0.92, sx: 1, sy: 1, sz: 1 });
    }
    MV.inst(MV.root, MV.boxGeo(1.3, 0.004, 0.06), MV.mat(0xe0c898, { rough: 0.95 }), tiles, { shadow: false });
    // 가게 앞 연석
    MV.curbs([[64.8, -15.6], [64.8, 15.6]], 0.0, 0.05, 0xdcc9a4, 0.5);

    SHOPS.forEach(function (s, idx) {
      var g = MV.group(MV.root, 71.0, 0, shopZ(idx), 0);
      var base = new T.Color(s.color);
      var wall = MV.mat(base.clone().lerp(new T.Color(0xfff8ec), 0.7), { rough: 0.9 });
      var band = MV.mat(base, { rough: 0.75 });
      var cream = MV.mat(0xfaf2e2, { rough: 0.85 });
      var glass = MV.mat(0x86bfcf, { metal: 0.45, rough: 0.12, emissive: 0x223a44, emissiveIntensity: 0.25 });
      var dx = -SHOP_D / 2;

      // 기단 · 몸체 · 벽
      MV.rbox(g, SHOP_D + 0.3, 0.16, SHOP_W + 0.24, 0.03, null, 0, 0.08, 0, { material: MV.mat(0xdccbb0, { rough: 0.93 }) });
      MV.box(g, SHOP_D, SHOP_H, SHOP_W, null, 0, SHOP_H / 2 + 0.14, 0, { material: wall });
      MV.box(g, SHOP_D + 0.16, 0.1, SHOP_W + 0.16, null, 0, 0.22, 0, { material: MV.mat(0xe6dbc4, { rough: 0.9 }) });
      // 지붕 — 평지붕 + 난간
      MV.box(g, SHOP_D + 0.5, 0.14, SHOP_W + 0.5, null, 0, SHOP_H + 0.2, 0, { material: MV.mat(0xc9c0ad, { rough: 0.92 }) });
      var par = MV.mat(base.clone().lerp(new T.Color(0xffffff), 0.35), { rough: 0.8 });
      [[0, SHOP_W / 2 + 0.2, SHOP_D + 0.5, 0.12], [0, -SHOP_W / 2 - 0.2, SHOP_D + 0.5, 0.12]].forEach(function (p) {
        MV.box(g, p[2], 0.34, p[3], null, 0, SHOP_H + 0.4, p[1], { material: par });
      });
      // 옥상 AC·환기
      MV.box(g, 0.7, 0.4, 0.8, null, 0.5, SHOP_H + 0.42, -1.2, { material: MV.mat(0xbfc7cc, { metal: 0.4, rough: 0.7 }) });
      MV.cyl(g, 0.12, 0.12, 0.3, 0xb0b8bd, 0.5, SHOP_H + 0.7, -1.2, { seg: 8 });
      if (idx % 2 === 0) MV.sph(g, 0.1, 0xcfd6dc, -0.9, SHOP_H + 0.35, 1.6, { wseg: 6, hseg: 5 });

      // ---- 서쪽 정면: 진열창 · 문
      // 창틀
      MV.rbox(g, 0.12, 1.5, SHOP_W - 0.5, 0.02, null, dx - 0.02, 1.1, 0, { material: cream });
      MV.box(g, 0.05, 1.24, SHOP_W - 0.64, null, dx - 0.1, 1.1, 0, { material: glass, shadow: false });
      // 창살 3 + 세로 1
      [-1.3, 0.3, 1.7].forEach(function (z) {
        MV.box(g, 0.07, 1.24, 0.05, null, dx - 0.12, 1.1, z, { material: cream, shadow: false });
      });
      MV.box(g, 0.07, 0.05, SHOP_W - 0.64, null, dx - 0.12, 1.1, 0, { material: cream, shadow: false });
      MV.box(g, 0.07, 0.05, SHOP_W - 0.64, null, dx - 0.12, 0.58, 0, { material: cream, shadow: false });
      // 창 안쪽 진열대 실루엣
      for (var sh = 0; sh < 3; sh++) {
        MV.box(g, 0.3, 0.05, SHOP_W - 0.9, null, dx + 0.16, 0.7 + sh * 0.32, 0, { material: MV.mat(0xd8cdb8, { rough: 0.9 }), shadow: false });
      }
      // 출입문 (남쪽 끝)
      var dz = SHOP_W / 2 - 0.62;
      MV.rbox(g, 0.14, 1.75, 1.0, 0.03, null, dx - 0.02, 0.9, dz, { material: cream });
      MV.box(g, 0.06, 1.5, 0.76, null, dx - 0.09, 0.88, dz, { material: glass, shadow: false });
      MV.box(g, 0.05, 1.5, 0.06, null, dx - 0.11, 0.88, dz, { material: cream, shadow: false });
      MV.cyl(g, 0.03, 0.03, 0.26, 0xd8b062, dx - 0.14, 0.9, dz + 0.28, { seg: 6, rx: Math.PI / 2, material: MV.mat(0xd8b062, { metal: 0.6, rough: 0.4 }) });
      // 문턱 · 매트
      MV.box(g, 0.7, 0.06, 1.1, null, dx - 0.34, 0.17, dz, { material: MV.mat(0xe2d6bd, { rough: 0.9 }) });
      MV.box(g, 0.62, 0.02, 0.9, null, dx - 0.42, 0.19, dz, { material: MV.mat(0x8a5a44, { rough: 0.95 }), shadow: false });

      // ---- 줄무늬 차양 (서쪽으로 들쭉날쭉)
      var aw = MV.group(g, dx - 0.1, 1.95, 0, 0);
      aw.rotation.z = 0.24;
      var stripes = 9, sw = (SHOP_W + 0.2) / stripes;
      for (var st = 0; st < stripes; st++) {
        MV.box(aw, 1.0, 0.06, sw * 0.96, null, -0.45, 0, -SHOP_W / 2 - 0.1 + sw * (st + 0.5),
          { material: MV.mat(st % 2 ? s.color : 0xfdf7ea, { rough: 0.9 }), shadow: false });
      }
      // 차양 끝 물결 (조각 술)
      var sc = [];
      for (var k = 0; k < stripes; k++) {
        if (k % 2) continue;
        sc.push({ x: -0.93, y: -0.12, z: -SHOP_W / 2 - 0.1 + sw * (k + 0.5), s: 0.72 });
      }
      MV.inst(aw, MV.sphGeo(0.1, 6, 5), MV.mat(s.color, { rough: 0.85 }), sc, { shadow: false });
      // 차양 지지대
      [-SHOP_W / 2 + 0.3, SHOP_W / 2 - 0.3].forEach(function (z) {
        MV.box(g, 0.06, 0.06, 0.9, null, dx - 0.55, 1.86, z, { material: MV.mat(0x8a9199, { metal: 0.5, rough: 0.5 }), shadow: false });
      });

      // ---- 입체 간판 (테두리·조명)
      var sg = MV.group(g, dx - 0.16, SHOP_H + 0.16, 0, 0);
      MV.box(sg, 0.18, 0.8, SHOP_W - 0.14, null, 0, 0, 0, { material: MV.mat(0x3a3630, { rough: 0.8 }) });
      MV.box(sg, 0.06, 0.66, SHOP_W - 0.26, null, -0.1, 0, 0, { material: band });
      MV.box(sg, 0.05, 0.84, 0.07, null, -0.16, 0, SHOP_W / 2 - 0.1, { material: cream, shadow: false });
      MV.box(sg, 0.05, 0.84, 0.07, null, -0.16, 0, -SHOP_W / 2 + 0.1, { material: cream, shadow: false });
      MV.textPlane(sg, [s.name], 3.3, -0.14, 0, 0, { px: 96, ry: -Math.PI / 2, color: '#fffaf0', pad: 0.24, bg: 'rgba(52,44,38,0.35)' });
      // 간판 아래 작은 조명 3개
      var lights = [];
      for (var l = 0; l < 3; l++) lights.push({ x: -0.12, y: -0.45, z: -1.2 + l * 1.2 });
      MV.inst(sg, MV.sphGeo(0.05, 6, 5), MV.mat(0xfff0c8, { emissive: 0xffca6e, emissiveIntensity: 1.3, rough: 0.4 }), lights, { shadow: false });

      // ---- 처마 밑 매다는 등
      var lamp = MV.group(g, dx - 0.3, 1.78, dz - 1.15, 0);
      MV.cyl(lamp, 0.015, 0.015, 0.18, 0x8a9199, 0, 0.09, 0, { seg: 4 });
      MV.cone(lamp, 0.1, 0.1, null, 0, 0.0, 0, { material: MV.mat(0x3a3f48, { rough: 0.8 }), seg: 8 });
      MV.sph(lamp, 0.055, null, 0, -0.08, 0, { material: MV.mat(0xfff4d5, { emissive: 0xffca6e, emissiveIntensity: 1.4, rough: 0.35 }) });

      // ---- 화분 · 상자 · 소품
      MV.cyl(g, 0.22, 0.17, 0.32, 0xc9a276, dx - 0.35, 0.16, -SHOP_W / 2 + 0.32, { seg: 10, rough: 0.9 });
      MV.sph(g, 0.26, 0x6fb85f, dx - 0.35, 0.42, -SHOP_W / 2 + 0.32, { wseg: 7, hseg: 5 });
      shopGoods(g, idx, s.color);

      // 뒷면 — 서비스 문·환기구·쓰레기통 (놀이공원 쪽에서 볼 때)
      MV.rbox(g, 0.1, 1.5, 0.8, 0.02, null, SHOP_D / 2 + 0.02, 0.85, -0.9, { material: MV.mat(0x8a93a0, { metal: 0.4, rough: 0.5 }) });
      [-0.1, 0.5].forEach(function (z) {
        MV.box(g, 0.05, 0.3, 0.4, null, SHOP_D / 2 + 0.04, 1.6, z, { material: MV.mat(0x9aa3ab, { metal: 0.4, rough: 0.6 }), shadow: false });
      });
      MV.cyl(g, 0.26, 0.3, 0.7, null, SHOP_D / 2 + 0.5, 0.35, 1.1, { material: MV.mat(0x5f6a63, { rough: 0.85 }), seg: 10 });
      MV.cyl(g, 0.28, 0.28, 0.06, null, SHOP_D / 2 + 0.5, 0.72, 1.1, { material: MV.mat(0x4a524c, { rough: 0.85 }), seg: 10 });
      // 옆면 창 (남쪽 벽) — 골목에서도 가게로 읽히게
      MV.box(g, SHOP_D * 0.5, 0.7, 0.06, null, 0.2, 1.35, SHOP_W / 2 + 0.02, { material: glass, shadow: false });
      MV.box(g, SHOP_D * 0.5 + 0.12, 0.08, 0.1, null, 0.2, 1.74, SHOP_W / 2 + 0.03, { material: cream, shadow: false });

      MV.flatten(g);
    });

    // ---- 거리 가로등·벤치·쓰레기통·화분
    [-13.4, -6.4, 6.4, 13.4].forEach(function (z) { MV.lamp(65.4, z, 2.4); });
    [[-13.8, 1], [-6.4, -1], [6.4, 1], [13.8, -1]].forEach(function (p) {
      MV.bench(64.9, p[0], -Math.PI / 2);
      MV.cyl(MV.root, 0.17, 0.15, 0.46, null, 64.7, 0.23, p[0] + p[1] * 0.9, { material: MV.mat(0x6f7a6a, { rough: 0.85 }), seg: 12 });
    });
    // 화분 줄 — 보도 가장자리
    for (var pf = 0; pf < 6; pf++) {
      var pz2 = -14.0 + pf * 5.6;
      if (Math.abs(pz2 - 0.4) < 4.0) continue;   // 길 입구는 비워 둔다
      MV.cyl(MV.root, 0.26, 0.2, 0.4, 0xb98a62, 65.5, 0.2, pz2, { seg: 12, rough: 0.9 });
      MV.flowers(MV.root, 65.5, pz2, 0.26, 6, [0xff9db5, 0xffd166, 0xfff3e2], pf);
    }
    // 거리 표지 (마을 → 상가)
    (function shopSign() {
      var g = MV.group(MV.root, 65.4, 0, -17.2, 0.35);
      MV.cyl(g, 0.08, 0.1, 2.3, 0x8a6642, 0, 1.15, 0, { seg: 8, rough: 0.9 });
      MV.box(g, 2.6, 0.8, 0.1, null, 0.35, 2.1, 0, { material: MV.mat(0xf7efdc, { rough: 0.85 }) });
      MV.textPlane(g, ['상가 거리 →'], 2.3, 0.35, 2.12, 0.07, { px: 105, color: '#3c4a3a', pad: 0.22 });
    })();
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
    // 서·동 옆면 창 2개씩 + 뒤 창 1개 (광장·거리에서도 은행으로 읽히게)
    [-1.9, 1.9].forEach(function (z) {
      [-BANK.hw - 0.03, BANK.hw + 0.03].forEach(function (x, k) {
        MV.box(g, 0.06, 1.15, 1.0, null, x, 1.75, z, { material: MV.mat(0x9fd4e0, { metal: 0.5, rough: 0.15 }) });
        MV.box(g, 0.1, 0.14, 1.16, null, x + (k ? 0.02 : -0.02), 1.12, z, { material: MV.mat(0xe8ddc6, { rough: 0.8 }), shadow: false });
      });
    });
    [-2.2, 2.2].forEach(function (x) {
      MV.box(g, 1.0, 1.0, 0.06, null, x, 1.75, BANK.hd + 0.03, { material: MV.mat(0x9fd4e0, { metal: 0.5, rough: 0.15 }) });
    });
    // 지붕 처마 몰딩 · 측면 간판
    MV.box(g, BANK.hw * 2 + 0.9, 0.16, BANK.hd * 2 + 0.9, null, 0, 3.4, 0, { material: MV.mat(0xe0d4bb, { rough: 0.85 }), shadow: false });
    MV.textPlane(g, ['마을 은행'], 3.2, -BANK.hw - 0.08, 2.5, 0, { px: 110, color: '#3b3a33', pad: 0.24, bg: 'rgba(250,244,228,0.9)', ry: -Math.PI / 2 });
    // 동전 표시
    MV.cyl(g, 0.62, 0.62, 0.16, null, 0, 3.98, -BANK.hd + 0.2, { material: MV.mat(0xf2c14e, { metal: 0.7, rough: 0.3 }), seg: 20, rx: Math.PI / 2 });
    MV.flatten(g);
    MV.textPlane(g, ['마을 은행'], 5.4, 0, 2.6, -BANK.hd - 0.62, { px: 128, color: '#3b3a33', pad: 0.28, bg: 'rgba(250,244,228,0.95)', border: 'rgba(160,145,110,0.8)' });
    return g;
  }

  // ---------------------------------------------------------------- 동북쪽 — 놀이공원 주차장 · 과수원
  function buildEast() {
    // 진입로 (마을 둘레 길 → 주차장) — 과수원 밭을 피해 동쪽으로
    MV.ribbon(MV.root, [[76, -23.6], [76, -32]], 2.2, 0.02, 0xe0c795, { rough: 0.97 });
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
    // 공원까지 걷는 길 (주차장 → 정문 광장) — 마을 광장 북쪽을 지난다
    MV.ribbon(MV.root, [[61.6, -33.6], [50, -33.0], [34, -32.0], [14, -31.0], [3.4, -30.4]], 1.6, 0.022, 0xe0c795, { rough: 0.97 });

    // ---- 과수원 — v3.4 에 상가를 맨 오른쪽으로 밀어 밭을 두 곳으로 줄였다.
    //  · 북밭: 상가·마을 광장 북쪽(놀이공원 주차장 아래) 3×4
    for (var ix = 0; ix < 3; ix++) {
      for (var iz = 0; iz < 3; iz++) {
        var tx = 64.0 + ix * 4.2 + ((iz % 2) ? 0.3 : -0.3);
        var tz = -28.4 + iz * 4.6;
        MV.tree(tx, tz, 1.05 + ((ix + iz) % 3) * 0.06, { leaf: 0x6cae55, leaf2: 0x5a9a4a });
      }
    }
    //  · 남밭: 은행 서쪽 자투리 1×3
    for (var ic = 0; ic < 3; ic++) {
      MV.tree(55.4 + ic * 4.4, 22.6 + (ic % 2 ? 0.4 : -0.4), 1.05, { leaf: 0x6cae55, leaf2: 0x5a9a4a });
    }
    // 과수원 길 · 안내판
    MV.ribbon(MV.root, [[66.3, -15.2], [66.6, -19.0], [66.6, -24.0], [66.6, -28.0]], 1.2, 0.019, 0xe0c795, { rough: 0.97 });
    (function osign() {
      var g = MV.group(MV.root, 62.4, 0, -18.6, -0.5);
      MV.cyl(g, 0.08, 0.1, 2.3, 0x8a6642, 0, 1.15, 0, { seg: 7, rough: 0.9 });
      MV.box(g, 3.0, 0.95, 0.1, null, 0.3, 2.15, 0, { material: MV.mat(0xf7efdc, { rough: 0.85 }) });
      MV.textPlane(g, ['마을 과수원'], 2.6, 0.3, 2.2, 0.07, { px: 110, color: '#3c4a3a', pad: 0.22 });
    })();
    // 그늘 벤치
    [[57.6, 19.4], [64.6, 19.6], [60.8, 25.0]].forEach(function (p, k) {
      MV.bench(p[0], p[1], k * 0.8);
      MV.tree(p[0] - 1.7, p[1] + 0.4, 1.2);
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
    // 바닥 — v3.4 에 타원이 커진 만큼 동쪽(놀이공원 동남쪽·상가 북쪽)으로 옮겼다.
    MV.ribbon(MV.root, MV.roundedRectPoints(47.0, 61.0, -32.0, -20.0, 4.4, 2), 0.0, 0.0, 0, { closed: false, material: MV.mat(0xe0c795, { rough: 0.97 }) });
    MV.ribbon(MV.root, MV.roundedRectPoints(47.0, 61.0, -32.0, -20.0, 4.4, 2), 3.0, 0.02, 0xe0c795, { closed: true, rough: 0.97 });
    MV.ribbon(MV.root, MV.roundedRectPoints(48.6, 59.4, -30.6, -21.4, 3.6, 2), 0.0, 0.0, 0, { closed: false, material: MV.mat(0xf0dfbb, { rough: 0.96 }) });
    // 음악당 (팔각 정자)
    (function bandstand() {
      var g = MV.group(MV.root, 54.0, 0, -26.0, 0.35);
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
    [[49.4, -30.4, 1.15], [58.6, -30.2, 1.1], [49.6, -21.4, 1.05], [58.8, -21.6, 1.1], [54.0, -31.4, 1.0]].forEach(function (p) {
      var pit = new T.Mesh(new T.CircleGeometry(1.35, 24), MV.mat(0x8cc96e, { rough: 0.98 }));
      pit.rotation.x = -Math.PI / 2;
      pit.position.set(p[0], 0.025, p[1]);
      pit.receiveShadow = true;
      MV.root.add(pit);
      MV.tree(p[0], p[1], p[2]);
    });
    [[50.8, -26.0, Math.PI / 2], [57.2, -26.0, -Math.PI / 2], [54.0, -23.4, 0], [54.0, -28.6, Math.PI]].forEach(function (b) {
      MV.bench(b[0], b[1], b[2]);
    });
    var cols = [0xff9db5, 0xffd166, 0xfff8f0, 0xc79bf0, 0xff8f6b];
    for (var f = 0; f < 10; f++) {
      var a2 = f / 10 * Math.PI * 2 + 0.4;
      for (var k = 0; k < 2; k++) {
        MV.sph(MV.root, 0.2, cols[(f + k) % 5], 54.0 + Math.cos(a2) * (4.4 + k * 0.45), 0.09,
          -26.0 + Math.sin(a2) * (4.4 + k * 0.45), { rough: 0.85, wseg: 7, hseg: 5, shadow: false });
      }
    }
    MV.lamp(48.6, -21.8, 2.4);
    MV.lamp(59.4, -30.6, 2.4);
    // 표지
    (function sqSign() {
      var g = MV.group(MV.root, 47.4, 0, -21.9, -1.35);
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
    MV.ribbon(MV.root, [[-84.5, 0.6], [-72, 0.6], [-62, 0.6]], 1.2, 0.02, 0xe0c795, { rough: 0.97 });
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

  // ---------------------------------------------------------------- 동쪽 산림욕장 (v4.2.0)
  // 서킷 오른쪽(동쪽) 대지 밖 넓은 공터 — 사용자가 사진에 노란 동그라미로 표시한 자리.
  //  · 순환 산책로 · 나무 데크 전망대 · 원두막 쉼터 · 벤치 · 이정표 · '산림욕장' 안내판
  //  · 나무 20종(수형·색감·수피가 다름)과 꽃 5종을 심는다.
  //  바닥·나무·표지판은 모두 정적이라 전역 굽기(MV.bakeStatic)가 몇 메시로 합친다.
  var PARK = { x0: 96, x1: 166, z0: 14, z1: 86 };

  function dist2poly(px, pz, path) {
    var best = 1e9;
    for (var i = 0; i + 1 < path.length; i++) {
      var a = path[i], b = path[i + 1];
      var dx = b[0] - a[0], dz = b[1] - a[1];
      var L2 = dx * dx + dz * dz || 1e-9;
      var t = ((px - a[0]) * dx + (pz - a[1]) * dz) / L2;
      t = t < 0 ? 0 : (t > 1 ? 1 : t);
      var d = Math.hypot(px - (a[0] + dx * t), pz - (a[1] + dz * t));
      if (d < best) best = d;
    }
    return best;
  }

  function parkDeck(cx, cz, w, d) {
    // 나무 데크 — 기둥·마루·난간. 앞면은 -z(숲 쪽)
    var g = MV.group(MV.root, cx, 0, cz, 0);
    var deck = MV.mat(0xc79a63, { rough: 0.88 });
    var deck2 = MV.mat(0xb58753, { rough: 0.9 });
    var post = MV.mat(0x8f6a42, { rough: 0.92 });
    MV.box(g, w, 0.3, d, null, 0, 0.15, 0, { material: MV.mat(0x9a8464, { rough: 0.95 }) });
    for (var i = 0; i < Math.round(w / 0.62); i++) {
      MV.box(g, 0.56, 0.08, d, null, -w / 2 + 0.31 + i * 0.62, 0.34, 0, { material: i % 2 ? deck : deck2, shadow: false });
    }
    // 난간 — 뒤·양옆
    [[0, -d / 2 + 0.06, w, 0.06], [-w / 2 + 0.06, 0, 0.06, d], [w / 2 - 0.06, 0, 0.06, d]].forEach(function (r) {
      MV.box(g, r[2], 0.08, r[3], null, r[0], 0.98, r[1], { material: deck });
      MV.box(g, r[2], 0.06, r[3], null, r[0], 0.68, r[1], { material: deck2, shadow: false });
    });
    for (var k = 0; k <= 4; k++) {
      MV.box(g, 0.1, 0.72, 0.1, null, -w / 2 + 0.06 + k * (w - 0.12) / 4, 0.64, -d / 2 + 0.06, { material: post });
    }
    // 계단 (왼쪽)
    for (var s = 0; s < 3; s++) {
      MV.box(g, 1.6, 0.1, 0.32, null, -w / 2 - 0.9 - s * 0.3, 0.3 - s * 0.1, d / 2 - 0.6, { material: deck2, shadow: false });
    }
    return g;
  }

  function parkShelter(cx, cz) {
    // 원두막 쉼터 — 6각 기둥 + 초가 지붕 + 걸상
    var g = MV.group(MV.root, cx, 0, cz, 0.3);
    var wood = MV.mat(0x9a7048, { rough: 0.9 });
    var thatch = MV.mat(0xd9b96a, { rough: 0.95 });
    var thatch2 = MV.mat(0xc2a253, { rough: 0.95 });
    MV.cyl(g, 2.5, 2.7, 0.22, null, 0, 0.11, 0, { seg: 6, material: MV.mat(0xd8cbb0, { rough: 0.92 }) });
    for (var i = 0; i < 6; i++) {
      var a = i * Math.PI / 3 + Math.PI / 6;
      MV.cyl(g, 0.1, 0.12, 2.2, null, Math.cos(a) * 2.1, 1.1, Math.sin(a) * 2.1, { seg: 7, material: wood });
    }
    MV.cone(g, 3.0, 1.5, null, 0, 2.9, 0, { seg: 6, material: thatch });
    MV.cone(g, 2.2, 1.1, null, 0, 3.5, 0, { seg: 6, ry: 0.52, material: thatch2 });
    MV.sph(g, 0.14, 0xd9b96a, 0, 4.1, 0, { wseg: 6, hseg: 5, material: MV.mat(0xc98a4a, { rough: 0.8 }) });
    for (var b = 0; b < 3; b++) {
      var ab = b * Math.PI * 2 / 3;
      var bx = Math.cos(ab) * 1.35, bz = Math.sin(ab) * 1.35;
      MV.box(g, 1.5, 0.1, 0.42, null, bx, 0.46, bz, { material: MV.mat(0xc08a55, { rough: 0.88 }), ry: -ab });
      MV.box(g, 1.5, 0.36, 0.09, null, bx, 0.68, bz - 0.16, { material: MV.mat(0xa97745, { rough: 0.9 }), ry: -ab });
    }
    return g;
  }

  function parkSign(cx, cz, ry) {
    // '산림욕장' 안내 표지판 — 기둥 2개 · 나무 판 · 글자
    var g = MV.group(MV.root, cx, 0, cz, ry);
    var wood = MV.mat(0x8a6642, { rough: 0.9 });
    [-1.5, 1.5].forEach(function (x) { MV.cyl(g, 0.11, 0.13, 2.5, null, x, 1.25, 0, { seg: 7, material: wood }); });
    MV.box(g, 3.6, 1.15, 0.14, null, 0, 2.0, 0, { material: MV.mat(0x5f7a4a, { rough: 0.85 }) });
    MV.box(g, 3.7, 0.12, 0.2, null, 0, 2.62, 0, { material: MV.mat(0xf4efe2, { rough: 0.8 }), shadow: false });
    MV.textPlane(g, ['산림욕장'], 2.6, 0, 2.16, 0.09, { px: 150, color: '#fff8e8', pad: 0.24 });
    MV.textPlane(g, ['치유의 숲 · 산책로 2.4km'], 2.9, 0, 1.76, 0.09, { px: 96, color: '#eaf4dd', pad: 0.2 });
    return g;
  }

  function parkArrow(cx, cz, ry, label) {
    // 이정표 — 기둥 하나에 나무 팻말
    var g = MV.group(MV.root, cx, 0, cz, ry);
    MV.cyl(g, 0.09, 0.11, 2.2, 0x8a6642, 0, 1.1, 0, { seg: 7, material: MV.mat(0x8a6642, { rough: 0.9 }) });
    MV.box(g, 1.5, 0.36, 0.08, null, 0.62, 1.95, 0, { material: MV.mat(0xd8c9a4, { rough: 0.88 }) });
    MV.textPlane(g, [label], 1.3, 0.62, 1.95, 0.05, { px: 96, color: '#3c4a3a', pad: 0.18 });
    return g;
  }

  MV.buildForestPark = function () {
    var P = PARK;
    // ---- 바닥 — 대지 밖 들판 위에 잔디 마당을 깔아 숲길이 드러나게
    var shape = new T.Shape();
    var pts = MV.roundedRectPoints(P.x0, P.x1, -P.z1, -P.z0, 12, 2);
    pts.forEach(function (p, i) { if (i) shape.lineTo(p[0], p[1]); else shape.moveTo(p[0], p[1]); });
    var plate = new T.Mesh(new T.ShapeGeometry(shape, 8), MV.mat(0x8dc45e, { rough: 0.99 }));
    plate.rotation.x = -Math.PI / 2;
    plate.position.y = 0.004;
    plate.receiveShadow = true;
    MV.root.add(plate);
    // 마당 테두리 흙길
    MV.ribbon(MV.root, MV.roundedRectPoints(P.x0, P.x1, P.z0, P.z1, 12, 2.4), 1.1, 0.012, 0xe0c795, { closed: true, rough: 0.98 });

    // ---- 산책로 — 큰 순환로 하나 + 입구·전망대·쉼터 지선
    var loop = [];
    for (var i = 0; i < 56; i++) {
      var a = i / 56 * Math.PI * 2;
      var rr = 25 + Math.sin(a * 3 + 0.6) * 2.4;
      loop.push([131 + Math.cos(a) * rr, 54 + Math.sin(a) * rr * 0.8]);
    }
    MV.ribbon(MV.root, loop, 2.1, 0.02, 0xdcc9a6, { closed: true, rough: 0.97 });
    MV.ribbon(MV.root, loop, 0.12, 0.024, 0xc9b48d, { closed: true, rough: 0.95 });
    var entry = [[97.5, 44], [103, 47], [108, 50], [112, 54], [115, 57]];
    MV.ribbon(MV.root, entry, 2.0, 0.021, 0xdcc9a6, { rough: 0.97 });
    var toDeck = [[131, 74], [134, 79], [137, 83]];
    MV.ribbon(MV.root, toDeck, 1.6, 0.021, 0xdcc9a6, { rough: 0.97 });
    var toShelter = [[128, 34], [126, 29], [125, 24]];
    MV.ribbon(MV.root, toShelter, 1.6, 0.021, 0xdcc9a6, { rough: 0.97 });
    // 오솔길 — 순환로에서 숲속으로 새는 좁은 길 두 개
    var spurs = [
      [[118, 60], [121, 66], [124, 70]],
      [[144, 55], [148, 49], [151, 44]],
      [[131, 34], [136, 31], [141, 33]]
    ];
    spurs.forEach(function (s) { MV.ribbon(MV.root, s, 0.95, 0.019, 0xd8c49c, { rough: 0.98 }); });

    // ---- 안내판 · 이정표 · 데크 · 쉼터
    parkSign(98.5, 41.0, -0.95);
    parkArrow(115, 57, -2.4, '← 전망대 0.6km');
    parkArrow(131, 76, 0.0, '원두막 0.4km →');
    parkDeck(137, 84, 9.0, 5.4);
    parkShelter(124, 21.5);
    // 데크 위 그늘막
    (function deckRoof() {
      var g = MV.group(MV.root, 137, 0, 84, 0);
      [-3.6, 3.6].forEach(function (x) { MV.cyl(g, 0.08, 0.09, 2.5, 0x8f6a42, x, 1.55, -2.0, { seg: 6 }); });
      MV.box(g, 8.6, 0.12, 3.4, null, 0, 2.86, -1.1, { material: MV.mat(0x8a7a5a, { rough: 0.9 }), rx: 0.1 });
    })();

    // ---- 벤치 · 램프 (순환로 바깥쪽) — 길을 막지 않게 3m 띄운다
    for (var b = 0; b < 9; b++) {
      var ib = Math.round(b * loop.length / 9) % loop.length;
      var pb = loop[ib], pn = loop[(ib + 2) % loop.length];
      var dx = pn[0] - pb[0], dz = pn[1] - pb[1];
      var L = Math.hypot(dx, dz) || 1;
      var ox = -dz / L, oz = dx / L;
      var sgn = (pb[0] < 131 ? 1 : -1);
      MV.bench(pb[0] + ox * 3.1 * sgn, pb[1] + oz * 3.1 * sgn, Math.atan2(ox * sgn, oz * sgn) + Math.PI / 2);
    }
    for (var l = 0; l < 8; l++) {
      var il = Math.round((l + 0.5) * loop.length / 8) % loop.length;
      var pl = loop[il];
      MV.lamp(pl[0] + (pl[0] > 131 ? 3.6 : -3.6), pl[1] + 1.0, 2.6);
    }

    // ---- 나무 20종 — v4.2.1: 산림욕장 안(빽빽한 숲)만이 아니라 **그 바깥 녹지 띠까지** 넓게
    //  퍼뜨린다. 사용자 요청: "나무를 표시한 곳 정도까지 넓게 분포하게, 지금 너무 좁은 곳에 많이 있어".
    //  길·트랙·물 위는 비우고, 안쪽은 숲답게 촘촘히·바깥은 성기게 심어 자연스러운 숲 가장자리를 만든다.
    var seed = 20261215;
    function rnd() { seed = (seed * 16807) % 2147483647; return seed / 2147483647; }
    // 길 — 넓힌 숲에서도 테두리 길·마을 길 위에는 심지 않는다.
    var parkEdge = MV.roundedRectPoints(P.x0, P.x1, P.z0, P.z1, 12, 2.4);
    parkEdge.push(parkEdge[0]);
    var roads = [
      parkEdge,
      [[95, 6], [104, 40], [116, 84], [136, 132]],              // 마을 남쪽 길(숲을 비스듬히 지난다)
      [[80, 13.5], [86, 22], [92, 30], [96, 38], [97.5, 44]]     // 마을 ↔ 산림욕장 길
    ];
    var trails = [loop.concat([loop[0]])].concat([entry, toDeck, toShelter], spurs, roads);
    function clearOfTrails(x, z, m) {
      for (var t = 0; t < trails.length; t++) if (dist2poly(x, z, trails[t]) < m) return false;
      return true;
    }
    var placed = [];
    function free(x, z, m) {
      for (var i2 = 0; i2 < placed.length; i2++) {
        if (Math.hypot(placed[i2][0] - x, placed[i2][1] - z) < m) return false;
      }
      return true;
    }
    // 시설 자리(데크·쉼터·안내판) 비우기
    [[137, 84, 7], [124, 21.5, 6], [98.5, 41, 4], [115, 57, 3], [131, 76, 3]].forEach(function (f) { placed.push([f[0], f[1], f[2]]); });

    var SPEC_COUNT = 20;
    // 넓힌 숲 구역 — 동쪽 둘레 길 바깥부터 대지 동쪽 끝까지, 북쪽 놀이공원 옆에서 남쪽 강가까지.
    var ZONE = { x0: 89, x1: 174, z0: -54, z1: 126 };

    /** 한 점을 뽑아 조건에 맞으면 심는다. pt() 가 null 을 돌려주면 그 시도는 건너뛴다. */
    function plant(count, pt, gap, clear) {
      var made = 0;
      for (var ti = 0; ti < count; ti++) {
        var sp = ti % SPEC_COUNT;
        var ok = false, x = 0, z = 0;
        for (var tryN = 0; tryN < 140 && !ok; tryN++) {
          var q = pt();
          if (!q) continue;
          x = q[0]; z = q[1];
          ok = !MV.inWater(x, z, 1.8) && clearOfTrails(x, z, clear) && free(x, z, gap);
        }
        if (!ok) continue;
        placed.push([x, z, gap]);
        MV.treeSp(MV.root, x, z, 0.85 + rnd() * 0.55, sp);
        made++;
      }
      return made;
    }

    // 1) 산림욕장 안 — 숲다운 밀도
    plant(150, function () {
      return [P.x0 + 5 + rnd() * (P.x1 - P.x0 - 10), P.z0 + 5 + rnd() * (P.z1 - P.z0 - 10)];
    }, 2.5, 3.2);
    // 2) 바깥 녹지 띠 — 산림욕장 밖으로 넓게(가장자리로 갈수록 성기게)
    plant(320, function () {
      var x = ZONE.x0 + rnd() * (ZONE.x1 - ZONE.x0);
      var z = ZONE.z0 + rnd() * (ZONE.z1 - ZONE.z0);
      // 산림욕장 안은 1)이 이미 채웠다 — 바깥 띠만 심는다.
      if (x > P.x0 + 2 && x < P.x1 - 2 && z > P.z0 + 2 && z < P.z1 - 2) return null;
      return [x, z];
    }, 3.1, 3.2);

    // ---- 꽃 5종 — 입구 화단 · 데크 옆 · 쉼터 옆 + 넓힌 숲 가장자리(v4.2.1)
    var beds = [
      [101.5, 47.5, 0, 0.9], [104.5, 45.0, 1, 0.85], [107.5, 56.5, 2, 0.95],
      [110.0, 48.0, 3, 1.0], [113.0, 45.5, 4, 0.9],
      [133.0, 80.0, 0, 0.85], [141.0, 79.5, 2, 0.9],
      [121.5, 26.5, 1, 0.85], [127.5, 26.0, 3, 0.9],
      // 넓힌 숲 띠 — 길에서 4m 이상 떨어진 빈 잔디에 드문드문
      [97.0, 6.0, 2, 0.95], [99.0, 74.0, 4, 0.9], [118.0, 96.0, 0, 1.0],
      [150.0, 100.0, 1, 0.9], [160.0, 62.0, 3, 0.95], [163.0, 22.0, 2, 0.9],
      [152.0, -20.0, 4, 0.95], [128.0, -36.0, 1, 0.9], [101.0, 112.0, 3, 0.9]
    ].filter(function (b) { return !MV.inWater(b[0], b[1], 2.0) && clearOfTrails(b[0], b[1], 2.6); });
    beds.forEach(function (b, k) {
      MV.flowerSp(MV.root, b[0], b[1], b[2], b[2] === 2 ? 22 : 13, { r: b[3] * 1.5, seed: 7 + k * 13 });
    });
    // 꽃밭 테두리 돌
    beds.forEach(function (b) {
      for (var k2 = 0; k2 < 10; k2++) {
        var a2 = k2 / 10 * Math.PI * 2;
        MV.sph(MV.root, 0.17, null, b[0] + Math.cos(a2) * b[3] * 1.6, 0.08, b[1] + Math.sin(a2) * b[3] * 1.6,
          { sy: 0.6, material: MV.mat(0xd8d2c4, { flat: true, rough: 0.95 }), wseg: 5, hseg: 4 });
      }
    });

    // ---- 마을에도 새 나무를 — 대지 동쪽 둘레 길 바깥 가로수 (20종 중 네 가지)
    //  v4.2.1 — 마지막 한 그루가 산림욕장 진입로(80,13.5)→(97.5,44) 위에 서 있어 길을 가렸다.
    //  길에서 4m 비켜 세운다(사용자 지적: 길·다리 위 나무).
    [[86, -18, 6, 1.05], [86, -4, 16, 1.0], [86, 10, 3, 1.1], [84.5, 26, 13, 1.15]].forEach(function (t) {
      MV.treeSp(MV.root, t[0], t[1], t[3], t[2]);
    });

    // ---- 산림욕장 ↔ 마을 길 (동쪽 둘레 길에서 입구로)
    MV.ribbon(MV.root, [[80, 13.5], [86, 22], [92, 30], [96, 38], [97.5, 44]], 1.7, 0.018, 0xe0c795, { rough: 0.97 });
  };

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
    // 마을 북쪽 길목 → 놀이공원 정문
    MV.ribbon(MV.root, [[3.0, -20.4], [2.6, -24.2], [2.0, -28.6], [2.0, -30.6]], 2.3, 0.019, 0xe0c795, { rough: 0.97 });
    // 마을 광장 → 상가 북끝
    MV.ribbon(MV.root, [[54.0, -22.4], [58.0, -20.4], [62.0, -18.2], [65.4, -16.4], [66.3, -15.2]], 1.5, 0.019, 0xe0c795, { rough: 0.97 });
    // 은행 → 상가 보도 남끝
    MV.ribbon(MV.root, [[69.6, 16.9], [68.2, 16.6], [66.3, 15.2]], 1.4, 0.019, 0xe0c795, { rough: 0.97 });
    // 둘레 길 → 협동조합 공장 (북서쪽)
    MV.ribbon(MV.root, [[-74, -23.6], [-74, -32], [-74, -41.0]], 2.0, 0.019, 0xe0c795, { rough: 0.97 });
    // 상가 보도 → 은행 입구
    MV.ribbon(MV.root, [[66.3, 15.2], [68.2, 16.6], [69.6, 16.9]], 1.5, 0.019, 0xe0c795, { rough: 0.97 });
    // 차고·수리소 ↔ 타원 트랙
    MV.ribbon(MV.root, [[-44.2, 0], [-51.0, 0], [-56.0, 2.6], [-58.2, 5.2]], 1.6, 0.019, 0xe0c795, { rough: 0.97 });
    MV.ribbon(MV.root, [[-52.4, -14.5], [-52.4, 0], [-52.4, 14.0]], 1.5, 0.019, 0xe0c795, { rough: 0.97 });
    // 차고 → 서킷 피트 레인 (피트 로드)
    MV.ribbon(MV.root, [[-47.6, 13.2], [-47.6, 26], [-47.6, 35], [-47.6, 39.2]], 1.95, 0.019, 0xe0c795, { rough: 0.97 });
    MV.textPlane(MV.root, ['→ 피트 레인'], 3.2, -52.4, 2.3, 30.0, { px: 100, color: '#fffaf0', pad: 0.24, bg: 'rgba(70,78,88,0.9)', ry: -Math.PI / 2 });
    // 대지 둘레 길
    MV.ribbon(MV.root, MV.roundedRectPoints(-86, 80, -24, 28.5, 9, 3), 1.5, 0.016, 0xdfcba2, { closed: true, rough: 0.98 });

    // ---- 자동차 서킷 위 차 세 대 — v4.2.0 에서 **모두 없앴다**.
    //  트랙 위에 세워 둔 더미 차가 주행을 막고 아스팔트를 가려 사용자가 사진으로 지적했다.
    //  차고 앞·마을 주차장 차량(makeCar)은 그대로 둔다.
    MV.buildForestPark();
  };
})();
