/* town.js : 둥근 마을 — 보금자리 집 15채 · 중앙 공원(분수·나무·벤치) · 놀이터 · 작은 소품
 * v3.2 : 클로드판 축척(집 8×7m · 마을 반지름 25.5m)에 맞춘 집·길·소품. 좌표는 모두 설계 단위
 *        (×MV.S = 화면 미터). 도로 가장자리 연석·기와·창틀·차양·우편함·빨래줄까지 쌓는다. */
(function () {
  'use strict';
  var T = window.THREE;
  var MV = window.MV;
  var D2R = Math.PI / 180;
  var polar = function (a, r) { return [Math.sin(a) * r, Math.cos(a) * r]; };

  MV.VILLAGE_R = 17;
  MV.HOUSE_ANGLE = function (i) { return 36 * i * D2R; };
  MV.HOUSE_R = 13.6;

  var OWNER = [0xf4826a, 0x63c9a8, 0x6fa8f0, 0xb491e0, 0xf2c14e,
    0xef8fb4, 0x58c0c9, 0xa8cf5a, 0xf4a259, 0x8f9bde];

  // 따뜻한 팔레트(클로드판처럼 채도 있는 잔디·모래·나무·지붕)
  var PAL = {
    path: 0xf0d9a8, pathEdge: 0xe2c793, curb: 0xdcc9a4,
    stone: 0xd9cbb0, stoneLight: 0xf2e8d2,
    wood: 0xa9774d, woodDark: 0x7f5a38, trim: 0xfaf2e2,
    grass: 0x8cc96e,
    roof: [0xd9614c, 0xb85a44, 0x6f8fb8, 0x6f9a86, 0xc98a4a, 0xa8756a, 0xcf7a5a]
  };

  // ---------------------------------------------------------------- 바닥 길
  function ringPoints(r, n) {
    var out = [];
    for (var i = 0; i < n; i++) out.push(polar(i / n * Math.PI * 2, r));
    return out;
  }

  function buildPaths() {
    // 마을 둘레 산책로 — 폭 2.4m(설계 1.6), 연석 두 줄
    var ring = ringPoints(6.8, 128);
    MV.ribbon(MV.root, ring, 0.86, 0.014, 0xe2c793, { closed: true, rough: 0.98 });
    MV.ribbon(MV.root, ring, 0.78, 0.02, PAL.path, { closed: true, rough: 0.97 });
    MV.curbs(ring.concat([ring[0]]), 0.8, 0.055, PAL.curb, 0.42);

    // 집으로 가는 길 (놀이터 쪽은 비움)
    for (var h = 0; h < 10; h++) {
      var a = (18 + h * 36) * D2R;
      var d = Math.abs(((a - 198 * D2R) % (Math.PI * 2)) - Math.PI);
      if (d < 0.5) continue;
      var p0 = polar(a, 7.4), p1 = polar(a, 8.6), p2 = polar(a, 11.6);
      MV.ribbon(MV.root, [p0, p2], 0.52, 0.018, 0xe2c793, { rough: 0.98 });
      MV.ribbon(MV.root, [p1, p2], 0.44, 0.024, PAL.path, { rough: 0.97 });
      MV.curbs([p0, p2], 0.5, 0.05, PAL.curb, 0.4);
    }
    // 동·서 길목 (마을 → 상가 / 마을 → 트랙)
    var east = [polar(Math.PI / 2, 6.6), polar(Math.PI / 2, 13.5), [18.5, 0], [21.5, 0]];
    var west = [polar(Math.PI * 1.5, 6.6), polar(Math.PI * 1.5, 13.5), [-22.0, 0], [-25.0, 0]];
    [east, west].forEach(function (pts) {
      MV.ribbon(MV.root, pts, 1.36, 0.016, 0xe2c793, { rough: 0.98 });
      MV.ribbon(MV.root, pts, 1.24, 0.022, PAL.path, { rough: 0.97 });
      MV.curbs(pts, 1.3, 0.052, PAL.curb, 0.44);
    });

    // 분수 광장 — 조약돌 테두리 두 겹
    var plaza = new T.Mesh(new T.RingGeometry(1.72, 2.62, 64), MV.mat(0xecd9b6, { rough: 0.94 }));
    plaza.rotation.x = -Math.PI / 2;
    plaza.position.y = 0.024;
    plaza.receiveShadow = true;
    MV.root.add(plaza);
    var pe = new T.Mesh(new T.TorusGeometry(2.62, 0.055, 6, 80), MV.mat(0xd2b78d, { rough: 0.9 }));
    pe.rotation.x = Math.PI / 2; pe.position.y = 0.034;
    MV.root.add(pe);
    var pe2 = new T.Mesh(new T.TorusGeometry(1.74, 0.04, 6, 72), MV.mat(0xc9ac82, { rough: 0.9 }));
    pe2.rotation.x = Math.PI / 2; pe2.position.y = 0.032;
    MV.root.add(pe2);
    // 광장 바닥 돌 타일 결
    var tiles = [];
    for (var t = 0; t < 40; t++) {
      var ta = t / 40 * Math.PI * 2;
      tiles.push({ x: Math.cos(ta) * 2.18, y: 0.028, z: Math.sin(ta) * 2.18, ry: -ta, sx: 1, sy: 1, sz: 1 });
    }
    MV.inst(MV.root, MV.boxGeo(0.36, 0.006, 0.12), MV.mat(0xe4d0aa, { rough: 0.95 }), tiles, { shadow: false });

    // 맨홀 · 옅은 물웅덩이
    MV.manhole(4.4, 3.2);
    MV.manhole(-11.5, -1.6);
    MV.puddle(9.6, -4.4, 0.62);
    MV.puddle(-7.2, 5.4, 0.5);

    // 길 가장자리 자갈·풀포기·작은 꽃 — 인스턴스 두 덩어리
    var gravel = [], tufts = [], daisies = [];
    for (var g = 0; g < 150; g++) {
      var ga = (g * 2.399) % (Math.PI * 2);
      var gr = 2.9 + ((g * 37) % 100) / 100 * 4.2;
      if (gr > 6.0 && gr < 7.3) continue;
      var gx = Math.sin(ga) * gr, gz = Math.cos(ga) * gr;
      if (g % 7 === 0) daisies.push({ x: gx, y: 0.05, z: gz });
      else if (g % 3 === 0) tufts.push({ x: gx, y: 0.05, z: gz, s: 0.7 + (g % 5) * 0.12 });
      else gravel.push({ x: gx, y: 0.02, z: gz, s: 0.5 + (g % 4) * 0.16 });
    }
    MV.inst(MV.root, MV.sphGeo(0.09, 5, 4), MV.mat(0xbfb49c, { flat: true, rough: 1 }), gravel, { shadow: false });
    MV.inst(MV.root, MV.coneGeo(0.11, 0.28, 4), MV.mat(0x6fae5a, { flat: true, rough: 1 }), tufts, { shadow: false });
    MV.inst(MV.root, MV.sphGeo(0.05, 5, 4), MV.mat(0xfff6ea, { rough: 0.9 }), daisies, { shadow: false });
  }

  // ---------------------------------------------------------------- 분수
  MV.fountain = function () {
    var g = MV.group(MV.root, 0, 0, 0);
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

  // ---------------------------------------------------------------- 보금자리 집
  // 클로드판과 같은 크기: 몸체 4.9×4.0m, 처마 1.55m, 용마루 2.75m(화면 ×1.5 = 8×7m · 2.9m)
  MV.makeHouse = function (parent, opt) {
    var owner = new T.Color(opt.color);
    var g = MV.group(parent, opt.x, 0, opt.z, 0);
    if (opt.lookAt) g.lookAt(opt.lookAt[0], 0, opt.lookAt[1]);
    var v = opt.variant === undefined ? (opt.house || 0) : opt.variant;

    var wallCol = owner.clone().lerp(new T.Color(0xfff8ec), 0.72);
    var wall = MV.mat(wallCol, { rough: 0.9 });
    var trim = MV.mat(PAL.trim, { rough: 0.82 });
    var ownerDark = MV.mat(owner.clone().multiplyScalar(0.82), { rough: 0.7 });
    var roofCol = MV.mat(PAL.roof[v % PAL.roof.length], { rough: 0.72 });
    var roofDark = MV.mat(new T.Color(PAL.roof[v % PAL.roof.length]).multiplyScalar(0.94), { rough: 0.7 });
    var doorCol = MV.mat(owner.clone().multiplyScalar(0.62).lerp(new T.Color(0x8a5a3a), 0.35), { rough: 0.62 });
    var glass = MV.mat(0x9ed3e2, { metal: 0.5, rough: 0.08, emissive: 0x2b4650, emissiveIntensity: 0.25 });

    // ---- 기단 · 벽 · 벽기둥
    MV.rbox(g, 5.36, 0.16, 4.62, 0.03, null, 0, 0.08, 0, { material: MV.mat(PAL.stone, { rough: 0.93 }) });
    MV.rbox(g, 4.9, 1.5, 4.0, 0.03, null, 0, 0.9, 0, { material: wall });
    MV.box(g, 5.0, 0.16, 4.06, null, 0, 0.22, 0, { material: MV.mat(PAL.stone, { rough: 0.92 }) });
    [[-2.36, -1.94], [2.36, -1.94], [-2.36, 1.94], [2.36, 1.94]].forEach(function (c) {
      MV.box(g, 0.2, 1.56, 0.2, null, c[0], 0.9, c[1], { material: trim });
      MV.box(g, 0.24, 0.1, 0.24, null, c[0], 0.3, c[1], { material: MV.mat(PAL.stone, { rough: 0.9 }) });
    });
    // 벽 하단 띠 · 벽 상단 몰딩
    MV.box(g, 4.98, 0.1, 4.06, null, 0, 1.62, 0, { material: trim });

    // ---- 박공 지붕 (용마루는 x 방향)
    var eavesY = 1.7, ridgeY = 2.72, halfD = 2.16, pitch = Math.atan2(ridgeY - eavesY, halfD);
    var slopeLen = Math.hypot(halfD, ridgeY - eavesY);
    [-1, 1].forEach(function (s) {
      MV.rbox(g, 5.3, 0.1, slopeLen + 0.14, 0.02, null, 0, (eavesY + ridgeY) / 2 + 0.02, s * halfD / 2,
        { material: roofCol, rx: s * pitch });
      // 처마 널 (얇은 밝은 판)
      MV.box(g, 5.36, 0.06, 0.2, null, 0, eavesY - 0.02, s * (halfD + 0.02), { material: trim });
      // 기와 줄 — 경사면을 따라 인스턴스
      var tiles = [];
      for (var r = 0; r < 7; r++) {
        for (var c = 0; c < 17; c++) {
          var u = (r + 0.5) / 7;
          var zz = s * halfD * (1 - u);
          var yy = eavesY + (ridgeY - eavesY) * u + 0.062;
          tiles.push({ x: -2.48 + c * 0.31, y: yy, z: zz, rx: s * pitch, sx: 1, sy: 1, sz: 1 });
        }
      }
      MV.inst(g, MV.boxGeo(0.3, 0.035, 0.36), roofDark, tiles, { shadow: false });
    });
    MV.box(g, 5.44, 0.14, 0.22, null, 0, ridgeY + 0.04, 0, { material: roofDark });
    MV.cyl(g, 0.06, 0.06, 5.4, null, 0, ridgeY + 0.13, 0, { material: mm(0xc9a24a), seg: 6, rz: Math.PI / 2 });
    // 박공 벽 (삼각형)
    [-1, 1].forEach(function (s) {
      var sh = new T.Shape();
      sh.moveTo(-halfD, 0); sh.lineTo(halfD, 0); sh.lineTo(0, ridgeY - eavesY); sh.lineTo(-halfD, 0);
      var geo = new T.ExtrudeGeometry(sh, { depth: 0.1, bevelEnabled: false });
      var m = new T.Mesh(geo, MV.mat(wallCol.clone().multiplyScalar(0.97), { rough: 0.9 }));
      m.rotation.y = Math.PI / 2;
      m.position.set(s * 2.42 - (s > 0 ? 0.1 : 0), eavesY, 0);
      m.castShadow = true; m.receiveShadow = true;
      g.add(m);
    });
    function mm(c) { return MV.mat(c, { metal: 0.5, rough: 0.45 }); }

    // ---- 굴뚝 (2/5 집)
    if (v % 5 === 1 || v % 5 === 3) {
      MV.cyl(g, 0.24, 0.28, 1.35, null, -1.55, 2.62, -0.9, { material: MV.mat(0xb9775c, { rough: 0.9 }), seg: 10 });
      MV.box(g, 0.62, 0.1, 0.62, null, -1.55, 3.32, -0.9, { material: MV.mat(0xd8c8b0, { rough: 0.85 }) });
      MV.box(g, 0.5, 0.09, 0.5, null, -1.55, 3.24, -0.9, { material: MV.mat(0x8f6b52, { rough: 0.9 }) });
      for (var sm = 0; sm < 3; sm++) {
        MV.sph(g, 0.1 + sm * 0.03, null, -1.55 + sm * 0.05, 3.5 + sm * 0.16, -0.9,
          { material: MV.mat(0xe8e4dc, { transparent: true, opacity: 0.5, rough: 1 }), shadow: false, wseg: 6, hseg: 5 });
      }
    }

    // ---- 현관 (앞면 +z)
    var dz = 2.0;
    MV.rbox(g, 1.16, 1.72, 0.12, 0.04, null, 0, 0.92, dz + 0.01, { material: trim });
    MV.rbox(g, 0.94, 1.52, 0.08, 0.03, null, 0, 0.84, dz + 0.05, { material: doorCol });
    // 문 판 4개 + 손잡이
    [[0, 1.28], [0, 0.86], [0, 0.44], [0, 0.12]].forEach(function (p) {
      MV.box(g, 0.74, 0.3, 0.03, null, p[0], p[1], dz + 0.1, { material: MV.mat(doorCol.color.clone().multiplyScalar(0.93), { rough: 0.62 }), shadow: false });
    });
    MV.sph(g, 0.045, null, 0.32, 0.8, dz + 0.14, { material: mm(0xd8b062), wseg: 8, hseg: 6 });
    // 채광창(문 위 작은 유리)
    MV.box(g, 0.34, 0.22, 0.05, null, 0, 1.68, dz + 0.06, { material: glass, shadow: false });
    // 문 위 차양 · 현관등
    MV.rbox(g, 1.5, 0.08, 0.66, 0.02, null, 0, 1.98, dz + 0.26, { material: MV.mat(ownerDark.color.clone().multiplyScalar(0.9), { rough: 0.7 }), rx: -0.18 });
    [-0.62, 0.62].forEach(function (x) {
      MV.box(g, 0.06, 0.2, 0.06, null, x, 1.86, dz + 0.5, { material: MV.mat(0x6b5a49, { metal: 0.5, rough: 0.5 }) });
    });
    MV.box(g, 0.1, 0.09, 0.14, null, 0.78, 1.62, dz + 0.12, { material: MV.mat(0xfff4d5, { emissive: 0xffca6e, emissiveIntensity: 1.4, rough: 0.35 }) });
    // 문턱 · 계단 · 발매트
    MV.box(g, 1.24, 0.07, 0.28, null, 0, 0.16, dz + 0.16, { material: MV.mat(PAL.stoneLight, { rough: 0.9 }) });
    MV.rbox(g, 1.5, 0.13, 0.62, 0.03, null, 0, 0.1, dz + 0.52, { material: MV.mat(0xe6d6b4, { rough: 0.92 }) });
    MV.box(g, 1.0, 0.02, 0.4, null, 0, 0.175, dz + 0.5, { material: MV.mat(0xc4744e, { rough: 0.95 }), shadow: false });

    // ---- 창문 (앞 2 · 옆 2)
    function windowAt(x, y, z, w, h, ry, sill) {
      var wg = MV.group(g, x, y, z, ry || 0);
      MV.rbox(wg, w + 0.2, h + 0.2, 0.09, 0.02, null, 0, 0, 0, { material: trim });
      MV.box(wg, w, h, 0.04, null, 0, 0, 0.05, { material: glass, shadow: false });
      MV.box(wg, 0.045, h, 0.06, null, 0, 0, 0.07, { material: trim, shadow: false });
      MV.box(wg, w, 0.045, 0.06, null, 0, 0, 0.07, { material: trim, shadow: false });
      if (sill) {
        MV.box(wg, w + 0.32, 0.08, 0.2, null, 0, -h / 2 - 0.1, 0.06, { material: MV.mat(PAL.stoneLight, { rough: 0.85 }) });
        // 창가 화분
        MV.rbox(wg, w + 0.1, 0.16, 0.16, 0.03, null, 0, -h / 2 - 0.22, 0.12, { material: MV.mat(0xb06a48, { rough: 0.9 }) });
        var fl = [];
        for (var i2 = 0; i2 < 5; i2++) fl.push({ x: -w / 2 + 0.09 + i2 * (w - 0.18) / 4, y: -h / 2 - 0.12, z: 0.13, s: 0.9 });
        MV.inst(wg, MV.sphGeo(0.055, 6, 5), MV.mat([0xff9db5, 0xffd166, 0xfff3e2, 0xc79bf0][v % 4], { rough: 0.85 }), fl, { shadow: false });
      }
      return wg;
    }
    [-1.32, 1.32].forEach(function (x, k) { windowAt(x, 1.06, 2.0, 1.02, 0.86, 0, k === 0); });
    windowAt(2.45, 1.04, -0.35, 0.86, 0.72, Math.PI / 2, false);
    windowAt(-2.45, 1.04, 0.55, 0.8, 0.68, -Math.PI / 2, true);
    // 뒤·옆면 — 빈 벽으로 보이지 않게 작은 창·환기구·홈통
    windowAt(0.9, 1.02, -2.0, 0.62, 0.5, Math.PI, false);
    MV.box(g, 0.5, 0.34, 0.06, null, -1.3, 0.5, -2.03, { material: MV.mat(0x6f7a84, { metal: 0.3, rough: 0.6 }), shadow: false });
    [-2.24, 2.24].forEach(function (x) {
      MV.cyl(g, 0.05, 0.05, 1.55, null, x, 0.82, -1.98, { material: MV.mat(0xb9b3a4, { metal: 0.4, rough: 0.7 }), seg: 6, shadow: false });
      MV.box(g, 0.12, 0.06, 0.1, null, x, 1.6, -1.98, { material: MV.mat(0x8f9a9c, { metal: 0.4, rough: 0.6 }), shadow: false });
    });
    MV.box(g, 5.0, 0.07, 0.1, null, 0, 1.62, -1.99, { material: MV.mat(0xd8d2c4, { metal: 0.3, rough: 0.7 }), shadow: false });

    // ---- 우편함 · 집 표찰
    MV.cyl(g, 0.035, 0.045, 0.78, null, 1.62, 0.39, 2.72, { material: MV.mat(0x7f5a38, { rough: 0.9 }), seg: 6 });
    MV.rbox(g, 0.3, 0.22, 0.2, 0.03, null, 1.62, 0.82, 2.72, { material: MV.mat(opt.color, { rough: 0.6 }) });
    MV.box(g, 0.32, 0.03, 0.22, null, 1.62, 0.94, 2.72, { material: MV.mat(0xfff4dc, { rough: 0.6 }) });
    MV.box(g, 0.02, 0.14, 0.03, null, 1.78, 1.0, 2.72, { material: MV.mat(0xe05a4a, { rough: 0.6 }), shadow: false });
    MV.rbox(g, 0.44, 0.18, 0.03, 0.01, null, 0, 1.36, dz + 0.12, { material: MV.mat(0xfff8ec, { rough: 0.6 }) });
    MV.textPlane(g, [(v + 1) + '호'], 0.4, 0, 1.36, dz + 0.145, { px: 120, color: '#5b4a34' });

    // ---- 마당 (앞) — 집마다 다른 조합
    var porch = new T.Mesh(new T.CircleGeometry(1.35, 24), MV.mat(0xe9d8b8, { rough: 0.96 }));
    porch.rotation.x = -Math.PI / 2;
    porch.position.set(0, 0.024, 3.15);
    porch.receiveShadow = true;
    g.add(porch);
    MV.ribbon(g, [[0, 2.62], [0, 3.9], [0, 4.7]], 0.42, 0.027, PAL.path, { rough: 0.97 });

    // 꽃밭 (앞 왼쪽) + 낮은 울타리
    MV.box(g, 1.5, 0.1, 0.7, null, -1.75, 0.05, 2.62, { material: MV.mat(0x8f6b4a, { rough: 0.95 }) });
    MV.flowers(g, -1.75, 2.62, 0.62, 12, [0xff9db5, 0xffd166, 0xfff3e2, 0xc79bf0], v + 2);
    [[-1.75, 2.22], [-1.75, 3.02]].forEach(function (p) {
      MV.box(g, 1.52, 0.09, 0.06, null, p[0], 0.1, p[1], { material: MV.mat(0xd8c8a8, { rough: 0.95 }), shadow: false });
    });

    if (v % 3 === 0) {
      // 마당 울타리
      MV.fence(g, 0, 3.0, 3.6, 1.5, 0xf6ecd8, { ry: 0 });
      MV.box(g, 0.5, 0.7, 0.07, null, 0.9, 0.35, 3.75, { material: MV.mat(0xf6ecd8, { rough: 0.85 }) });
    }
    if (v % 4 === 1) {
      // 빨래줄
      var lx = -2.0;
      [-1.0, 1.0].forEach(function (z) {
        MV.cyl(g, 0.035, 0.045, 0.85, null, lx, 0.42, 2.5 + z * 0.75, { material: MV.mat(0x8a6642, { rough: 0.9 }), seg: 6 });
      });
      MV.box(g, 0.02, 0.02, 1.5, null, lx, 0.84, 2.5, { material: MV.mat(0xe8e2d4, { rough: 0.9 }), shadow: false });
      [0xd9726a, 0x6fa8f0, 0xffd166].forEach(function (c, k) {
        MV.box(g, 0.02, 0.34, 0.3, null, lx, 0.66, 2.06 + k * 0.43, { material: MV.mat(c, { rough: 0.9 }), shadow: false });
      });
    }
    if (v % 4 === 2) {
      // 마당 의자·탁자
      [[-1.9, 3.5, 0.2], [-2.5, 3.0, 1.1]].forEach(function (p) {
        var cg = MV.group(g, p[0], 0, p[1], p[2]);
        MV.box(cg, 0.34, 0.06, 0.34, null, 0, 0.3, 0, { material: MV.mat(0xc08a55, { rough: 0.85 }) });
        MV.box(cg, 0.34, 0.36, 0.05, null, 0, 0.48, -0.16, { material: MV.mat(0xc08a55, { rough: 0.85 }) });
        [[-0.13, -0.13], [0.13, -0.13], [-0.13, 0.13], [0.13, 0.13]].forEach(function (l) {
          MV.box(cg, 0.04, 0.3, 0.04, null, l[0], 0.15, l[1], { material: MV.mat(0x8a6a48, { rough: 0.85 }) });
        });
      });
      MV.cyl(g, 0.34, 0.3, 0.06, null, -2.2, 0.44, 2.9, { material: MV.mat(0xf2e4c8, { rough: 0.85 }), seg: 12 });
      MV.cyl(g, 0.06, 0.06, 0.42, null, -2.2, 0.22, 2.9, { material: MV.mat(0x8a6a48, { rough: 0.85 }), seg: 6 });
    }
    if (v % 4 === 3) {
      // 물동이 · 장작
      MV.cyl(g, 0.36, 0.32, 0.5, 0x7f9ec4, 2.0, 0.25, 2.9, { seg: 14, rough: 0.7 });
      MV.cyl(g, 0.3, 0.3, 0.02, null, 2.0, 0.5, 2.9, { material: MV.mat(0x86c8de, { rough: 0.1, metal: 0.4 }), seg: 14, shadow: false });
      for (var wd = 0; wd < 5; wd++) {
        MV.cyl(g, 0.075, 0.075, 0.72, null, -2.05 + (wd % 2) * 0.16, 0.09 + Math.floor(wd / 2) * 0.15, 3.55,
          { material: MV.mat(0x9a6f45, { rough: 0.95 }), seg: 6, rz: Math.PI / 2 });
      }
    }
    MV.bush(g, 2.15, 3.0, 0.9, 0x6fb85f);
    MV.bush(g, -2.45, 3.2, 0.7, 0x5fae55);

    // ---- 병합: 불투명 조각 수십 개를 색만 구워 몇 개로
    MV.flatten(g);
    return g;
  };

  // ---------------------------------------------------------------- 놀이터 (그대로 + 소품)
  MV.buildPlayground = function () {
    var a = 198 * D2R;
    var c = polar(a, 9.7);
    var g = MV.group(MV.root, c[0], 0, c[1], a + Math.PI);
    g.scale.setScalar(1.15);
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
    buildPaths();
    MV.fountain();

    // 공원 나무 — 둥근·꽃나무 섞어서
    [[2.9, 0.6, 1.1, 'round'], [-2.9, 0.9, 1.15, 'blossom'], [2.2, -2.5, 1.0, 'round'], [-2.2, -2.4, 0.98, 'round'],
      [-1.4, 3.1, 1.05, 'round'], [-0.6, -3.1, 0.95, 'pine'], [2.7, 2.1, 0.95, 'round'], [-2.7, -1.7, 0.92, 'round']].forEach(function (p) {
      MV.tree(p[0], p[1], p[2], { kind: p[3] });
    });
    // 집 사이 나무 + 둘레 나무 (길 따라 리듬 있게)
    for (var i = 0; i < 10; i++) {
      var a = MV.HOUSE_ANGLE(i) + 0.21;
      // 동·서 길목(90°/270°) 근처는 비운다 — 큰 나무가 길을 막지 않게.
      var gateD = Math.min(Math.abs(a - Math.PI / 2), Math.abs(a - Math.PI * 1.5), Math.abs(a - Math.PI / 2 - Math.PI * 2), Math.abs(a + Math.PI * 1.5));
      var p = polar(a, 15.9);
      if (gateD < 0.3) continue;
      MV.tree(p[0], p[1], 1.02, { kind: i % 4 === 0 ? 'pine' : (i % 7 === 3 ? 'blossom' : 'round') });
      var qa = MV.HOUSE_ANGLE(i) - 0.19;
      var qGate = Math.min(Math.abs(qa - Math.PI / 2), Math.abs(qa - Math.PI * 1.5), Math.abs(qa - Math.PI / 2 - Math.PI * 2));
      if (qGate > 0.3) {
        var q = polar(qa, 16.4);
        MV.tree(q[0], q[1], 0.92, { kind: i % 5 === 1 ? 'autumn' : 'round' });
      }
    }
    // 둘레 산책로 바깥 — 큰 나무 띠 (원경이 성기지 않게)
    for (var r2 = 0; r2 < 16; r2++) {
      var ra = r2 / 16 * Math.PI * 2 + 0.2;
      if (Math.abs(((ra - Math.PI / 2) % Math.PI)) < 0.3) continue;   // 동쪽 길목
      if (Math.abs(((ra - Math.PI * 1.5) % Math.PI)) < 0.3) continue; // 서쪽 길목
      var rp = polar(ra, 22.0 + (r2 % 3) * 1.1);
      // 상가 앞 광장(동쪽)에는 나무를 심지 않는다.
      if (rp[0] > 13.0 && Math.abs(rp[1]) < 20.0) continue;
      MV.tree(rp[0], rp[1], 1.15 + (r2 % 3) * 0.08, { kind: r2 % 5 === 0 ? 'pine' : (r2 % 7 === 4 ? 'autumn' : 'round') });
    }
    // 벤치·가로등
    [40, 140, 220, 320].forEach(function (deg) {
      var ad = deg * D2R, r = 4.6;
      MV.bench(Math.sin(ad) * r, Math.cos(ad) * r, ad + Math.PI);
    });
    // 가로등은 집 정면(36°i)마다 — 집으로 가는 길(18°+36°h)을 비켜선다.
    for (var ld = 0; ld < 10; ld++) {
      var ad = ld * 36 * D2R, r = 8.3;
      MV.lamp(Math.sin(ad) * r, Math.cos(ad) * r, 2.3);
    }
    // 벤치 옆 쓰레기통·화분
    [[40, 1], [220, -1]].forEach(function (b) {
      var ad = b[0] * D2R, r = 4.3;
      var x = Math.sin(ad) * r + b[1] * 0.7, z = Math.cos(ad) * r;
      MV.cyl(MV.root, 0.19, 0.16, 0.52, null, x, 0.26, z, { material: MV.mat(0x6f7a6a, { rough: 0.85 }), seg: 12 });
      MV.cyl(MV.root, 0.21, 0.21, 0.07, null, x, 0.55, z, { material: MV.mat(0x4f5a4c, { rough: 0.85 }), seg: 12 });
    });
    // 공원 산책로 네 방향 · 가운데 화단 테두리
    [45, 135, 225, 315].forEach(function (deg) {
      var ad = deg * D2R;
      MV.ribbon(MV.root, [polar(ad, 2.7), polar(ad, 6.4)], 0.5, 0.016, 0xe2c793, { rough: 0.98 });
      MV.ribbon(MV.root, [polar(ad, 2.7), polar(ad, 6.4)], 0.42, 0.021, PAL.path, { rough: 0.97 });
    });
    // 공원 정자 (북동쪽)
    (function pavilion() {
      var c = polar(52 * D2R, 4.9);
      var g = MV.group(MV.root, c[0], 0, c[1], 0.6);
      MV.cyl(g, 1.25, 1.35, 0.22, null, 0, 0.11, 0, { material: MV.mat(0xe4d3b0, { rough: 0.9 }), seg: 20 });
      MV.cyl(g, 1.1, 1.1, 0.12, null, 0, 0.28, 0, { material: MV.mat(0xc9b48d, { rough: 0.9 }), seg: 20 });
      for (var i = 0; i < 6; i++) {
        var a = i / 6 * Math.PI * 2;
        MV.cyl(g, 0.07, 0.08, 1.5, 0xfaf3e2, Math.cos(a) * 1.02, 1.05, Math.sin(a) * 1.02, { seg: 7, rough: 0.85 });
      }
      MV.cone(g, 1.5, 0.8, null, 0, 2.15, 0, { material: MV.mat(0xd9694f, { rough: 0.75 }), seg: 6 });
      MV.sph(g, 0.1, 0xffd166, 0, 2.6, 0, { wseg: 8, hseg: 6, material: MV.mat(0xffd166, { metal: 0.6, rough: 0.4 }) });
      // 원형 벤치
      for (var b = 0; b < 4; b++) {
        var ba = b / 4 * Math.PI * 2 + 0.4;
        MV.box(g, 0.6, 0.07, 0.24, null, Math.cos(ba) * 0.72, 0.42, Math.sin(ba) * 0.72, { material: MV.mat(0xc08a55, { rough: 0.88 }), ry: -ba });
      }
      MV.flatten(g);
    })();
    // 공원 안내판 · 음수대
    (function parkSign() {
      var g = MV.group(MV.root, polar(30 * D2R, 6.2)[0], 0, polar(30 * D2R, 6.2)[1], -0.5);
      [-0.5, 0.5].forEach(function (x) { MV.cyl(g, 0.05, 0.06, 1.4, 0x8a6642, x, 0.7, 0, { seg: 6, rough: 0.9 }); });
      MV.box(g, 1.3, 0.7, 0.07, null, 0, 1.3, 0, { material: MV.mat(0xf7efdc, { rough: 0.85 }) });
      MV.textPlane(g, ['중앙 공원'], 1.1, 0, 1.32, 0.05, { px: 110, color: '#3c4a3a', pad: 0.2 });
    })();
    (function fountainDrink() {
      var c = polar(120 * D2R, 5.0);
      var g = MV.group(MV.root, c[0], 0, c[1], 0.9);
      MV.cyl(g, 0.16, 0.2, 0.7, null, 0, 0.35, 0, { material: MV.mat(0xb9c4c8, { metal: 0.4, rough: 0.6 }), seg: 10 });
      MV.cyl(g, 0.26, 0.24, 0.1, null, 0, 0.74, 0, { material: MV.mat(0xd8dde2, { metal: 0.5, rough: 0.4 }), seg: 12 });
      MV.sph(g, 0.05, null, 0, 0.78, 0.18, { material: MV.mat(0xeafaff, { rough: 0.1, metal: 0.4 }), wseg: 6, hseg: 5, shadow: false });
      MV.flatten(g);
    })();
    // 공원 꽃밭 (광장 가장자리)
    var flowerCols = [0xff9db5, 0xffd166, 0xfff8f0, 0xc79bf0, 0xff8f6b];
    for (var f = 0; f < 12; f++) {
      var fa = (f * 2.399) % (Math.PI * 2), fr = 2.85 + (f % 5) * 0.42;
      MV.flowers(MV.root, Math.sin(fa) * fr, Math.cos(fa) * fr, 0.34, 5, flowerCols.slice(f % 3, f % 3 + 3), f);
    }

    // 보금자리 집 10채
    MV.houses = [];
    for (var h = 0; h < 10; h++) {
      var a2 = MV.HOUSE_ANGLE(h);
      var c = polar(a2, MV.HOUSE_R);
      MV.houses.push(MV.makeHouse(MV.root, {
        x: c[0], z: c[1], color: OWNER[h], lookAt: [0, 0], house: h, variant: h
      }));
    }
    // 신규 주거 단지 5채 (남쪽)
    MV.district = [];
    for (var d = 0; d < 5; d++) {
      var dx = 9.2 + (d - 2) * 5.7;
      MV.district.push(MV.makeHouse(MV.root, {
        x: dx, z: d % 2 ? 26.6 : 24.6, color: OWNER[(d + 3) % 10], house: 10 + d, variant: d + 2
      }));
      MV.district[d].rotation.y = Math.PI;
      // 단지 앞 나무·울타리
      MV.tree(dx + 2.85, 21.6, 0.95, { kind: d % 2 ? 'round' : 'blossom' });
    }

    MV.buildPlayground();

    // 마을 표지판 (동쪽 길목)
    (function villageSign() {
      var g = MV.group(MV.root, 15.6, 0, 3.8, -0.35);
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
    [[18.2, 2.6], [18.2, -2.6]].forEach(function (p) {
      MV.cyl(MV.root, 0.3, 0.24, 0.5, 0xc9a276, p[0], 0.25, p[1], { seg: 12, rough: 0.9 });
      MV.flowers(MV.root, p[0], p[1], 0.3, 7, [0xff9db5, 0xffd166, 0xfff3e2], p[0]);
    });
  };
})();
