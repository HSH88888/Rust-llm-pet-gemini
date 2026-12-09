/* town.js : 둥근 마을 — 보금자리 집 15채 · 중앙 공원(분수·나무·벤치) · 놀이터 · 로봇 15마리 */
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

  // ---------------------------------------------------------------- 바닥 길
  function buildPaths() {
    // 마을 둘레 산책로
    var ring = [];
    for (var i = 0; i < 96; i++) ring.push(polar(i / 96 * Math.PI * 2, 6.8));
    MV.ribbon(MV.root, ring, 0.75, 0.016, 0xe9d3a8, { closed: true, rough: 0.97 });

    // 집으로 가는 길 (놀이터 쪽은 비움)
    for (var h = 0; h < 10; h++) {
      var a = (18 + h * 36) * D2R;
      var d = Math.abs(((a - 198 * D2R) % (Math.PI * 2)) - Math.PI);
      if (d < 0.5) continue;
      var p0 = polar(a, 7.5), p1 = polar(a, 12.2);
      MV.ribbon(MV.root, [p0, p1], 0.45, 0.02, 0xe9d3a8, { rough: 0.97 });
    }
    // 동·서 길목 (마을 → 상가 / 마을 → 트랙)
    MV.ribbon(MV.root, [polar(Math.PI / 2, 6.6), polar(Math.PI / 2, 17.6), [20.5, 0]], 0.95, 0.02, 0xe9d3a8, { rough: 0.97 });
    MV.ribbon(MV.root, [polar(Math.PI * 1.5, 6.6), polar(Math.PI * 1.5, 17.6), [-21.5, 0]], 0.95, 0.02, 0xe9d3a8, { rough: 0.97 });

    // 분수 광장
    var plaza = new T.Mesh(new T.RingGeometry(1.16, 2.0, 56), MV.mat(0xecd9b6, { rough: 0.94 }));
    plaza.rotation.x = -Math.PI / 2;
    plaza.position.y = 0.024;
    plaza.receiveShadow = true;
    MV.root.add(plaza);
    var pe = new T.Mesh(new T.TorusGeometry(2.0, 0.05, 6, 72), MV.mat(0xd6bd95, { rough: 0.9 }));
    pe.rotation.x = Math.PI / 2; pe.position.y = 0.032;
    MV.root.add(pe);
  }

  // ---------------------------------------------------------------- 분수
  MV.fountain = function () {
    var g = MV.group(MV.root, 0, 0, 0);
    var stone = MV.mat(0xf6ecd8, { rough: 0.8 });
    var stoneDark = MV.mat(0xdcc7a6, { rough: 0.86 });
    var waterMat = new T.MeshStandardMaterial({ color: 0x8fd6e6, roughness: 0.12, metalness: 0.5 });
    MV.cyl(g, 1.1, 1.14, 0.26, null, 0, 0.13, 0, { material: stone, seg: 40 });
    var rim = new T.Mesh(new T.TorusGeometry(1.11, 0.09, 10, 44), stoneDark);
    rim.rotation.x = Math.PI / 2; rim.position.y = 0.27; rim.castShadow = true;
    g.add(rim);
    var water = new T.Mesh(new T.CircleGeometry(1.04, 40), waterMat);
    water.rotation.x = -Math.PI / 2; water.position.y = 0.28;
    g.add(water);
    MV.cyl(g, 0.18, 0.26, 0.45, null, 0, 0.5, 0, { material: stoneDark, seg: 18 });
    MV.cyl(g, 0.5, 0.32, 0.14, null, 0, 0.76, 0, { material: stone, seg: 26 });
    var bowl = new T.Mesh(new T.CircleGeometry(0.45, 26), waterMat);
    bowl.rotation.x = -Math.PI / 2; bowl.position.y = 0.83;
    g.add(bowl);
    MV.cyl(g, 0.055, 0.07, 0.3, null, 0, 0.97, 0, { material: stoneDark, seg: 12 });
    var jet = new T.Mesh(MV.cylGeo(0.025, 0.04, 0.42, 8),
      new T.MeshStandardMaterial({ color: 0xeafaff, roughness: 0.06, metalness: 0.4, transparent: true, opacity: 0.75 }));
    jet.position.y = 1.32;
    g.add(jet);
    for (var d = 0; d < 14; d++) {
      var a = d / 14 * Math.PI * 2;
      var drop = new T.Mesh(MV.sphGeo(0.04, 7, 5),
        new T.MeshBasicMaterial({ color: 0xf4feff, transparent: true, opacity: 0.9 }));
      drop.position.set(Math.cos(a) * (0.38 + (d % 2) * 0.07), 1.16 + (d % 3) * 0.05, Math.sin(a) * (0.38 + (d % 2) * 0.07));
      g.add(drop);
    }
    return g;
  };

  // ---------------------------------------------------------------- 보금자리 집
  MV.makeHouse = function (parent, opt) {
    var owner = new T.Color(opt.color);
    var g = MV.group(parent, opt.x, 0, opt.z, 0);
    if (opt.lookAt) g.lookAt(opt.lookAt[0], 0, opt.lookAt[1]);
    var s = opt.scale || 1.15;
    var body = MV.group(g, 0, 0, 0, 0);
    body.scale.setScalar(s);

    var wall = MV.mat(owner.clone().lerp(new T.Color(0xfff8ec), 0.66), { rough: 0.88 });
    var roofCol = MV.mat(owner.clone().multiplyScalar(0.93), { rough: 0.66, metal: 0.05 });
    var doorCol = MV.mat(owner.clone().multiplyScalar(0.7), { rough: 0.6 });
    var trim = MV.mat(0x6b5a49, { metal: 0.4, rough: 0.6 });

    MV.rbox(body, 2.04, 0.14, 1.88, 0.05, 0xe9d8b8, 0, 0.07, 0, { rough: 0.9 });
    MV.rbox(body, 0.68, 0.05, 0.62, 0.02, 0xe2cda6, 0, 0.1, 1.18, { rx: 0.22, rough: 0.9 });
    MV.rbox(body, 1.42, 1.0, 1.34, 0.09, null, 0, 0.64, 0, { material: wall });
    [[-0.665, -0.615], [0.665, -0.615], [-0.665, 0.615], [0.665, 0.615]].forEach(function (c) {
      MV.box(body, 0.1, 1.0, 0.1, null, c[0], 0.64, c[1], { material: MV.mat(0xfffdf6, { rough: 0.82 }) });
    });
    var roof = MV.cone(body, 1.2, 0.66, null, 0, 1.46, 0, { material: roofCol, seg: 4, ry: Math.PI / 4 });
    MV.box(body, 1.66, 0.08, 1.58, null, 0, 1.13, 0, { material: MV.mat(owner.clone().multiplyScalar(0.8), { rough: 0.7 }) });
    MV.sph(body, 0.08, null, 0, 1.84, 0, { material: MV.mat(0xfff0c8, { rough: 0.4, metal: 0.3 }) });

    MV.rbox(body, 0.52, 0.62, 0.07, 0.06, null, 0, 0.43, 0.7, { material: doorCol });
    var arch = new T.Mesh(new T.CircleGeometry(0.26, 16, 0, Math.PI), doorCol);
    arch.position.set(0, 0.74, 0.71);
    body.add(arch);
    var glow = new T.Mesh(new T.PlaneGeometry(0.34, 0.36),
      new T.MeshBasicMaterial({ color: 0xffe6b4, transparent: true, opacity: 0.4 }));
    glow.position.set(0, 0.54, 0.74);
    body.add(glow);
    MV.sph(body, 0.024, null, 0.15, 0.46, 0.75, { material: MV.mat(0xffe9b8, { metal: 0.6, rough: 0.35 }) });

    [-0.44, 0.44].forEach(function (sx) {
      MV.rbox(body, 0.31, 0.28, 0.05, 0.03, null, sx, 0.86, 0.69, { material: MV.mat(0x4a4256, { rough: 0.4, metal: 0.3 }) });
      var win = new T.Mesh(new T.PlaneGeometry(0.23, 0.2), new T.MeshBasicMaterial({ color: 0xffe2a8 }));
      win.position.set(sx, 0.86, 0.716);
      body.add(win);
    });
    MV.box(body, 0.06, 0.06, 0.18, null, 0, 1.0, 0.76, { material: trim });
    var lamp = new T.Mesh(MV.sphGeo(0.07, 9, 7),
      new T.MeshStandardMaterial({ color: 0xfff4d5, emissive: opt.color, emissiveIntensity: 1.5, roughness: 0.35 }));
    lamp.position.set(0, 0.975, 0.87);
    body.add(lamp);

    [[-0.78, 0.9], [0.82, 0.94]].forEach(function (p) {
      MV.cyl(body, 0.115, 0.09, 0.15, 0xd9b28a, p[0], 0.22, p[1], { seg: 9, rough: 0.85 });
      var bush = new T.Mesh(new T.IcosahedronGeometry(0.16, 0), MV.mat(0x6fb85f, { flat: true }));
      bush.position.set(p[0], 0.36, p[1]);
      bush.castShadow = true;
      body.add(bush);
    });
    // 텃밭
    MV.rbox(body, 0.48, 0.1, 0.92, 0.03, 0x9c7148, -1.0, 0.05, -0.1, { rough: 0.95 });
    for (var r2 = 0; r2 < 3; r2++) for (var c2 = 0; c2 < 3; c2++) {
      MV.sph(body, 0.06, 0x74bd5c, -1.12 + c2 * 0.13, 0.13, -0.38 + r2 * 0.28, { rough: 0.9, wseg: 6, hseg: 5 });
    }
    // 우편함 · 문패
    MV.box(body, 0.15, 0.22, 0.15, null, 0.88, 0.25, 1.06, { material: MV.mat(opt.color, { rough: 0.6 }) });
    MV.box(body, 0.17, 0.03, 0.17, null, 0.88, 0.37, 1.06, { material: MV.mat(0xfff4dc, { rough: 0.6 }) });
    var porch = new T.Mesh(new T.CircleGeometry(0.68, 20), MV.mat(0xe9d8b8, { rough: 0.96 }));
    porch.rotation.x = -Math.PI / 2;
    porch.position.set(0, 0.024, 1.36);
    porch.receiveShadow = true;
    body.add(porch);

    // 집 이름표 (owner 색) — 간판이 작아 글자는 색 띠로만
    MV.rbox(body, 0.22, 0.1, 0.03, 0.01, null, 0, 0.92, 0.735, { material: MV.mat(owner.clone().multiplyScalar(0.9), { rough: 0.5 }) });
    return g;
  };

  // ---------------------------------------------------------------- 놀이터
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

    // 미끄럼틀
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
    var chute = MV.rbox(slide, chuteLen, 0.08, 0.62, 0.03, null,
      0.38 + Math.cos(chuteAng) * chuteLen / 2, 1.02 - Math.sin(chuteAng) * chuteLen / 2, 0, { material: yellow, rz: -chuteAng });
    [-0.31, 0.31].forEach(function (sz) {
      MV.rbox(slide, chuteLen, 0.14, 0.05, 0.02, null,
        0.38 + Math.cos(chuteAng) * chuteLen / 2, 1.1 - Math.sin(chuteAng) * chuteLen / 2, sz, { material: red, rz: -chuteAng });
    });

    // 시소
    var see = MV.group(g, 0.18, 0, -1.42, -0.42);
    MV.cyl(see, 0.14, 0.24, 0.34, null, 0, 0.17, 0, { material: MV.mat(0x7fb8f0, { rough: 0.55 }), seg: 3 });
    MV.rbox(see, 1.5, 0.07, 0.3, 0.03, null, 0, 0.36, 0, { material: yellow, rz: 0.1 });
    MV.box(see, 0.1, 0.1, 0.09, null, 0.6, 0.44, 0, { material: red });
    MV.box(see, 0.1, 0.1, 0.09, null, -0.6, 0.28, 0, { material: red });

    // 회전판
    var merry = MV.group(g, 1.12, 0, 0.62, 0);
    MV.cyl(merry, 0.9, 0.94, 0.08, null, 0, 0.32, 0, { material: MV.mat(0x9fc2f2, { rough: 0.6 }), seg: 20 });
    var cols = [0xff9d8a, 0xffd166, 0x8fd6b4, 0x9fc2f2, 0xc7a9ef];
    for (var m = 0; m < 6; m++) {
      var ma = m / 6 * Math.PI * 2;
      MV.box(merry, 0.05, 1.0, 0.05, null, Math.cos(ma) * 0.12, 0.82, Math.sin(ma) * 0.12, { material: MV.mat(cols[m % 5]) });
    }
    MV.cone(merry, 1.1, 0.42, null, 0, 1.42, 0, { material: MV.mat(0xffb3a0, { rough: 0.6 }), seg: 6 });
    MV.cyl(merry, 0.06, 0.06, 0.34, null, 0, 0.12, 0, { material: MV.mat(0x7d8794, { metal: 0.6 }), seg: 8 });

    // 점프 발판
    [[2.05, -1.85], [1.6, -2.3], [2.4, -2.2]].forEach(function (p, k) {
      MV.cyl(g, 0.3, 0.32, 0.09, cols[k % 5], p[0], 0.05, p[1], { seg: 12 });
    });
    MV.sph(g, 0.16, 0xfff3d8, -0.4, 0.18, 1.3, { wseg: 8, hseg: 6 });
    return g;
  };

  // ---------------------------------------------------------------- 로봇 (월-E 식)
  MV.makeRobot = function (opt) {
    var owner = new T.Color(opt.color);
    var g = MV.group(MV.root, opt.x, 0, opt.z, opt.face || 0);
    var body = MV.group(g, 0, 0, 0, 0);
    var bob = MV.group(body, 0, 0, 0, 0);
    var parts = { wheels: [], arms: [], eyes: [], led: null, head: null, bob: bob, body: body };
    var bodyMat = MV.mat(owner.clone().multiplyScalar(0.9), { metal: 0.35, rough: 0.55 });
    var accentMat = MV.mat(owner.clone().lerp(new T.Color(0xffffff), 0.3), { metal: 0.3, rough: 0.55 });
    var darkMat = MV.mat(0x2b2b33, { metal: 0.7, rough: 0.36 });
    var glassMat = MV.mat(0x101018, { metal: 0.9, rough: 0.12 });

    [-1, 1].forEach(function (side) {
      MV.box(bob, 0.23, 0.2, 0.55, null, side * 0.3, 0.13, 0, { material: darkMat });
      MV.box(bob, 0.245, 0.06, 0.48, null, side * 0.3, 0.2, 0, { material: accentMat });
      [-1, 1].forEach(function (w) {
        var gear = MV.cyl(bob, 0.08, 0.08, 0.07, null, side * 0.42, 0.12, w * 0.17, { material: darkMat, seg: 12, rz: Math.PI / 2 });
        parts.wheels.push(gear);
        var hub = MV.cyl(bob, 0.03, 0.03, 0.08, null, side * 0.45, 0.12, w * 0.17, { material: MV.mat(0xffd27a, {}), seg: 8, rz: Math.PI / 2 });
        parts.wheels.push(hub);
      });
    });
    MV.rbox(bob, 0.66, 0.4, 0.44, 0.08, null, 0, 0.47, 0, { material: bodyMat });
    MV.rbox(bob, 0.64, 0.08, 0.42, 0.03, null, 0, 0.26, 0, { material: accentMat });
    MV.rbox(bob, 0.52, 0.1, 0.36, 0.04, null, 0, 0.72, 0, { material: darkMat });
    // 가슴 LED
    var led = new T.Mesh(MV.sphGeo(0.075, 10, 8),
      new T.MeshStandardMaterial({ color: 0xfff0c4, emissive: opt.led || opt.color, emissiveIntensity: 1.7, roughness: 0.3 }));
    led.position.set(0, 0.48, 0.23);
    bob.add(led);
    parts.led = led;
    // 머리 (쌍안경)
    var head = MV.group(bob, 0, 0.82, 0.02, 0);
    parts.head = head;
    MV.rbox(head, 0.44, 0.26, 0.34, 0.06, null, 0, 0, -0.02, { material: bodyMat });
    [-0.12, 0.12].forEach(function (x) {
      MV.cyl(head, 0.09, 0.09, 0.1, null, x, 0.01, 0.16, { material: glassMat, seg: 12, rx: Math.PI / 2 });
      var eye = new T.Mesh(MV.sphGeo(0.055, 8, 6),
        new T.MeshStandardMaterial({ color: 0x1b2a33, emissive: 0x9fe8ff, emissiveIntensity: 0.9, roughness: 0.2 }));
      eye.position.set(x, 0.01, 0.22);
      head.add(eye);
      parts.eyes.push(eye);
    });
    // 안테나
    MV.cyl(head, 0.014, 0.016, 0.34, null, 0.14, 0.28, -0.06, { material: darkMat, seg: 6 });
    MV.sph(head, 0.045, null, 0.14, 0.46, -0.06, { material: MV.mat(opt.color, { emissive: opt.color, emissiveIntensity: 0.8 }) });
    // 팔
    [-1, 1].forEach(function (side) {
      var arm = MV.group(bob, side * 0.36, 0.56, 0, 0);
      arm.rotation.z = side * (0.5 + (opt.arm || 0));
      parts.arms.push(arm);
      MV.box(arm, 0.07, 0.3, 0.08, null, 0, -0.14, 0, { material: accentMat });
      MV.box(arm, 0.13, 0.09, 0.11, null, 0, -0.3, 0.02, { material: darkMat });
    });
    g.userData.bob = bob;
    g.userData.parts = parts;
    MV.root.add(g);
    return g;
  };

  // ---------------------------------------------------------------- 마을 조립
  MV.buildTown = function () {
    buildPaths();
    MV.fountain();

    // 공원 나무
    [[2.9, 0.6, 1.15], [-2.9, 0.9, 1.2], [2.2, -2.5, 1.05], [-2.2, -2.4, 1.0],
      [-1.4, 3.1, 1.1], [-0.6, -3.1, 1.0], [2.7, 2.1, 0.95], [-2.7, -1.7, 0.98]].forEach(function (p) {
      MV.tree(p[0], p[1], p[2] * 1.1);
    });
    // 집 사이 나무 + 둘레 나무
    for (var i = 0; i < 10; i++) {
      var a = MV.HOUSE_ANGLE(i) + 0.21;
      var p = polar(a, 15.6);
      MV.tree(p[0], p[1], 1.15);
    }
    // 벤치·가로등
    [40, 140, 220, 320].forEach(function (deg) {
      var ad = deg * D2R, r = 4.6;
      MV.bench(Math.sin(ad) * r, Math.cos(ad) * r, ad + Math.PI);
    });
    [15, 60, 120, 165, 240, 300, 345].forEach(function (deg) {
      var ad = deg * D2R, r = 7.6;
      MV.lamp(Math.sin(ad) * r, Math.cos(ad) * r, 2.3);
    });
    // 꽃밭
    var flowerCols = [0xff9db5, 0xffd166, 0xfff8f0, 0xc79bf0, 0xff8f6b];
    for (var f = 0; f < 26; f++) {
      var fa = (f * 2.399) % (Math.PI * 2), fr = 2.3 + (f % 7) * 0.42;
      if (Math.abs(fr - 2.3) < 0.1) continue;
      for (var k = 0; k < 3; k++) {
        MV.sph(MV.root, 0.055, flowerCols[(f + k) % 5],
          Math.sin(fa) * fr + Math.cos(f * 3 + k) * 0.16, 0.07,
          Math.cos(fa) * fr + Math.sin(f * 2 + k) * 0.16, { rough: 0.85, wseg: 6, hseg: 4, shadow: false });
      }
    }

    // 보금자리 집 10채
    MV.houses = [];
    for (var h = 0; h < 10; h++) {
      var a2 = MV.HOUSE_ANGLE(h);
      var c = polar(a2, MV.HOUSE_R);
      MV.houses.push(MV.makeHouse(MV.root, { x: c[0], z: c[1], color: OWNER[h], lookAt: [0, 0] }));
    }
    // 신규 주거 단지 5채 (남쪽)
    MV.district = [];
    for (var d = 0; d < 5; d++) {
      var dx = 11.8 + (d - 2) * 4.6;
      MV.district.push(MV.makeHouse(MV.root, {
        x: dx, z: 25, color: OWNER[(d + 3) % 10], scale: 0.92
      }));
      MV.district[d].rotation.y = Math.PI;
    }

    MV.buildPlayground();

    // 마을 표지판 (동쪽 길목)
    (function villageSign() {
      var g = MV.group(MV.root, 15.2, 0, 3.4, -0.35);
      MV.cyl(g, 0.09, 0.11, 2.0, 0x8a6642, 0, 1.0, 0, { seg: 8, rough: 0.9 });
      MV.cyl(g, 0.09, 0.11, 2.0, 0x8a6642, 1.7, 1.0, 0, { seg: 8, rough: 0.9 });
      MV.box(g, 1.7, 0.9, 0.09, null, 0.85, 1.75, 0, { material: MV.mat(0x9c7248, { rough: 0.85 }) });
      MV.textPlane(g, ['우리 마을', { text: 'LLM 펫 보금자리 15채', size: 0.5, color: '#5b4a34', weight: 600 }],
        1.5, 0.85, 1.78, 0.06, { px: 120, color: '#fff6e2', pad: 0.2 });
      return g;
    })();

  };
})();
