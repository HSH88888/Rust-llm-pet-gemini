/* town.js : 둥근 마을 — 보금자리 집 15채 · 중앙 공원(분수·나무·벤치) · 놀이터 · 작은 소품
 * v3.2 : 클로드판 축척(집 8×7m · 마을 반지름 25.5m)에 맞춘 집·길·소품. 좌표는 모두 설계 단위
 *        (×MV.S = 화면 미터). 도로 가장자리 연석·기와·창틀·차양·우편함·빨래줄까지 쌓는다. */
(function () {
  'use strict';
  var T = window.THREE;
  var MV = window.MV;
  var D2R = Math.PI / 180;
  // 마을 좌표 — v3.3 부터 마을 가운데가 2m 동쪽(layout.rs VILLAGE_CX)이다.
  var CX = 2.0;
  var polar = function (a, r) { return [CX + Math.sin(a) * r, Math.cos(a) * r]; };

  // v3.3 — 마을 반지름 20.2m · 집 15채가 24° 고리 하나에 · 가운데 공원 8.2m
  MV.VILLAGE_CX = CX;
  MV.VILLAGE_R = 20.2;
  MV.PARK_R = 8.2;
  MV.WALKWAY_R = 10.4;
  MV.HOUSE_R = 17.6;
  MV.HOUSE_STEP = Math.PI * 2 / 15;
  // layout.rs HOUSE_SLOTS 와 같은 순서 — 마을 10채 + 역할 로봇 5채가 번갈아 앉는다.
  MV.HOUSE_SLOTS = [0, 1, 2, 4, 5, 7, 8, 10, 11, 13, 3, 6, 9, 12, 14];
  MV.slotAngle = function (slot) { return slot * MV.HOUSE_STEP; };
  MV.slotPos = function (slot, r) {
    var a = MV.slotAngle(slot);
    return [CX + Math.sin(a) * r, Math.cos(a) * r];
  };
  MV.HOUSE_ANGLE = function (i) { return MV.slotAngle(MV.HOUSE_SLOTS[i % 10]); };
  MV.DISTRICT_SLOT = function (i) { return MV.HOUSE_SLOTS[10 + (i % 5)]; };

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
  function ringPoints(r, n) {
    var out = [];
    for (var i = 0; i < n; i++) out.push(polar(i / n * Math.PI * 2, r));
    return out;
  }

  function buildPaths() {
    // 공원을 두르는 산책로 — 폭 1.6m, 연석 두 줄
    var ring = ringPoints(MV.WALKWAY_R, 160);
    MV.ribbon(MV.root, ring, 0.86, 0.014, 0xd6ba83, { closed: true, rough: 0.98 });
    MV.ribbon(MV.root, ring, 0.78, 0.02, PAL.path, { closed: true, rough: 0.97 });
    MV.curbs(ring.concat([ring[0]]), 0.8, 0.055, PAL.curb, 0.42);

    // 집으로 가는 길 — 집마다 현관 앞까지(놀이터 쪽은 비움)
    for (var h = 0; h < 15; h++) {
      var a = MV.slotAngle(h);
      var d = Math.abs(((a - 204 * D2R) % (Math.PI * 2)) - Math.PI);
      if (d < 0.32) continue;
      var p0 = polar(a, MV.WALKWAY_R - 0.2), p2 = polar(a, MV.HOUSE_R - 3.2);
      MV.ribbon(MV.root, [p0, p2], 0.44, 0.018, 0xd6ba83, { rough: 0.98 });
      MV.ribbon(MV.root, [p0, p2], 0.36, 0.024, PAL.path, { rough: 0.97 });
      MV.curbs([p0, p2], 0.42, 0.05, PAL.curb, 0.4);
    }
    // 동·서 길목 (마을 → 상가 / 마을 → 트랙). 집 사이 빈 칸의 가운데(84°·276°)로 낸다.
    var east = [polar(84 * D2R, MV.WALKWAY_R - 0.4), polar(84 * D2R, MV.VILLAGE_R), [23.6, 1.6], [25.3, 0]];
    var west = [polar(276 * D2R, MV.WALKWAY_R - 0.4), polar(276 * D2R, MV.VILLAGE_R), [-22.0, 1.2], [-25.0, 0.6]];
    // 북쪽 길목 (마을 → 놀이공원)
    var north = [polar(180 * D2R, MV.WALKWAY_R - 0.4), polar(180 * D2R, MV.VILLAGE_R), [2.0, -30.4]];
    [east, west, north].forEach(function (pts) {
      MV.ribbon(MV.root, pts, 1.36, 0.016, 0xd6ba83, { rough: 0.98 });
      MV.ribbon(MV.root, pts, 1.24, 0.022, PAL.path, { rough: 0.97 });
      MV.curbs(pts, 1.3, 0.052, PAL.curb, 0.44);
    });

    // 분수 광장 — 조약돌 테두리 두 겹
    var plaza = new T.Mesh(new T.RingGeometry(2.15, 3.15, 64), MV.mat(0xecd9b6, { rough: 0.94 }));
    plaza.rotation.x = -Math.PI / 2;
    plaza.position.set(CX, 0.024, 0);
    plaza.position.y = 0.024;
    plaza.receiveShadow = true;
    MV.root.add(plaza);
    var pe = new T.Mesh(new T.TorusGeometry(3.15, 0.055, 6, 80), MV.mat(0xd2b78d, { rough: 0.9 }));
    pe.rotation.x = Math.PI / 2; pe.position.set(CX, 0.034, 0);
    MV.root.add(pe);
    var pe2 = new T.Mesh(new T.TorusGeometry(2.18, 0.04, 6, 72), MV.mat(0xc9ac82, { rough: 0.9 }));
    pe2.rotation.x = Math.PI / 2; pe2.position.set(CX, 0.032, 0);
    MV.root.add(pe2);
    // 광장 바닥 돌 타일 결
    var tiles = [];
    for (var t = 0; t < 44; t++) {
      var ta = t / 44 * Math.PI * 2;
      tiles.push({ x: CX + Math.cos(ta) * 2.66, y: 0.028, z: Math.sin(ta) * 2.66, ry: -ta, sx: 1, sy: 1, sz: 1 });
    }
    MV.inst(MV.root, MV.boxGeo(0.36, 0.006, 0.12), MV.mat(0xe4d0aa, { rough: 0.95 }), tiles, { shadow: false });

    // 맨홀 · 옅은 물웅덩이
    MV.manhole(CX + 4.4, 3.2);
    MV.manhole(CX - 9.5, -1.6);
    MV.puddle(CX + 6.6, -4.4, 0.62);
    MV.puddle(CX - 5.2, 5.4, 0.5);

    // 길 가장자리 자갈·풀포기·작은 꽃 — 인스턴스 두 덩어리
    var gravel = [], tufts = [], daisies = [];
    for (var g = 0; g < 170; g++) {
      var ga = (g * 2.399) % (Math.PI * 2);
      var gr = 3.3 + ((g * 37) % 100) / 100 * 5.6;
      if (gr > MV.WALKWAY_R - 1.2 && gr < MV.WALKWAY_R + 0.5) continue;
      var gx = CX + Math.sin(ga) * gr, gz = Math.cos(ga) * gr;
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
    // 공원 한가운데 — v3.3 에서 공원이 커지며 분수도 1.28배로 키웠다.
    var g = MV.group(MV.root, CX, 0, 0);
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
    // v3.3 — 집 고리가 커져(반지름 17.6) 놀이터도 바깥으로 옮기고 조금 줄였다(집 사이 빈 칸).
    var a = 204 * D2R;
    var c = polar(a, 14.2);
    var g = MV.group(MV.root, c[0], 0, c[1], a + Math.PI);
    g.scale.setScalar(0.7);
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
    MV.buildHouseTemplates();     // 집 모양 템플릿 10종(houses.js)
    buildPaths();
    MV.fountain();

    // 공원 나무 — 둥근·꽃나무 섞어서(공원 반지름 8.2m)
    [[4.4, 0.9, 1.15, 'round'], [-4.4, 1.4, 1.2, 'blossom'], [3.4, -3.8, 1.05, 'round'], [-3.4, -3.6, 1.0, 'round'],
      [-2.1, 4.7, 1.1, 'round'], [-0.9, -4.7, 1.0, 'pine'], [4.1, 3.2, 1.0, 'round'], [-4.1, -2.6, 0.95, 'round']].forEach(function (p) {
      MV.tree(CX + p[0], p[1], p[2], { kind: p[3] });
    });
    // 집 사이 나무 + 둘레 나무 (길 따라 리듬 있게)
    for (var i = 0; i < 15; i++) {
      var a = MV.slotAngle(i) + 0.2;
      // 동·서·북 길목 근처는 비운다 — 큰 나무가 길을 막지 않게.
      if (gateNear(a, 0.26)) continue;
      var p = polar(a, MV.HOUSE_R + 1.4);
      MV.tree(p[0], p[1], 1.02, { kind: i % 4 === 0 ? 'pine' : (i % 7 === 3 ? 'blossom' : 'round') });
      var qa = MV.slotAngle(i) - 0.2;
      if (!gateNear(qa, 0.26)) {
        var q = polar(qa, MV.HOUSE_R + 2.2);
        MV.tree(q[0], q[1], 0.92, { kind: i % 5 === 1 ? 'autumn' : 'round' });
      }
    }
    // 마을 판 바깥 — 큰 나무 띠 (원경이 성기지 않게)
    for (var r2 = 0; r2 < 18; r2++) {
      var ra = r2 / 18 * Math.PI * 2 + 0.2;
      if (gateNear(ra, 0.3)) continue;
      var rp = polar(ra, MV.VILLAGE_R + 1.8 + (r2 % 3) * 1.2);
      // 상가 쪽(동쪽)에는 나무를 심지 않는다.
      if (rp[0] > 15.0 && Math.abs(rp[1]) < 21.0) continue;
      MV.tree(rp[0], rp[1], 1.15 + (r2 % 3) * 0.08, { kind: r2 % 5 === 0 ? 'pine' : (r2 % 7 === 4 ? 'autumn' : 'round') });
    }
    // 공원 벤치 — 산책로 안쪽 네 곳
    [40, 140, 220, 320].forEach(function (deg) {
      var ad = deg * D2R, r = MV.PARK_R - 1.6;
      MV.bench(polar(ad, r)[0], polar(ad, r)[1], ad + Math.PI);
    });
    // 가로등 — 산책로 바깥(집으로 가는 길을 비켜선다)
    for (var ld = 0; ld < 10; ld++) {
      var ad = ld * 36 * D2R + 0.18;
      if (gateNear(ad, 0.26)) continue;
      var lp = polar(ad, MV.WALKWAY_R + 1.15);
      MV.lamp(lp[0], lp[1], 2.3);
    }
    // 벤치 옆 쓰레기통·화분
    [[40, 1], [220, -1]].forEach(function (b) {
      var ad = b[0] * D2R, r = MV.PARK_R - 2.2;
      var x = polar(ad, r)[0] + b[1] * 0.7, z = polar(ad, r)[1];
      MV.cyl(MV.root, 0.19, 0.16, 0.52, null, x, 0.26, z, { material: MV.mat(0x6f7a6a, { rough: 0.85 }), seg: 12 });
      MV.cyl(MV.root, 0.21, 0.21, 0.07, null, x, 0.55, z, { material: MV.mat(0x4f5a4c, { rough: 0.85 }), seg: 12 });
    });
    // 가운데 원형 광장 → 산책로 — 집마다 한 갈래씩(수레바퀴). 집 현관 앞 길과 이어진다.
    for (var sp = 0; sp < 15; sp++) {
      var ad = MV.slotAngle(sp);
      var pts = [polar(ad, 3.2), polar(ad, MV.WALKWAY_R)];
      MV.ribbon(MV.root, pts, 0.34, 0.017, 0xd6ba83, { rough: 0.98 });
      MV.ribbon(MV.root, pts, 0.28, 0.022, PAL.path, { rough: 0.97 });
    }
    // 공원 정자 (북동쪽)
    (function pavilion() {
      var c = polar(52 * D2R, MV.PARK_R - 3.0);
      var g = MV.group(MV.root, c[0], 0, c[1], 0.6);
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
    // 공원 안내판 · 음수대
    (function parkSign() {
      var c = polar(30 * D2R, MV.WALKWAY_R + 0.6);
      var g = MV.group(MV.root, c[0], 0, c[1], -0.5);
      [-0.5, 0.5].forEach(function (x) { MV.cyl(g, 0.05, 0.06, 1.4, 0x8a6642, x, 0.7, 0, { seg: 6, rough: 0.9 }); });
      MV.box(g, 1.3, 0.7, 0.07, null, 0, 1.3, 0, { material: MV.mat(0xf7efdc, { rough: 0.85 }) });
      MV.textPlane(g, ['중앙 공원'], 1.1, 0, 1.32, 0.05, { px: 110, color: '#3c4a3a', pad: 0.2 });
    })();
    (function fountainDrink() {
      var c = polar(120 * D2R, MV.PARK_R - 3.3);
      var g = MV.group(MV.root, c[0], 0, c[1], 0.9);
      MV.cyl(g, 0.16, 0.2, 0.7, null, 0, 0.35, 0, { material: MV.mat(0xb9c4c8, { metal: 0.4, rough: 0.6 }), seg: 10 });
      MV.cyl(g, 0.26, 0.24, 0.1, null, 0, 0.74, 0, { material: MV.mat(0xd8dde2, { metal: 0.5, rough: 0.4 }), seg: 12 });
      MV.sph(g, 0.05, null, 0, 0.78, 0.18, { material: MV.mat(0xeafaff, { rough: 0.1, metal: 0.4 }), wseg: 6, hseg: 5, shadow: false });
      MV.flatten(g);
    })();
    // 공원 꽃밭 (광장 가장자리)
    var flowerCols = [0xff9db5, 0xffd166, 0xfff8f0, 0xc79bf0, 0xff8f6b];
    for (var f = 0; f < 14; f++) {
      var fa = (f * 2.399) % (Math.PI * 2), fr = 3.6 + (f % 5) * 0.7;
      MV.flowers(MV.root, CX + Math.sin(fa) * fr, Math.cos(fa) * fr, 0.34, 5, flowerCols.slice(f % 3, f % 3 + 3), f);
    }

    // 보금자리 집 15채 — 한 고리(24° 간격). 마을 로봇 10채 + 역할 로봇 5채.
    MV.houses = [];
    for (var slot = 0; slot < 15; slot++) {
      var c = MV.slotPos(slot, MV.HOUSE_R);
      var owner = slot < 10 ? slot : (10 + (slot % 5));
      var house = MV.makeHouse(MV.root, {
        x: c[0], z: c[1], color: OWNER[owner % 10], lookAt: [CX, 0], house: slot,
        style: slot % 10
      });
      MV.houses.push({ group: house, slot: slot, x: c[0], z: c[1], style: slot % 10 });
    }

    MV.buildPlayground();

    // 마을 표지판 (동쪽 길목)
    (function villageSign() {
      var g = MV.group(MV.root, 20.6, 0, 5.6, -0.35);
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
    [[22.6, 4.6], [22.6, -0.6]].forEach(function (p) {
      MV.cyl(MV.root, 0.3, 0.24, 0.5, 0xc9a276, p[0], 0.25, p[1], { seg: 12, rough: 0.9 });
      MV.flowers(MV.root, p[0], p[1], 0.3, 7, [0xff9db5, 0xffd166, 0xfff3e2], p[0]);
    });
  };

  // 동·서·북 길목(84°·276°·180°) 근처인가
  function gateNear(a, tol) {
    var gates = [84 * D2R, 276 * D2R, 180 * D2R];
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
      x: h.x, z: h.z, color: OWNER[owner % 10], lookAt: [CX, 0], house: h.slot, style: style
    });
    g.rotation.y = rot;
    h.group = g;
    h.style = style;
    return true;
  };
})();
