/* solar.js : 태양광 발전 단지 · 협동조합 배전실 · 전력 공급선(전봇대·전선) · 안내 표지 */
(function () {
  'use strict';
  var T = window.THREE;
  var MV = window.MV;

  var FIELD = { x0: -110, x1: -88, z0: -32, z1: 32, cx: -99 };
  var SUB = { cx: -96, cz: -30.2, w: 9.0, d: 4.6, h: 3.2 };
  var ROWS = [-23.5, -18.9, -14.3, -9.7, -5.1, 3.0, 7.6, 12.2, 16.8, 21.4, 26.0];
  var POLE_Z = -27.5;
  // 배전실 → 협동조합 공장(바로 북쪽)으로 짧게 내려가는 전력 공급선 3기
  var TIE_A = [-96.0, -30.4];                    // 배전실 남동 모서리
  var TIE_B = [-82.6, -41.2];                    // 공장 수전실
  var TIE_DIR = [TIE_B[0] - TIE_A[0], TIE_B[1] - TIE_A[1]];
  var POLE_POS = [0.35, 0.65].map(function (t) {
    return [TIE_A[0] + TIE_DIR[0] * t, TIE_A[1] + TIE_DIR[1] * t];
  });
  var TIE_LEN = Math.hypot(TIE_DIR[0], TIE_DIR[1]);
  var PERP = [-TIE_DIR[1] / TIE_LEN, TIE_DIR[0] / TIE_LEN];
  var POLE_ANG = Math.atan2(-PERP[1], PERP[0]);

  // ---------------------------------------------------------------- 패널 텍스처
  function panelTexture() {
    var c = document.createElement('canvas');
    c.width = 1024; c.height = 160;
    var g = c.getContext('2d');
    g.fillStyle = '#c9d3dd'; g.fillRect(0, 0, 1024, 160);
    var cols = 14, rowsN = 2, gap = 5;
    var cw = (1024 - gap * (cols + 1)) / cols;
    var ch = (160 - gap * (rowsN + 1)) / rowsN;
    for (var r = 0; r < rowsN; r++) {
      for (var i = 0; i < cols; i++) {
        var x = gap + i * (cw + gap), y = gap + r * (ch + gap);
        var grad = g.createLinearGradient(x, y, x + cw, y + ch);
        grad.addColorStop(0, '#25406e');
        grad.addColorStop(0.55, '#1c3358');
        grad.addColorStop(1, '#2b4c7d');
        g.fillStyle = grad;
        g.fillRect(x, y, cw, ch);
        // 셀 눈금
        g.strokeStyle = 'rgba(150,180,215,0.28)';
        g.lineWidth = 1;
        for (var k = 1; k < 3; k++) {
          g.beginPath(); g.moveTo(x + cw * k / 3, y); g.lineTo(x + cw * k / 3, y + ch); g.stroke();
        }
        g.beginPath(); g.moveTo(x, y + ch / 2); g.lineTo(x + cw, y + ch / 2); g.stroke();
      }
    }
    var tex = new T.CanvasTexture(c);
    tex.anisotropy = 4;
    if (T.SRGBColorSpace) tex.colorSpace = T.SRGBColorSpace;
    return tex;
  }

  // ---------------------------------------------------------------- 태양광 패널 줄
  function panelRows() {
    var tex = panelTexture();
    var glassMat = new T.MeshStandardMaterial({
      map: tex, color: 0xffffff, roughness: 0.55, metalness: 0.12, side: T.DoubleSide
    });
    var frameMat = MV.mat(0xb8c0c8, { metal: 0.7, rough: 0.42 });
    var legMat = MV.mat(0x9aa3ac, { metal: 0.6, rough: 0.5 });
    var halfLen = 9.4;
    var tilt = 0.52;                 // 30도
    var slope = 1.7;
    ROWS.forEach(function (z, ri) {
      var g = MV.group(MV.root, FIELD.cx, 0, z, 0);
      // 패널 판 (남쪽 +z를 봄)
      var panel = new T.Mesh(new T.PlaneGeometry(halfLen * 2, slope), glassMat);
      panel.rotation.x = -Math.PI / 2 + tilt;
      panel.position.set(0, 1.16, 0.02);
      panel.castShadow = true;
      panel.receiveShadow = true;
      g.add(panel);
      // 뒤판(프레임)
      var back = MV.box(g, halfLen * 2 + 0.14, 0.07, slope + 0.08, null, 0, 1.075, 0.02,
        { material: frameMat, rx: tilt, shadow: false });
      // 받침 기둥
      [-halfLen + 0.7, -halfLen * 0.34, halfLen * 0.34, halfLen - 0.7].forEach(function (x) {
        MV.box(g, 0.1, 1.35, 0.1, null, x, 0.68, 0.02, { material: legMat, shadow: true });
        MV.box(g, 0.5, 0.08, 0.5, null, x, 0.04, 0.02, { material: MV.mat(0xcfc6b4, { rough: 0.95 }), shadow: false });
      });
      // 좌우 끝 프레임 기둥
      [-halfLen, halfLen].forEach(function (x) {
        MV.box(g, 0.08, 0.5, 0.08, null, x, 1.55, -0.5, { material: frameMat, shadow: false });
      });
    });
  }

  // ---------------------------------------------------------------- 배전실 (협동조합)
  function substation() {
    var g = MV.group(MV.root, SUB.cx, 0, SUB.cz, 0);
    var wall = MV.mat(0xe2e9e6, { rough: 0.85 });
    MV.box(g, SUB.w, SUB.h, SUB.d, null, 0, SUB.h / 2, 0, { material: wall });
    MV.box(g, SUB.w + 0.5, 0.3, SUB.d + 0.5, null, 0, SUB.h + 0.1, 0, { material: MV.mat(0x5d7a7e, { rough: 0.7 }) });
    // 남쪽 정면 — 철문 · 창
    MV.box(g, 2.4, 2.3, 0.12, null, 0, 1.15, SUB.d / 2 + 0.02, { material: MV.mat(0x7c8a8e, { metal: 0.5, rough: 0.45 }) });
    for (var k = 0; k < 6; k++) MV.box(g, 2.2, 0.05, 0.03, null, 0, 0.35 + k * 0.32, SUB.d / 2 + 0.09, { material: MV.mat(0xaab6b8, { rough: 0.5 }), shadow: false });
    [-3.0, 3.0].forEach(function (x) {
      MV.box(g, 1.2, 0.7, 0.08, null, x, 2.2, SUB.d / 2 + 0.05, { material: MV.mat(0x9fd4e0, { metal: 0.5, rough: 0.15 }) });
    });
    // 간판
    MV.textPlane(g, [{ text: '협동조합 배전실', color: '#f4fffb' }, { text: '태양광 전력을 받아 마을로 보냅니다', size: 0.46, color: '#cfe8e2', weight: 600 }],
      6.6, 0, SUB.h - 0.72, SUB.d / 2 + 0.12, { px: 200, pad: 0.22, bg: 'rgba(40,74,70,0.95)' });
    // 지붕 환기
    MV.cyl(g, 0.34, 0.34, 0.5, 0xa9b6b8, -2.6, SUB.h + 0.4, 0, { seg: 10 });
    MV.cyl(g, 0.34, 0.34, 0.5, 0xa9b6b8, 2.6, SUB.h + 0.4, 0, { seg: 10 });
    // 피뢰침
    MV.cyl(g, 0.05, 0.07, 1.4, 0x8f9c9e, 3.8, SUB.h + 0.8, -1.4, { seg: 6 });

    // ---- 변압기 야드 (앞마당)
    var yard = MV.group(MV.root, SUB.cx, 0, SUB.cz + 3.9, 0);
    MV.ribbon(MV.root, MV.roundedRectPoints(SUB.cx - 6, SUB.cx + 6, SUB.cz + 2.9, SUB.cz + 5.2, 0.8, 1),
      0.0, 0.0, 0, { closed: false, material: MV.mat(0xcfc6b2, { rough: 0.95 }) });
    // 변압기 2기
    [-2.4, 1.4].forEach(function (x) {
      MV.box(yard, 1.5, 1.5, 1.1, null, x, 0.75, 0, { material: MV.mat(0x8d9aa0, { metal: 0.45, rough: 0.5 }) });
      MV.box(yard, 1.6, 0.14, 1.2, null, x, 1.55, 0, { material: MV.mat(0x6c7a80, { rough: 0.6 }) });
      for (var i = 0; i < 4; i++) {
        MV.cyl(yard, 0.07, 0.07, 0.42, 0xf2f4f2, x - 0.55 + i * 0.37, 1.82, 0, { seg: 6, rough: 0.5 });
      }
      for (var r = 0; r < 7; r++) {
        MV.box(yard, 1.55, 0.03, 0.06, null, x, 0.4 + r * 0.13, 0.56, { material: MV.mat(0xa9b4b8, { rough: 0.7 }), shadow: false });
      }
    });
    // 철제 울타리 · 케이블 트레이
    for (var i = 0; i < 6; i++) {
      MV.cyl(yard, 0.05, 0.06, 1.5, 0x93a0a4, -6 + i * 2.4, 0.75, 1.6, { seg: 5 });
    }
    MV.box(yard, 12.0, 0.06, 0.06, null, 0, 1.35, 1.6, { material: MV.mat(0x93a0a4, { rough: 0.6 }), shadow: false });
    MV.box(yard, 12.0, 0.06, 0.06, null, 0, 0.75, 1.6, { material: MV.mat(0x93a0a4, { rough: 0.6 }), shadow: false });
    // 케이블 덕트 (배전실 → 패널 단지)
    for (var d2 = 0; d2 < 8; d2++) {
      MV.box(MV.root, 0.55, 0.22, 1.2, null, -101.6 + (d2 % 2) * 0.0, 0.11, -27.4 + d2 * 1.0,
        { material: MV.mat(0x9a9a94, { rough: 0.85 }), shadow: false });
    }
    return g;
  }

  // ---------------------------------------------------------------- 전봇대 · 전선
  function pole(x, z, angle) {
    var g = MV.group(MV.root, x, 0, z, angle || 0);
    var concrete = MV.mat(0xcfd3d4, { rough: 0.9 });
    MV.cyl(g, 0.17, 0.25, 9.0, null, 0, 4.5, 0, { material: concrete, seg: 8 });
    // 가로대 2단
    MV.box(g, 2.1, 0.12, 0.14, null, 0, 8.35, 0, { material: MV.mat(0x8d949a, { metal: 0.5, rough: 0.6 }) });
    MV.box(g, 1.5, 0.1, 0.12, null, 0, 7.55, 0, { material: MV.mat(0x8d949a, { metal: 0.5, rough: 0.6 }) });
    // 애자
    [-0.9, 0.9].forEach(function (dx) {
      MV.cyl(g, 0.09, 0.09, 0.2, 0xf6f8f6, dx, 8.52, 0, { seg: 7, rough: 0.5 });
      MV.cyl(g, 0.11, 0.11, 0.05, 0xdfe6e4, dx, 8.62, 0, { seg: 7, rough: 0.5 });
    });
    MV.cyl(g, 0.09, 0.09, 0.2, 0xf6f8f6, 0, 7.72, 0, { seg: 7, rough: 0.5 });
    // 완철 · 발판
    MV.box(g, 0.1, 0.06, 0.5, null, 0, 6.4, 0.3, { material: MV.mat(0x8d949a, { metal: 0.5, rough: 0.6 }), shadow: false });
    // 위험 표시
    MV.textPlane(g, ['고압'], 0.55, 0.21, 3.1, 0.02, { px: 80, color: '#1f2a2c', pad: 0.24, bg: 'rgba(250,214,72,0.95)', ry: Math.PI / 2 });
    return g;
  }

  function wires() {
    var mat = MV.mat(0x3d4448, { metal: 0.3, rough: 0.6 });
    function span(a, b, sag, r) {
      var pts = [];
      for (var i = 0; i <= 10; i++) {
        var t = i / 10;
        var s = Math.sin(Math.PI * t);
        pts.push(new T.Vector3(
          a.x + (b.x - a.x) * t,
          a.y + (b.y - a.y) * t - sag * s,
          a.z + (b.z - a.z) * t
        ));
      }
      var curve = new T.CatmullRomCurve3(pts);
      var geo = new T.TubeGeometry(curve, 10, r || 0.06, 4, false);
      var m = new T.Mesh(geo, mat);
      m.castShadow = false;
      MV.root.add(m);
      return m;
    }
    function top(i, off, y) {
      return new T.Vector3(POLE_POS[i][0] + PERP[0] * off, y, POLE_POS[i][1] + PERP[1] * off);
    }
    // 배전실 → 첫 전봇대
    span(new T.Vector3(-95.5, 3.7, -32.2), top(0, 0.9, 8.62), 0.26, 0.085);
    span(new T.Vector3(-96.3, 3.7, -32.2), top(0, -0.9, 8.62), 0.28, 0.085);
    span(new T.Vector3(-95.9, 3.2, -31.9), top(0, 0, 7.72), 0.24, 0.08);
    // 전봇대 사이 (굵은 3가닥)
    for (var i = 0; i < POLE_POS.length - 1; i++) {
      span(top(i, -0.9, 8.62), top(i + 1, -0.9, 8.62), 0.34, 0.085);
      span(top(i, 0.9, 8.62), top(i + 1, 0.9, 8.62), 0.36, 0.085);
      span(top(i, 0, 7.72), top(i + 1, 0, 7.72), 0.30, 0.08);
    }
    // 마지막 전봇대 → 공장 수전실
    var last = POLE_POS.length - 1;
    span(top(last, -0.9, 8.62), new T.Vector3(TIE_B[0] - 0.5, 2.9, TIE_B[1] + 0.1), 0.28, 0.085);
    span(top(last, 0.9, 8.62), new T.Vector3(TIE_B[0] + 0.5, 2.9, TIE_B[1] + 0.1), 0.30, 0.085);
    span(top(last, 0, 7.72), new T.Vector3(TIE_B[0], 2.5, TIE_B[1] + 0.6), 0.24, 0.08);
  }

  // ---------------------------------------------------------------- 안내 표지
  function signs() {
    // 1) 단지 정문 간판 (동쪽을 봄)
    (function mainSign() {
      var g = MV.group(MV.root, -87.4, 0, 10.0, 0);
      [-1.9, 1.9].forEach(function (x) {
        MV.cyl(g, 0.11, 0.13, 3.4, 0x8a6642, x, 1.7, 0, { seg: 8, rough: 0.9 });
      });
      MV.box(g, 4.6, 2.5, 0.16, null, 0, 2.6, 0, { material: MV.mat(0xfdf6e4, { rough: 0.85 }) });
      MV.box(g, 4.9, 0.16, 0.3, null, 0, 3.9, 0, { material: MV.mat(0x3f7a6d, { rough: 0.7 }) });
      MV.textPlane(g, [
        { text: '태양광 발전 단지', size: 1.0, color: '#28423c' },
        { text: '해가 뜨면 전기가 되고, 전기는 협동조합으로', size: 0.44, color: '#4a5f58', weight: 600 }
      ], 4.2, 0, 2.62, 0.1, { px: 210, pad: 0.24, ry: 0, bg: null });
      // 해 그림
      MV.cyl(g, 0.36, 0.36, 0.06, 0xffd166, -1.72, 3.38, 0.12, { seg: 20, rx: Math.PI / 2, material: MV.mat(0xffc93c, { emissive: 0x8a5f00, emissiveIntensity: 0.35, rough: 0.5 }) });
      for (var i = 0; i < 8; i++) {
        var a = i / 8 * Math.PI * 2;
        MV.box(g, 0.3, 0.06, 0.05, null, -1.72 + Math.cos(a) * 0.54, 3.38 + Math.sin(a) * 0.54, 0.12,
          { material: MV.mat(0xffc93c, { rough: 0.5 }), rz: a, shadow: false });
      }
      // 안내 화살표
      MV.textPlane(g, ['전력 공급선 →  협동조합 공장'], 3.4, 0, 1.42, 0.1, { px: 110, color: '#f2fff9', pad: 0.26, bg: 'rgba(63,122,109,0.95)' });
      return g;
    })();

    // 2) 마을 길목 표지 (서쪽 — 태양광 단지 방향)
    (function villageSign() {
      var g = MV.group(MV.root, -19.4, 0, 4.4, 0);
      MV.cyl(g, 0.09, 0.11, 2.6, 0x8a6642, 0, 1.3, 0, { seg: 8, rough: 0.9 });
      MV.box(g, 3.3, 1.0, 0.1, null, 0.2, 2.3, 0, { material: MV.mat(0xf7efdc, { rough: 0.85 }) });
      MV.textPlane(g, ['← 태양광 발전 단지'], 2.9, 0.2, 2.45, 0.07, { px: 110, color: '#28423c', pad: 0.22 });
      MV.textPlane(g, ['협동조합 전력 공급'], 2.6, 0.2, 2.02, 0.07, { px: 100, color: '#4a5f58', pad: 0.2 });
      return g;
    })();

    // 3) 공장 앞 전력 안내판 (북서쪽 협동조합 공장)
    (function factorySign() {
      var g = MV.group(MV.root, -69.0, 0, -39.6, 0);
      MV.cyl(g, 0.07, 0.09, 2.2, 0x7c8a8e, -0.9, 1.1, 0, { seg: 7 });
      MV.cyl(g, 0.07, 0.09, 2.2, 0x7c8a8e, 0.9, 1.1, 0, { seg: 7 });
      MV.box(g, 2.6, 0.9, 0.08, null, 0, 1.85, 0, { material: MV.mat(0xf2f7f4, { rough: 0.85 }) });
      MV.textPlane(g, ['협동조합 전력 공급'], 2.3, 0, 1.9, 0.06, { px: 96, color: '#2b4440', pad: 0.2 });
      MV.textPlane(g, ['태양광 → 배전실 → 공장'], 2.1, 0, 1.52, 0.06, { px: 84, color: '#5d716a', pad: 0.2 });
      return g;
    })();
  }

  // ---------------------------------------------------------------- 단지 땅 · 울타리
  function groundAndFence() {
    // 단지 바닥 (살짝 마른 풀)
    var pts = MV.roundedRectPoints(FIELD.x0 - 1, FIELD.x1 + 1, FIELD.z0 + 1.5, FIELD.z1 - 1.5, 5, 2);
    MV.ribbon(MV.root, pts, 0.0, 0.0, 0, { closed: false, material: MV.mat(0xb9cf90, { rough: 1 }) });
    MV.ribbon(MV.root, pts, 3.0, 0.012, 0xb9cf90, { closed: true, rough: 1 });
    // 가운데 관리 도로
    MV.ribbon(MV.root, [[FIELD.x0 + 0.5, 0.8], [FIELD.x1 - 0.2, 0.8]], 1.5, 0.024, 0xd9c9a4, { rough: 0.96 });
    MV.ribbon(MV.root, [[FIELD.x1 - 0.2, 0.8], [-87.0, 2.2], [-85.0, 5.0]], 1.5, 0.022, 0xd9c9a4, { rough: 0.96 });
    // 울타리
    var fenceCols = MV.mat(0xcfd6cf, { metal: 0.4, rough: 0.6 });
    var per = MV.roundedRectPoints(FIELD.x0 - 0.4, FIELD.x1 + 0.4, FIELD.z0 + 2.2, FIELD.z1 - 2.2, 4.5, 3.2);
    for (var i = 0; i < per.length; i += 1) {
      var p = per[i];
      if (p[0] > FIELD.x1 - 1.2 && Math.abs(p[1] - 1.0) < 5.0) continue;  // 출입구
      MV.cyl(MV.root, 0.055, 0.07, 1.3, null, p[0], 0.65, p[1], { material: fenceCols, seg: 5, rough: 0.7 });
      if (i % 2 === 0 && i + 1 < per.length) {
        var q = per[(i + 1) % per.length];
        var len = Math.hypot(q[0] - p[0], q[1] - p[1]);
        var mx = (p[0] + q[0]) / 2, mz = (p[1] + q[1]) / 2;
        MV.box(MV.root, len * 1.02, 0.05, 0.05, null, mx, 1.05, mz, { material: fenceCols, ry: -Math.atan2(q[1] - p[1], q[0] - p[0]), shadow: false });
        MV.box(MV.root, len * 1.02, 0.05, 0.05, null, mx, 0.6, mz, { material: fenceCols, ry: -Math.atan2(q[1] - p[1], q[0] - p[0]), shadow: false });
      }
    }
    // 인버터 함 2대
    [[-90.6, -2.6], [-90.6, 3.4]].forEach(function (p) {
      var g = MV.group(MV.root, p[0], 0, p[1], Math.PI / 2);
      MV.box(g, 1.5, 1.4, 0.9, null, 0, 0.7, 0, { material: MV.mat(0xdbe3e0, { rough: 0.7 }) });
      MV.box(g, 1.6, 0.1, 1.0, null, 0, 1.45, 0, { material: MV.mat(0x8d9a9c, { rough: 0.6 }) });
      MV.box(g, 0.7, 0.3, 0.06, null, 0, 0.95, 0.47, { material: MV.mat(0x2f3a3c, { rough: 0.4 }) });
      MV.textPlane(g, ['인버터'], 0.9, 0, 0.55, 0.47, { px: 80, color: '#31413f', pad: 0.2 });
    });
  }

  MV.buildSolar = function () {
    groundAndFence();
    panelRows();
    substation();
    POLE_POS.forEach(function (p) { pole(p[0], p[1], POLE_ANG); });
    wires();
    signs();
  };
})();
