/* houses.js : 집 모양 템플릿 20종 — v4.1.6 (10종 → 20종)
 *
 * 기본 발자국 3.9 × 3.3m(몸체 3.6 × 3.0m · 벽 1.35m · 용마루 2.4m 안팎), 앞면은 +z.
 * 로봇은 집 단계(1..10)와 **따로** 성향에 맞는 모양을 고른다(`econ::HOUSE_STYLES` 와 1:1).
 * 템플릿은 시작할 때 한 번만 짓고 구워(flatten) 두었다가 집마다 복제해 쓴다 — 그리기 호출을 아낀다.
 *
 *  0 아담 오두막 · 1 기와집 · 2 다락방 2층집 · 3 테라스 하우스 · 4 유리 온실집
 *  5 통나무 산장 · 6 돔 하우스 · 7 모던 큐브 · 8 한옥 처마집 · 9 시계탑 저택
 * 10 초가집 · 11 벽돌 2층집 · 12 북유럽 빨간집 · 13 검은 박공집 · 14 파란 지붕집
 * 15 층층 다락집 · 16 아치 창집 · 17 돌담 집 · 18 발코니 탑집 · 19 베란다 별장 (v4.1.6)
 */
(function () {
  'use strict';
  var T = window.THREE;
  var MV = window.MV;

  var PAL = {
    stone: 0xd9cbb0, stoneLight: 0xf2e8d2,
    wood: 0xa9774d, woodDark: 0x7f5a38, trim: 0xfaf2e2,
    wall: 0xf3e6cf, wallWarm: 0xefdcc0
  };
  var ROOF = [0xd9614c, 0xb85a44, 0x6f8fb8, 0x6f9a86, 0xc98a4a, 0xa8756a, 0xcf7a5a];
  var GLASS = 0x9ed3e2;

  // 몸체 반폭·반깊이 — layout.rs 의 HOUSE_HALF_W/D(1.96/1.65) 안에 들어온다.
  var HW = 1.8, HD = 1.5;

  function trimMat() { return MV.mat(PAL.trim, { rough: 0.82 }); }
  function stoneMat() { return MV.mat(PAL.stone, { rough: 0.93 }); }
  function glassMat() { return MV.mat(GLASS, { metal: 0.45, rough: 0.1, emissive: 0x2b4650, emissiveIntensity: 0.22 }); }

  // 창 — 틀·유리·창살·창턱
  function win(g, x, y, z, w, h, ry, sill) {
    var wg = MV.group(g, x, y, z, ry || 0);
    MV.rbox(wg, w + 0.18, h + 0.18, 0.08, 0.02, null, 0, 0, 0, { material: trimMat() });
    MV.box(wg, w, h, 0.03, null, 0, 0, 0.045, { material: glassMat(), shadow: false });
    MV.box(wg, 0.04, h, 0.05, null, 0, 0, 0.06, { material: trimMat(), shadow: false });
    MV.box(wg, w, 0.04, 0.05, null, 0, 0, 0.06, { material: trimMat(), shadow: false });
    if (sill !== false) {
      MV.box(wg, w + 0.26, 0.07, 0.16, null, 0, -h / 2 - 0.09, 0.06, { material: MV.mat(PAL.stoneLight, { rough: 0.85 }) });
      MV.rbox(wg, w + 0.08, 0.13, 0.13, 0.02, null, 0, -h / 2 - 0.19, 0.1, { material: MV.mat(0xb06a48, { rough: 0.9 }) });
      var fl = [];
      for (var i = 0; i < 4; i++) fl.push({ x: -w / 2 + 0.1 + i * (w - 0.2) / 3, y: -h / 2 - 0.1, z: 0.11, s: 0.9 });
      MV.inst(wg, MV.sphGeo(0.05, 6, 5), MV.mat([0xff9db5, 0xffd166, 0xfff3e2][(x * 7 | 0) % 3], { rough: 0.85 }), fl, { shadow: false });
    }
    return wg;
  }

  // 현관 — 문·차양·등·계단·발매트
  function door(g, opt) {
    var doorCol = MV.mat(opt.color || 0x8a5a3a, { rough: 0.62 });
    var z = HD;
    MV.rbox(g, 1.0, 1.5, 0.1, 0.03, null, 0, 0.82, z + 0.02, { material: trimMat() });
    MV.rbox(g, 0.82, 1.34, 0.07, 0.02, null, 0, 0.76, z + 0.06, { material: doorCol });
    MV.sph(g, 0.035, null, 0.28, 0.72, z + 0.12, { material: MV.mat(0xd8b062, { metal: 0.6, rough: 0.4 }), wseg: 6, hseg: 5 });
    MV.rbox(g, 1.2, 0.06, 0.5, 0.02, null, 0, 1.62, z + 0.2, { material: MV.mat(0xb0664a, { rough: 0.7 }), rx: -0.16 });
    MV.box(g, 0.07, 0.07, 0.12, null, 0.62, 1.42, z + 0.1, { material: MV.mat(0xfff4d5, { emissive: 0xffca6e, emissiveIntensity: 1.3, rough: 0.35 }) });
    MV.box(g, 1.1, 0.06, 0.24, null, 0, 0.14, z + 0.14, { material: MV.mat(PAL.stoneLight, { rough: 0.9 }) });
    MV.rbox(g, 1.3, 0.11, 0.5, 0.03, null, 0, 0.08, z + 0.45, { material: MV.mat(0xe6d6b4, { rough: 0.92 }) });
    MV.box(g, 0.86, 0.02, 0.34, null, 0, 0.15, z + 0.44, { material: MV.mat(0xc4744e, { rough: 0.95 }), shadow: false });
    // 현관 앞 화분
    MV.cyl(g, 0.17, 0.14, 0.26, 0xb06a48, -0.86, 0.13, z + 0.42, { seg: 10, material: MV.mat(0xb06a48, { rough: 0.9 }) });
    MV.sph(g, 0.2, 0x6fb85f, -0.86, 0.36, z + 0.42, { wseg: 7, hseg: 5 });
  }

  // 공통 마당 — 기단·현관 길·화단·우편함·울타리
  function yard(g, o) {
    MV.rbox(g, 3.9, 0.14, 3.3, 0.04, null, 0, 0.07, 0, { material: stoneMat() });
    MV.box(g, 3.6, 0.1, 3.0, null, 0, 0.16, 0, { material: MV.mat(PAL.stoneLight, { rough: 0.9 }) });
    // 현관으로 오는 길
    MV.ribbon(g, [[0, 1.9], [0, 2.7], [0, 3.4]], 0.3, 0.03, 0xefddb6, { rough: 0.97 });
    // 화단
    MV.box(g, 1.1, 0.08, 0.5, null, -1.15, 0.06, 1.98, { material: MV.mat(0x8f6b4a, { rough: 0.95 }) });
    MV.flowers(g, -1.15, 1.98, 0.42, 9, [0xff9db5, 0xffd166, 0xfff3e2], o.seed || 1);
    // 우편함
    MV.cyl(g, 0.03, 0.04, 0.62, 0x7f5a38, 1.28, 0.31, 2.2, { seg: 6, material: MV.mat(0x7f5a38, { rough: 0.9 }) });
    MV.rbox(g, 0.24, 0.17, 0.16, 0.02, null, 1.28, 0.66, 2.2, { material: MV.mat(o.color || 0xf4826a, { rough: 0.6 }) });
    MV.box(g, 0.02, 0.1, 0.02, null, 1.4, 0.8, 2.2, { material: MV.mat(0xe05a4a, { rough: 0.6 }), shadow: false });
    // 집 표찰
    MV.rbox(g, 0.34, 0.14, 0.02, 0.01, null, 0, 1.18, HD + 0.1, { material: MV.mat(0xfff8ec, { rough: 0.6 }) });
    // 덤불
    MV.bush(g, 1.62, 1.9, 0.6, 0x6fb85f);
    MV.bush(g, -1.55, 2.5, 0.55, 0x5fae55);
  }

  // ---------------------------------------------------------------- 0 아담 오두막
  function hut(g, o) {
    var wall = MV.mat(PAL.wallWarm, { rough: 0.9 });
    MV.cyl(g, 1.65, 1.72, 1.35, null, 0, 0.84, 0, { material: wall, seg: 18 });
    MV.cyl(g, 1.7, 1.7, 0.12, null, 0, 1.5, 0, { material: MV.mat(PAL.wood, { rough: 0.85 }), seg: 18 });
    // 짚 지붕 — 원뿔 + 단
    MV.cone(g, 2.28, 1.35, null, 0, 2.15, 0, { material: MV.mat(0xc9a24a, { rough: 0.95, flat: true }), seg: 14 });
    MV.cyl(g, 2.1, 2.16, 0.16, null, 0, 1.6, 0, { material: MV.mat(0xb08a3c, { rough: 0.95 }), seg: 14 });
    MV.cyl(g, 0.1, 0.12, 0.22, null, 0, 2.9, 0, { material: MV.mat(0x8a6a3a, { rough: 0.9 }), seg: 8 });
    // 굴뚝
    MV.cyl(g, 0.16, 0.19, 0.9, null, -0.95, 2.05, -0.35, { material: MV.mat(0xb9775c, { rough: 0.9 }), seg: 9 });
    MV.box(g, 0.42, 0.07, 0.42, null, -0.95, 2.53, -0.35, { material: MV.mat(0xd8c8b0, { rough: 0.85 }) });
    // 둥근 창
    var cw = new T.Mesh(new T.CircleGeometry(0.3, 18), glassMat());
    cw.position.set(0.95, 1.0, 1.42); cw.rotation.y = 0.45;
    g.add(cw);
    var wf = new T.Mesh(new T.TorusGeometry(0.32, 0.05, 6, 20), trimMat());
    wf.position.set(0.95, 1.0, 1.44); wf.rotation.y = 0.45;
    g.add(wf);
    door(g, o);
  }

  // ---------------------------------------------------------------- 1 박공 기와집
  function gable(g, o) {
    var wall = MV.mat(PAL.wall, { rough: 0.9 });
    MV.box(g, HW * 2, 1.35, HD * 2, null, 0, 0.84, 0, { material: wall });
    MV.box(g, HW * 2 + 0.06, 0.08, HD * 2 + 0.06, null, 0, 1.52, 0, { material: trimMat() });
    // 박공지붕
    var eavesY = 1.53, ridgeY = 2.42, halfD = HD + 0.35;
    var pitch = Math.atan2(ridgeY - eavesY, halfD);
    var slopeLen = Math.hypot(halfD, ridgeY - eavesY);
    var roof = MV.mat(ROOF[(o.seed || 0) % ROOF.length], { rough: 0.72 });
    var roofDark = MV.mat(new T.Color(ROOF[(o.seed || 0) % ROOF.length]).multiplyScalar(0.9), { rough: 0.7 });
    [-1, 1].forEach(function (s) {
      MV.rbox(g, HW * 2 + 0.5, 0.09, slopeLen + 0.1, 0.02, null, 0, (eavesY + ridgeY) / 2, s * halfD / 2,
        { material: roof, rx: s * pitch });
      var tiles = [];
      for (var r = 0; r < 5; r++) {
        for (var c = 0; c < 12; c++) {
          var u = (r + 0.5) / 5;
          tiles.push({ x: -HW + 0.15 + c * 0.31, y: eavesY + (ridgeY - eavesY) * u + 0.06, z: s * halfD * (1 - u), rx: s * pitch });
        }
      }
      MV.inst(g, MV.boxGeo(0.28, 0.03, 0.3), roofDark, tiles, { shadow: false });
    });
    MV.box(g, HW * 2 + 0.54, 0.12, 0.18, null, 0, ridgeY + 0.04, 0, { material: roofDark });
    // 박공벽
    [-1, 1].forEach(function (s) {
      var sh = new T.Shape();
      sh.moveTo(-halfD, 0); sh.lineTo(halfD, 0); sh.lineTo(0, ridgeY - eavesY); sh.lineTo(-halfD, 0);
      var m = new T.Mesh(new T.ExtrudeGeometry(sh, { depth: 0.08, bevelEnabled: false }), wall);
      m.rotation.y = Math.PI / 2;
      m.position.set(s * (HW - 0.02), eavesY, 0);
      m.castShadow = true; m.receiveShadow = true;
      g.add(m);
    });
    MV.cyl(g, 0.15, 0.17, 0.8, null, -1.05, 2.15, -0.55, { material: MV.mat(0xb9775c, { rough: 0.9 }), seg: 9 });
    MV.box(g, 0.4, 0.06, 0.4, null, -1.05, 2.58, -0.55, { material: MV.mat(0xd8c8b0, { rough: 0.85 }) });
    win(g, -1.05, 1.02, HD + 0.02, 0.76, 0.66, 0, true);
    win(g, 1.05, 1.02, HD + 0.02, 0.76, 0.66, 0, true);
    win(g, HW + 0.01, 1.0, -0.2, 0.54, 0.5, Math.PI / 2, false);
    door(g, o);
  }

  // ---------------------------------------------------------------- 2 다락방 2층집
  function attic(g, o) {
    var wall = MV.mat(PAL.wall, { rough: 0.9 });
    MV.box(g, HW * 2, 2.45, HD * 2, null, 0, 1.38, 0, { material: wall });
    MV.box(g, HW * 2 + 0.05, 0.07, HD * 2 + 0.05, null, 0, 1.52, 0, { material: trimMat() });
    MV.box(g, HW * 2 + 0.05, 0.07, HD * 2 + 0.05, null, 0, 2.62, 0, { material: trimMat() });
    // 가파른 박공
    var eavesY = 2.62, ridgeY = 3.62, halfD = HD + 0.3;
    var pitch = Math.atan2(ridgeY - eavesY, halfD);
    var slopeLen = Math.hypot(halfD, ridgeY - eavesY);
    var roof = MV.mat(ROOF[(o.seed || 0) % ROOF.length], { rough: 0.72 });
    [-1, 1].forEach(function (s) {
      MV.rbox(g, HW * 2 + 0.44, 0.09, slopeLen + 0.1, 0.02, null, 0, (eavesY + ridgeY) / 2, s * halfD / 2,
        { material: roof, rx: s * pitch });
    });
    MV.box(g, HW * 2 + 0.48, 0.11, 0.16, null, 0, ridgeY + 0.04, 0, { material: MV.mat(0x8f5a44, { rough: 0.75 }) });
    // 다락 창(작은 박공창)
    MV.box(g, 0.62, 0.62, 0.62, null, 0, 2.98, HD - 0.1, { material: wall });
    win(g, 0, 2.98, HD + 0.24, 0.34, 0.34, 0, false);
    // 2층 창 + 난간
    [-1.05, 1.05].forEach(function (x) { win(g, x, 1.98, HD + 0.02, 0.66, 0.56, 0, true); });
    MV.box(g, HW * 2, 0.06, 0.07, null, 0, 1.66, HD + 0.06, { material: MV.mat(0x8a6642, { rough: 0.9 }), shadow: false });
    // 굴뚝
    MV.cyl(g, 0.14, 0.16, 1.0, null, -1.15, 3.1, -0.5, { material: MV.mat(0xb9775c, { rough: 0.9 }), seg: 9 });
    door(g, o);
    win(g, -1.0, 0.98, HD + 0.02, 0.6, 0.56, 0, true);
  }

  // ---------------------------------------------------------------- 3 테라스 하우스
  function terrace(g, o) {
    var wall = MV.mat(PAL.wall, { rough: 0.9 });
    MV.box(g, HW * 2, 1.85, HD * 2 - 0.5, null, 0, 1.09, -0.25, { material: wall });
    // 얕은 외쪽지붕
    MV.rbox(g, HW * 2 + 0.7, 0.1, HD * 2 + 0.5, 0.02, null, 0.1, 2.06, -0.15, { material: MV.mat(ROOF[(o.seed || 0) % ROOF.length], { rough: 0.72 }), rz: 0.06 });
    MV.box(g, HW * 2 + 0.7, 0.14, 0.12, null, 0.1, 2.1, HD - 0.3, { material: trimMat() });
    // 테라스 데크
    MV.box(g, HW * 2 - 0.3, 0.1, 1.0, null, 0, 0.2, HD - 0.4, { material: MV.mat(0xc9a276, { rough: 0.9 }) });
    [-1, 0, 1].forEach(function (k) {
      MV.box(g, 0.05, 0.55, 0.05, null, k * 1.3, 0.5, HD + 0.02, { material: MV.mat(0xf6ecd8, { rough: 0.85 }), shadow: false });
    });
    MV.box(g, HW * 2 - 0.3, 0.05, 0.05, null, 0, 0.78, HD + 0.02, { material: MV.mat(0xf6ecd8, { rough: 0.85 }), shadow: false });
    // 파고라 기둥
    [-1.5, 1.5].forEach(function (x) {
      MV.cyl(g, 0.05, 0.06, 1.9, null, x, 1.0, HD - 0.15, { material: MV.mat(0x8a6642, { rough: 0.9 }), seg: 6 });
    });
    MV.box(g, 3.3, 0.07, 0.9, null, 0, 1.92, HD - 0.15, { material: MV.mat(0x9a7448, { rough: 0.9 }) });
    // 큰 창
    win(g, 0.85, 1.1, HD - 0.24, 1.1, 0.9, 0, false);
    win(g, HW + 0.01, 1.1, -0.4, 0.9, 0.8, Math.PI / 2, true);
    door(g, o);
  }

  // ---------------------------------------------------------------- 4 유리 온실집
  function greenhouse(g, o) {
    var frame = MV.mat(0xf7f4ea, { rough: 0.5, metal: 0.3 });
    MV.box(g, HW * 2 - 0.2, 0.18, HD * 2 - 0.2, null, 0, 0.2, 0, { material: MV.mat(PAL.stoneLight, { rough: 0.9 }) });
    // 유리벽
    var gm = new T.MeshStandardMaterial({ color: 0xbfe6ea, roughness: 0.06, metalness: 0.1, transparent: true, opacity: 0.45 });
    var gh = 1.7;
    MV.box(g, HW * 2, gh, HD * 2, null, 0, 0.29 + gh / 2, 0, { material: gm, shadow: false });
    // 기둥 격자
    [-HW, -HW / 2, 0, HW / 2, HW].forEach(function (x) {
      MV.box(g, 0.06, gh, 0.06, null, x, 0.29 + gh / 2, HD, { material: frame, shadow: false });
      MV.box(g, 0.06, gh, 0.06, null, x, 0.29 + gh / 2, -HD, { material: frame, shadow: false });
    });
    MV.box(g, HW * 2, 0.06, 0.06, null, 0, 0.29 + gh, HD, { material: frame, shadow: false });
    // 유리 지붕(맞배)
    var pitch = 0.42;
    [-1, 1].forEach(function (s) {
      var m = new T.Mesh(new T.BoxGeometry(HW * 2, 0.05, 1.75), gm);
      m.position.set(0, 2.34, s * 0.72);
      m.rotation.x = s * pitch;
      g.add(m);
      MV.box(g, HW * 2, 0.05, 0.05, null, 0, 2.34, s * 1.45, { material: frame, shadow: false });
    });
    MV.box(g, HW * 2 + 0.1, 0.07, 0.1, null, 0, 2.63, 0, { material: frame });
    // 안쪽 화초
    for (var i = 0; i < 5; i++) {
      var x = -1.2 + i * 0.6;
      MV.cyl(g, 0.13, 0.11, 0.2, 0xb06a48, x, 0.36, -0.6 + (i % 2) * 0.5, { seg: 8, material: MV.mat(0xb06a48, { rough: 0.9 }) });
      MV.sph(g, 0.17, [0x6fb85f, 0x5fae55, 0x8fd6b4][i % 3], x, 0.55, -0.6 + (i % 2) * 0.5, { wseg: 6, hseg: 5 });
    }
    // 유리문
    MV.box(g, 0.9, 1.55, 0.04, null, 0, 1.06, HD + 0.01, { material: frame, shadow: false });
    MV.box(g, 0.78, 1.45, 0.03, null, 0, 1.05, HD + 0.04, { material: gm, shadow: false });
    MV.box(g, 0.04, 1.45, 0.05, null, 0, 1.05, HD + 0.05, { material: frame, shadow: false });
    MV.rbox(g, 1.4, 0.06, 0.5, 0.02, null, 0, 1.9, HD + 0.2, { material: frame, rx: -0.14 });
    MV.bush(g, 1.6, 1.8, 0.55, 0x6fb85f);
  }

  // ---------------------------------------------------------------- 5 통나무 산장
  function cabin(g, o) {
    var log = MV.mat(0xa9774d, { rough: 0.92 });
    var logDark = MV.mat(0x8a5f3a, { rough: 0.92 });
    var panels = [];
    for (var r = 0; r < 8; r++) {
      var y = 0.28 + r * 0.17;
      MV.cyl(g, 0.09, 0.09, HW * 2 + 0.2, null, 0, y, HD, { material: r % 2 ? log : logDark, seg: 7, rz: Math.PI / 2, shadow: false });
      MV.cyl(g, 0.09, 0.09, HW * 2 + 0.2, null, 0, y, -HD, { material: r % 2 ? logDark : log, seg: 7, rz: Math.PI / 2, shadow: false });
      panels.push({ x: -HW, y: y, z: 0 }, { x: HW, y: y, z: 0 });
    }
    panels.forEach(function (p, i) {
      MV.cyl(g, 0.09, 0.09, HD * 2, null, p.x, p.y, p.z, { material: i % 2 ? log : logDark, seg: 7, rx: Math.PI / 2, shadow: false });
    });
    // 채운 벽
    MV.box(g, HW * 2 - 0.1, 1.4, HD * 2 - 0.1, null, 0, 0.99, 0, { material: MV.mat(0xd8c9ae, { rough: 0.93 }) });
    // 넓은 박공지붕
    var eavesY = 1.72, ridgeY = 2.36, halfD = HD + 0.5;
    var pitch = Math.atan2(ridgeY - eavesY, halfD);
    var roof = MV.mat(0x6f5237, { rough: 0.85 });
    [-1, 1].forEach(function (s) {
      MV.rbox(g, HW * 2 + 0.8, 0.12, Math.hypot(halfD, ridgeY - eavesY), 0.02, null, 0, (eavesY + ridgeY) / 2, s * halfD / 2,
        { material: roof, rx: s * pitch });
    });
    MV.box(g, HW * 2 + 0.84, 0.12, 0.18, null, 0, ridgeY + 0.03, 0, { material: MV.mat(0x5a412c, { rough: 0.9 }) });
    // 돌 굴뚝
    MV.box(g, 0.52, 1.5, 0.52, null, -1.2, 2.2, -0.5, { material: MV.mat(0x9a938a, { rough: 0.95 }) });
    MV.box(g, 0.6, 0.1, 0.6, null, -1.2, 3.0, -0.5, { material: MV.mat(0xb5aea3, { rough: 0.9 }) });
    win(g, -0.95, 1.0, HD + 0.02, 0.58, 0.52, 0, true);
    win(g, 1.05, 1.0, HD + 0.02, 0.58, 0.52, 0, true);
    // 덧창
    [-1.4, 1.5].forEach(function (x) {
      MV.box(g, 0.16, 0.56, 0.05, null, x, 1.0, HD + 0.07, { material: MV.mat(0x6f5237, { rough: 0.9 }), shadow: false });
    });
    door(g, { color: 0x7f5a38 });
  }

  // ---------------------------------------------------------------- 6 돔 하우스
  function domeHouse(g, o) {
    var base = MV.mat(0xf0e8d6, { rough: 0.85 });
    MV.cyl(g, 1.62, 1.7, 0.9, null, 0, 0.6, 0, { material: base, seg: 24 });
    var dome = new T.Mesh(new T.SphereGeometry(1.62, 16, 9, 0, Math.PI * 2, 0, Math.PI / 2),
      MV.mat(ROOF[(o.seed || 0) % ROOF.length], { rough: 0.62 }));
    dome.position.y = 1.02;
    dome.castShadow = true; dome.receiveShadow = true;
    g.add(dome);
    MV.cyl(g, 1.64, 1.64, 0.1, null, 0, 1.0, 0, { material: trimMat(), seg: 24 });
    // 꼭지
    MV.cyl(g, 0.06, 0.09, 0.3, null, 0, 2.76, 0, { material: MV.mat(0xd8b062, { metal: 0.5, rough: 0.4 }), seg: 8 });
    MV.sph(g, 0.11, null, 0, 2.94, 0, { material: MV.mat(0xffd166, { metal: 0.6, rough: 0.3 }) });
    // 둥근 창 3
    [[0.55, 0.55], [-0.9, 0.35], [0.2, -0.85]].forEach(function (p) {
      var cw = new T.Mesh(new T.CircleGeometry(0.22, 16), glassMat());
      var rr = Math.hypot(p[0], p[1]);
      cw.position.set(p[0], 1.55, p[1] + Math.sqrt(Math.max(0.01, 1.62 * 1.62 - rr * rr)) * 0.0 + 0);
      cw.lookAt(new T.Vector3(p[0] * 3, 1.55, p[1] * 3));
      g.add(cw);
      var fr = new T.Mesh(new T.TorusGeometry(0.24, 0.04, 6, 18), trimMat());
      fr.position.copy(cw.position);
      fr.lookAt(new T.Vector3(p[0] * 3, 1.55, p[1] * 3));
      g.add(fr);
    });
    // 아치 문
    MV.box(g, 1.0, 1.3, 0.16, null, 0, 0.75, HD - 0.14, { material: trimMat() });
    MV.box(g, 0.8, 1.2, 0.1, null, 0, 0.72, HD - 0.06, { material: MV.mat(0x8a5a3a, { rough: 0.62 }) });
    var arch = new T.Mesh(new T.CircleGeometry(0.4, 16, 0, Math.PI), MV.mat(0x8a5a3a, { rough: 0.62 }));
    arch.position.set(0, 1.32, HD - 0.06);
    g.add(arch);
    MV.bush(g, 1.45, 1.75, 0.6, 0x6fb85f);
  }

  // ---------------------------------------------------------------- 7 모던 큐브
  function cube(g, o) {
    var wall = MV.mat(0xf2efe8, { rough: 0.6 });
    var dark = MV.mat(0x4c545c, { rough: 0.5, metal: 0.2 });
    MV.box(g, HW * 2 + 0.1, 2.1, HD * 2, null, 0, 1.2, 0, { material: wall });
    MV.box(g, HW * 2 + 0.2, 0.14, HD * 2 + 0.2, null, 0, 2.3, 0, { material: MV.mat(0xdcd8cd, { rough: 0.8 }) });
    // 큰 유리 띠
    MV.box(g, HW * 2 - 0.3, 0.82, 0.05, null, 0, 1.62, HD + 0.01, { material: glassMat(), shadow: false });
    MV.box(g, HW * 2 - 0.3, 0.06, 0.08, null, 0, 2.05, HD + 0.02, { material: dark });
    MV.box(g, 0.06, 0.86, 0.08, null, -0.6, 1.62, HD + 0.02, { material: dark });
    MV.box(g, 0.06, 0.86, 0.08, null, 0.9, 1.62, HD + 0.02, { material: dark });
    MV.box(g, HW + 0.01, 0.8, 0.05, null, HW, 1.6, -0.1, { material: glassMat(), shadow: false, ry: Math.PI / 2 });
    // 처마 캐노피
    MV.box(g, 2.0, 0.08, 0.8, null, 0.2, 2.16, HD + 0.28, { material: dark });
    // 옥상 정원 + 태양광
    MV.box(g, HW * 2 - 0.4, 0.18, 0.6, null, -0.2, 2.44, -0.7, { material: MV.mat(0x8f6b4a, { rough: 0.95 }) });
    MV.bush(g, -1.0, -0.7, 0.5, 0x6fb85f);
    MV.bush(g, -0.2, -0.7, 0.42, 0x5fae55);
    MV.box(g, 1.3, 0.05, 0.7, null, 0.85, 2.45, -0.55, { material: MV.mat(0x2f4a6a, { metal: 0.5, rough: 0.3 }), rz: -0.12 });
    // 문
    MV.box(g, 0.95, 1.55, 0.08, null, -1.0, 0.86, HD + 0.03, { material: dark });
    MV.cyl(g, 0.03, 0.03, 0.22, null, -0.72, 0.9, HD + 0.08, { r: 0, seg: 6, rx: Math.PI / 2, material: MV.mat(0xd8b062, { metal: 0.6, rough: 0.4 }) });
    MV.cyl(g, 0.14, 0.12, 0.3, 0xb06a48, 1.2, 0.15, HD + 0.5, { seg: 8, material: MV.mat(0xb06a48, { rough: 0.9 }) });
  }

  // ---------------------------------------------------------------- 8 한옥 처마집
  function hanok(g, o) {
    var wood = MV.mat(0x8a5f3a, { rough: 0.85 });
    var wallP = MV.mat(0xf6efe0, { rough: 0.9 });
    // 기단
    MV.box(g, HW * 2 + 0.3, 0.24, HD * 2 + 0.4, null, 0, 0.12, 0, { material: MV.mat(0xc9bfa8, { rough: 0.95 }) });
    // 벽체
    MV.box(g, HW * 2 - 0.4, 1.2, HD * 2 - 0.4, null, 0, 0.85, -0.05, { material: wallP });
    // 기둥
    [-1.5, -0.5, 0.5, 1.5].forEach(function (x) {
      MV.cyl(g, 0.07, 0.08, 1.35, null, x, 0.86, HD - 0.2, { material: wood, seg: 7 });
      MV.cyl(g, 0.07, 0.08, 1.35, null, x, 0.86, -HD + 0.2, { material: wood, seg: 7 });
    });
    // 지붕 — 넓게 뻗은 처마 두 장
    var roofC = MV.mat(0x5f6b74, { rough: 0.8 });
    [-1, 1].forEach(function (s) {
      var m = new T.Mesh(new T.BoxGeometry(HW * 2 + 1.3, 0.1, 1.85), roofC);
      m.position.set(0, 1.72, s * 0.78);
      m.rotation.x = s * 0.3;
      m.castShadow = true; m.receiveShadow = true;
      g.add(m);
      // 처마 끝 들림
      var eave = new T.Mesh(new T.CylinderGeometry(0.09, 0.09, HW * 2 + 1.3, 6), MV.mat(0x4a545c, { rough: 0.8 }));
      eave.rotation.z = Math.PI / 2;
      eave.position.set(0, 1.48, s * 1.66);
      g.add(eave);
    });
    MV.box(g, HW * 2 + 1.4, 0.14, 0.16, null, 0, 2.2, 0, { material: MV.mat(0x4a545c, { rough: 0.8 }) });
    // 마루
    MV.box(g, 1.6, 0.1, 0.9, null, 0.55, 0.34, HD + 0.1, { material: MV.mat(0xb98a62, { rough: 0.9 }) });
    // 창호
    [-0.85, 0.85].forEach(function (x) {
      MV.box(g, 0.7, 0.66, 0.05, null, x, 1.0, HD - 0.16, { material: MV.mat(0xe8dcc0, { rough: 0.9 }), shadow: false });
      for (var i = 0; i < 3; i++) MV.box(g, 0.03, 0.66, 0.06, null, x - 0.22 + i * 0.22, 1.0, HD - 0.13, { material: wood, shadow: false });
    });
    door(g, { color: 0x9a6b45 });
    MV.bush(g, -1.5, 1.9, 0.55, 0x5fae55);
  }

  // ---------------------------------------------------------------- 9 시계탑 저택
  function tower(g, o) {
    var wall = MV.mat(0xf1e7d2, { rough: 0.88 });
    var stone = MV.mat(0xcfc4ae, { rough: 0.92 });
    MV.box(g, HW * 2 + 0.1, 1.8, HD * 2, null, 0, 1.05, 0, { material: wall });
    MV.box(g, HW * 2 + 0.2, 0.12, HD * 2 + 0.2, null, 0, 1.98, 0, { material: stone });
    // 탑
    MV.box(g, 1.15, 3.3, 1.15, null, 0.85, 1.65, -0.6, { material: wall });
    MV.box(g, 1.3, 0.14, 1.3, null, 0.85, 3.32, -0.6, { material: stone });
    // 시계
    var face = new T.Mesh(new T.CircleGeometry(0.34, 20), MV.mat(0xfffaf0, { rough: 0.6 }));
    face.position.set(0.85, 2.85, -0.02);
    g.add(face);
    var fr = new T.Mesh(new T.TorusGeometry(0.36, 0.045, 6, 22), MV.mat(0xd8b062, { metal: 0.6, rough: 0.35 }));
    fr.position.set(0.85, 2.85, -0.01);
    g.add(fr);
    MV.box(g, 0.035, 0.24, 0.02, null, 0.85, 2.95, 0.02, { material: MV.mat(0x3a3a3a, { rough: 0.6 }), shadow: false });
    MV.box(g, 0.18, 0.03, 0.02, null, 0.91, 2.85, 0.02, { material: MV.mat(0x3a3a3a, { rough: 0.6 }), shadow: false });
    // 뾰족 지붕
    MV.cone(g, 1.05, 1.5, null, 0.85, 4.2, -0.6, { material: MV.mat(0x6f8fb8, { rough: 0.7 }), seg: 8 });
    MV.sph(g, 0.09, null, 0.85, 5.0, -0.6, { material: MV.mat(0xffd166, { metal: 0.6, rough: 0.3 }) });
    // 본채 지붕 — 낮은 박공
    var eavesY = 2.02, ridgeY = 2.55, halfD = HD + 0.25;
    var pitch = Math.atan2(ridgeY - eavesY, halfD);
    var roof = MV.mat(ROOF[(o.seed || 0) % ROOF.length], { rough: 0.72 });
    [-1, 1].forEach(function (s) {
      MV.rbox(g, HW * 2 + 0.4, 0.09, Math.hypot(halfD, ridgeY - eavesY), 0.02, null, 0, (eavesY + ridgeY) / 2, s * halfD / 2,
        { material: roof, rx: s * pitch });
    });
    win(g, -1.0, 1.1, HD + 0.02, 0.7, 0.6, 0, true);
    // 탑 창
    win(g, 0.85, 1.9, HD - 0.6 + 0.58, 0.3, 0.5, 0, false);
    door(g, o);
  }

  // ================================================================ v4.1.6 새 집 10종
  //  기존 10종(0..9)에 10가지를 더해 **모두 20종**. econ::HOUSE_STYLES 와 순서까지 1:1 로 맞춘다.

  // ---------------------------------------------------------------- 10 초가집 (짚지붕)
  function thatch(g, o) {
    var wall = MV.mat(PAL.stoneLight, { rough: 0.93 });
    MV.box(g, HW * 2, 1.45, HD * 2, null, 0, 0.89, 0, { material: wall });
    MV.box(g, HW * 2 + 0.08, 0.1, HD * 2 + 0.08, null, 0, 1.6, 0, { material: MV.mat(PAL.wood, { rough: 0.88 }) });
    // 두툼한 짚지붕 — 넓게 내민 원추형
    var thatch = MV.mat(0xcaa854, { flat: true, rough: 0.98 });
    MV.box(g, HW * 2 + 0.9, 0.34, HD * 2 + 0.9, null, 0, 1.78, 0, { material: thatch, rx: 0.02 });
    MV.box(g, HW * 2 + 0.5, 0.42, HD * 2 + 0.5, null, 0, 2.06, 0, { material: MV.mat(0xb8933f, { flat: true, rough: 0.98 }) });
    MV.box(g, 1.0, 0.34, HD * 2 - 0.3, null, 0, 2.32, 0, { material: thatch, rz: 0.02 });
    // 지붕을 묶은 나무 막대
    [-1.2, 0, 1.2].forEach(function (x) {
      MV.box(g, 0.09, 0.09, HD * 2 + 1.0, null, x, 1.95, 0, { material: MV.mat(0x8a6a3a, { rough: 0.9 }), shadow: false });
    });
    MV.cyl(g, 0.14, 0.17, 0.7, null, -1.0, 2.3, -0.6, { material: MV.mat(0xb9775c, { rough: 0.9 }), seg: 9 });
    win(g, -1.0, 1.02, HD + 0.02, 0.58, 0.5, 0, true);
    win(g, 1.02, 1.02, HD + 0.02, 0.58, 0.5, 0, true);
    door(g, o);
  }

  // ---------------------------------------------------------------- 11 벽돌 2층집
  function brick(g, o) {
    var bricks = MV.mat(0xb0604a, { rough: 0.94 });
    var mortar = MV.mat(0xe2d6c4, { rough: 0.9 });
    MV.box(g, HW * 2, 2.55, HD * 2, null, 0, 1.43, 0, { material: bricks });
    // 벽돌 줄눈
    for (var r = 0; r < 9; r++) {
      MV.box(g, HW * 2 + 0.01, 0.03, HD * 2 + 0.01, null, 0, 0.35 + r * 0.27, 0, { material: mortar, shadow: false });
    }
    // 납작한 지붕 + 난간
    MV.box(g, HW * 2 + 0.3, 0.16, HD * 2 + 0.3, null, 0, 2.79, 0, { material: MV.mat(0x8f8a80, { rough: 0.92 }) });
    MV.box(g, HW * 2 + 0.26, 0.3, 0.1, null, 0, 3.0, HD + 0.1, { material: mortar });
    MV.box(g, 0.1, 0.3, HD * 2 + 0.26, null, HW + 0.08, 3.0, 0, { material: mortar });
    // 2층 창 3개 · 1층 창
    [-1.1, 0, 1.1].forEach(function (x) { win(g, x, 2.05, HD + 0.02, 0.5, 0.62, 0, false); });
    win(g, -1.05, 1.05, HD + 0.02, 0.62, 0.62, 0, true);
    win(g, HW + 0.01, 2.0, -0.3, 0.5, 0.6, Math.PI / 2, false);
    MV.cyl(g, 0.14, 0.16, 0.9, null, 1.1, 2.9, -0.7, { material: MV.mat(0x8a6a5a, { rough: 0.92 }), seg: 8 });
    door(g, o);
  }

  // ---------------------------------------------------------------- 12 북유럽 빨간집
  function nordic(g, o) {
    var red = MV.mat(0xb8463a, { rough: 0.88 });
    MV.box(g, HW * 2, 1.6, HD * 2, null, 0, 0.96, 0, { material: red });
    // 흰 모서리 기둥
    [[-HW, HD], [HW, HD], [-HW, -HD], [HW, -HD]].forEach(function (c) {
      MV.box(g, 0.14, 1.62, 0.14, null, c[0], 0.96, c[1], { material: trimMat(), shadow: false });
    });
    // 가파른 박공 + 흰 용마루
    var eavesY = 1.76, ridgeY = 3.1, halfD = HD + 0.3;
    var pitch = Math.atan2(ridgeY - eavesY, halfD);
    var slope = Math.hypot(halfD, ridgeY - eavesY);
    [-1, 1].forEach(function (s) {
      MV.rbox(g, HW * 2 + 0.5, 0.1, slope + 0.08, 0.02, null, 0, (eavesY + ridgeY) / 2, s * halfD / 2,
        { material: MV.mat(0x4a5560, { rough: 0.8 }), rx: s * pitch });
    });
    MV.box(g, HW * 2 + 0.54, 0.1, 0.16, null, 0, ridgeY + 0.03, 0, { material: trimMat() });
    [-1, 1].forEach(function (s) {
      var sh = new T.Shape();
      sh.moveTo(-halfD, 0); sh.lineTo(halfD, 0); sh.lineTo(0, ridgeY - eavesY); sh.lineTo(-halfD, 0);
      var m = new T.Mesh(new T.ExtrudeGeometry(sh, { depth: 0.06, bevelEnabled: false }), red);
      m.rotation.y = Math.PI / 2; m.position.set(s * (HW - 0.02), eavesY, 0);
      m.castShadow = true; m.receiveShadow = true; g.add(m);
    });
    win(g, -1.0, 1.0, HD + 0.02, 0.6, 0.56, 0, true);
    win(g, 1.0, 1.0, HD + 0.02, 0.6, 0.56, 0, true);
    win(g, 0, 2.4, HD + 0.24, 0.4, 0.4, 0, false);
    door(g, o);
  }

  // ---------------------------------------------------------------- 13 검은 박공집 (모던)
  function blackGable(g, o) {
    var dark = MV.mat(0x3a3f45, { rough: 0.85 });
    MV.box(g, HW * 2, 1.5, HD * 2, null, 0, 0.91, 0, { material: MV.mat(0xe6e2d6, { rough: 0.9 }) });
    // 큰 박공 하나로 덮은 지붕 — 처마가 깊다
    var eavesY = 1.0, ridgeY = 3.0, halfD = HD + 0.6;
    var pitch = Math.atan2(ridgeY - eavesY, halfD);
    var slope = Math.hypot(halfD, ridgeY - eavesY);
    [-1, 1].forEach(function (s) {
      var m = new T.Mesh(new T.BoxGeometry(HW * 2 + 1.0, 0.12, slope), dark);
      m.position.set(0, (eavesY + ridgeY) / 2, s * halfD / 2);
      m.rotation.x = s * pitch;
      m.castShadow = true; m.receiveShadow = true; g.add(m);
    });
    [-1, 1].forEach(function (s) {
      var sh = new T.Shape();
      sh.moveTo(-halfD, 0); sh.lineTo(halfD, 0); sh.lineTo(0, ridgeY - eavesY); sh.lineTo(-halfD, 0);
      var m = new T.Mesh(new T.ExtrudeGeometry(sh, { depth: 0.4, bevelEnabled: false }), dark);
      m.rotation.y = Math.PI / 2; m.position.set(s * (HW - 0.4), eavesY, 0);
      m.castShadow = true; m.receiveShadow = true; g.add(m);
    });
    // 큰 유리면
    MV.box(g, 1.5, 1.1, 0.05, null, -0.7, 0.95, HD + 0.03, { material: glassMat(), shadow: false });
    MV.box(g, 1.6, 0.06, 0.09, null, -0.7, 1.52, HD + 0.05, { material: dark, shadow: false });
    MV.box(g, 1.6, 0.06, 0.09, null, -0.7, 0.38, HD + 0.05, { material: dark, shadow: false });
    MV.box(g, 0.05, 1.2, 0.09, null, -0.7, 0.95, HD + 0.05, { material: dark, shadow: false });
    // 조명
    MV.box(g, 0.16, 0.05, 0.4, null, 1.2, 1.6, HD + 0.3, { material: MV.mat(0xfff4d5, { emissive: 0xffca6e, emissiveIntensity: 1.1, rough: 0.4 }), shadow: false });
    MV.bush(g, -1.55, 1.95, 0.75, 0x5f9a52);
    MV.bush(g, 1.5, 2.05, 0.6, 0x6fb85f);
    door(g, { color: 0x2b3138 });
  }

  // ---------------------------------------------------------------- 14 파란 지붕집
  function blueRoof(g, o) {
    var wall = MV.mat(0xf2ead6, { rough: 0.9 });
    MV.box(g, HW * 2, 1.45, HD * 2, null, 0, 0.89, 0, { material: wall });
    MV.box(g, HW * 2 + 0.06, 0.08, HD * 2 + 0.06, null, 0, 1.56, 0, { material: trimMat() });
    var eavesY = 1.6, ridgeY = 2.6, halfD = HD + 0.42;
    var pitch = Math.atan2(ridgeY - eavesY, halfD);
    var slope = Math.hypot(halfD, ridgeY - eavesY);
    var blue = MV.mat(0x4a7ab0, { rough: 0.7 });
    [-1, 1].forEach(function (s) {
      MV.rbox(g, HW * 2 + 0.6, 0.1, slope + 0.08, 0.02, null, 0, (eavesY + ridgeY) / 2, s * halfD / 2,
        { material: blue, rx: s * pitch });
      // 물매 줄
      for (var k = 0; k < 3; k++) {
        MV.box(g, HW * 2 + 0.5, 0.03, 0.06, null, 0, eavesY + 0.25 + k * 0.32, s * (halfD - 0.2 - k * 0.42), { material: MV.mat(0x355d88, { rough: 0.75 }), shadow: false });
      }
    });
    MV.box(g, HW * 2 + 0.64, 0.12, 0.2, null, 0, ridgeY + 0.05, 0, { material: MV.mat(0x355d88, { rough: 0.75 }) });
    [-1, 1].forEach(function (s) {
      var sh = new T.Shape();
      sh.moveTo(-halfD, 0); sh.lineTo(halfD, 0); sh.lineTo(0, ridgeY - eavesY); sh.lineTo(-halfD, 0);
      var m = new T.Mesh(new T.ExtrudeGeometry(sh, { depth: 0.07, bevelEnabled: false }), wall);
      m.rotation.y = Math.PI / 2; m.position.set(s * (HW - 0.02), eavesY, 0);
      m.castShadow = true; m.receiveShadow = true; g.add(m);
    });
    win(g, -1.0, 1.0, HD + 0.02, 0.62, 0.56, 0, true);
    win(g, 1.05, 1.0, HD + 0.02, 0.5, 0.56, 0, true);
    // 현관 차양
    MV.rbox(g, 1.5, 0.08, 0.7, 0.02, null, 0, 1.72, HD + 0.3, { material: blue, rx: -0.15, shadow: false });
    door(g, o);
  }

  // ---------------------------------------------------------------- 15 층층 다락집 (삼층)
  function stacked(g, o) {
    var wall = MV.mat(PAL.wall, { rough: 0.9 });
    var wood = MV.mat(0x9a7048, { rough: 0.9 });
    MV.box(g, HW * 2, 1.15, HD * 2, null, 0, 0.74, 0, { material: wall });
    MV.box(g, HW * 2 - 0.5, 1.05, HD * 2 - 0.5, null, 0, 1.82, -0.1, { material: MV.mat(PAL.wallWarm, { rough: 0.9 }) });
    MV.box(g, HW * 2 - 1.1, 0.95, HD * 2 - 1.0, null, 0, 2.8, -0.2, { material: wood });
    // 층마다 처마
    [[1.34, HW * 2 + 0.3], [2.38, HW * 2 - 0.2], [3.3, HW * 2 - 0.8]].forEach(function (r, i) {
      MV.box(g, r[1], 0.1, HD * 2 + 0.3 - i * 0.5, null, 0, r[0], -i * 0.1, { material: MV.mat(ROOF[(o.seed || 0) % ROOF.length], { rough: 0.8 }) });
    });
    MV.box(g, 0.9, 0.5, 0.9, null, 0, 3.5, -0.2, { material: MV.mat(0x8f5a44, { rough: 0.85 }) });
    win(g, -0.75, 1.9, HD - 0.32, 0.45, 0.5, 0, false);
    win(g, 0.75, 1.9, HD - 0.32, 0.45, 0.5, 0, false);
    win(g, 0, 2.85, HD - 0.72, 0.35, 0.42, 0, false);
    win(g, -1.0, 0.95, HD + 0.02, 0.55, 0.5, 0, true);
    door(g, o);
  }

  // ---------------------------------------------------------------- 16 아치 창집
  function arch(g, o) {
    var wall = MV.mat(0xf0e2c8, { rough: 0.9 });
    MV.box(g, HW * 2, 1.75, HD * 2, null, 0, 1.04, 0, { material: wall });
    MV.box(g, HW * 2 + 0.06, 0.08, HD * 2 + 0.06, null, 0, 1.9, 0, { material: MV.mat(0xe2d0b0, { rough: 0.9 }) });
    // 낮은 박공지붕
    var roof = MV.mat(ROOF[(o.seed || 0) % ROOF.length], { rough: 0.75 });
    var eavesY = 1.96, ridgeY = 2.86, halfD = HD + 0.36;
    var pitch = Math.atan2(ridgeY - eavesY, halfD);
    var slope = Math.hypot(halfD, ridgeY - eavesY);
    [-1, 1].forEach(function (s) {
      MV.rbox(g, HW * 2 + 0.5, 0.1, slope + 0.06, 0.02, null, 0, (eavesY + ridgeY) / 2, s * halfD / 2,
        { material: roof, rx: s * pitch });
    });
    MV.box(g, HW * 2 + 0.54, 0.1, 0.16, null, 0, ridgeY + 0.03, 0, { material: MV.mat(0xd9b06a, { rough: 0.8 }) });
    [-1, 1].forEach(function (s) {
      var sh = new T.Shape();
      sh.moveTo(-halfD, 0); sh.lineTo(halfD, 0); sh.lineTo(0, ridgeY - eavesY); sh.lineTo(-halfD, 0);
      var m = new T.Mesh(new T.ExtrudeGeometry(sh, { depth: 0.07, bevelEnabled: false }), wall);
      m.rotation.y = Math.PI / 2; m.position.set(s * (HW - 0.02), eavesY, 0);
      m.castShadow = true; m.receiveShadow = true; g.add(m);
    });
    // 아치 창 3개 (반원 + 사각)
    [-1.05, 0, 1.05].forEach(function (x) {
      MV.box(g, 0.52, 0.62, 0.06, null, x, 1.1, HD + 0.02, { material: glassMat(), shadow: false });
      var top = new T.Mesh(new T.CircleGeometry(0.26, 14, 0, Math.PI), glassMat());
      top.position.set(x, 1.41, HD + 0.03);
      g.add(top);
      MV.box(g, 0.6, 0.05, 0.08, null, x, 0.79, HD + 0.04, { material: trimMat(), shadow: false });
    });
    // 박공의 둥근 다락창
    var oc = new T.Mesh(new T.CircleGeometry(0.22, 16), glassMat());
    oc.position.set(0, 2.3, HD - 0.2);
    g.add(oc);
    // 아치 현관
    MV.box(g, 1.0, 1.3, 0.06, null, 0, 0.75, HD + 0.05, { material: MV.mat(0x8a5a3a, { rough: 0.7 }), shadow: false });
    var dt2 = new T.Mesh(new T.CircleGeometry(0.5, 16, 0, Math.PI), MV.mat(0x8a5a3a, { rough: 0.7 }));
    dt2.position.set(0, 1.4, HD + 0.06);
    g.add(dt2);
    MV.box(g, 1.2, 0.08, 0.5, null, 0, 1.98, HD + 0.3, { material: MV.mat(0xd9b06a, { rough: 0.8 }), rx: -0.1, shadow: false });
    MV.bush(g, -1.6, 1.95, 0.6, 0x5f9a52);
  }

  // ---------------------------------------------------------------- 17 돌담 집
  function stoneHouse(g, o) {
    var stone = MV.mat(0x9a948a, { rough: 0.96 });
    var stone2 = MV.mat(0x867f75, { rough: 0.96 });
    MV.box(g, HW * 2, 1.4, HD * 2, null, 0, 0.86, 0, { material: stone });
    // 돌 덩이 — 벽 앞면에 성글게
    var rocks = [];
    for (var i = 0; i < 26; i++) {
      var x = -HW + 0.25 + (i % 7) * 0.5;
      var y = 0.3 + Math.floor(i / 7) * 0.36;
      rocks.push({ x: x, y: y, z: HD + 0.03, s: 0.9, sy: 0.75 });
    }
    MV.inst(g, MV.sphGeo(0.2, 5, 4), stone2, rocks, { shadow: false });
    // 짧은 박공지붕
    var eavesY = 1.56, ridgeY = 2.3, halfD = HD + 0.34;
    var pitch = Math.atan2(ridgeY - eavesY, halfD);
    var slope = Math.hypot(halfD, ridgeY - eavesY);
    [-1, 1].forEach(function (s) {
      MV.rbox(g, HW * 2 + 0.5, 0.12, slope + 0.06, 0.02, null, 0, (eavesY + ridgeY) / 2, s * halfD / 2,
        { material: MV.mat(0x6a6a5a, { rough: 0.92 }), rx: s * pitch });
    });
    MV.box(g, HW * 2 + 0.54, 0.1, 0.16, null, 0, ridgeY + 0.03, 0, { material: MV.mat(0x5a5a4a, { rough: 0.95 }) });
    // 돌 굴뚝
    MV.box(g, 0.45, 1.0, 0.45, null, 1.1, 2.35, -0.5, { material: stone2 });
    win(g, -0.95, 1.0, HD + 0.06, 0.5, 0.5, 0, true);
    win(g, 0.95, 1.0, HD + 0.06, 0.5, 0.5, 0, true);
    win(g, HW + 0.01, 1.0, 0.2, 0.46, 0.5, Math.PI / 2, false);
    door(g, o);
  }

  // ---------------------------------------------------------------- 18 발코니 탑집
  function balcony(g, o) {
    var wall = MV.mat(PAL.wall, { rough: 0.9 });
    MV.box(g, HW * 2 - 0.5, 2.3, HD * 2, null, -0.25, 1.3, 0, { material: wall });
    // 옆 탑 — 집보다 높다
    MV.box(g, 1.15, 3.2, 1.15, null, HW - 0.55, 1.75, 0, { material: MV.mat(PAL.wallWarm, { rough: 0.9 }) });
    MV.cone(g, 0.95, 1.1, null, HW - 0.55, 3.9, 0, { seg: 8, material: MV.mat(0x6f6a7a, { rough: 0.8 }) });
    MV.sph(g, 0.1, 0xd8b062, HW - 0.55, 4.5, 0, { wseg: 6, hseg: 5, material: MV.mat(0xd8b062, { metal: 0.6, rough: 0.4 }) });
    // 지붕
    var eavesY = 2.44, ridgeY = 3.1, halfD = HD + 0.36;
    var pitch = Math.atan2(ridgeY - eavesY, halfD);
    var slope = Math.hypot(halfD, ridgeY - eavesY);
    [-1, 1].forEach(function (s) {
      MV.rbox(g, HW * 2 + 0.1, 0.1, slope + 0.06, 0.02, null, -0.25, (eavesY + ridgeY) / 2, s * halfD / 2,
        { material: MV.mat(ROOF[(o.seed || 0) % ROOF.length], { rough: 0.75 }), rx: s * pitch });
    });
    // 2층 발코니
    MV.box(g, HW * 2 - 0.6, 0.1, 0.9, null, -0.25, 1.5, HD + 0.3, { material: MV.mat(0xc9a276, { rough: 0.9 }) });
    for (var k = 0; k < 6; k++) {
      MV.box(g, 0.05, 0.42, 0.05, null, -1.9 + k * 0.65, 1.76, HD + 0.72, { material: trimMat(), shadow: false });
    }
    MV.box(g, HW * 2 - 0.6, 0.05, 0.06, null, -0.25, 1.98, HD + 0.72, { material: trimMat(), shadow: false });
    win(g, -0.9, 1.15, HD + 0.02, 0.6, 1.0, 0, false);
    win(g, 0.35, 1.15, HD + 0.02, 0.6, 1.0, 0, false);
    win(g, HW - 0.55, 2.7, HD - 0.02, 0.4, 0.5, 0, false);
    door(g, o);
  }

  // ---------------------------------------------------------------- 19 별장 (베란다 · 파라솔)
  function villa(g, o) {
    var wall = MV.mat(0xf4efe0, { rough: 0.88 });
    MV.box(g, HW * 2, 1.65, HD * 2 - 0.7, null, 0, 0.99, -0.3, { material: wall });
    MV.rbox(g, HW * 2 + 1.0, 0.12, HD * 2 + 0.4, 0.02, null, 0, 1.86, -0.15, { material: MV.mat(0xd8d2c4, { rough: 0.85 }), rz: 0.05 });
    // 넓은 베란다
    MV.box(g, HW * 2 + 0.4, 0.1, 1.5, null, 0, 0.22, HD + 0.35, { material: MV.mat(0xd9cbb0, { rough: 0.9 }) });
    for (var k = 0; k < 7; k++) {
      MV.box(g, 0.06, 0.5, 0.06, null, -1.9 + k * 0.63, 0.52, HD + 1.05, { material: trimMat(), shadow: false });
    }
    MV.box(g, HW * 2 + 0.4, 0.06, 0.07, null, 0, 0.78, HD + 1.05, { material: trimMat(), shadow: false });
    // 파라솔
    MV.cyl(g, 0.04, 0.05, 1.9, 0x8a6a48, 1.1, 0.95, HD + 0.6, { seg: 6 });
    MV.cone(g, 1.15, 0.5, null, 1.1, 2.05, HD + 0.6, { seg: 10, material: MV.mat(0xe07a5c, { rough: 0.8, side: T.DoubleSide }) });
    // 파라솔 아래 테이블
    MV.cyl(g, 0.42, 0.42, 0.06, 0xf2ead6, 1.1, 0.62, HD + 0.6, { seg: 12, material: MV.mat(0xf2ead6, { rough: 0.85 }) });
    MV.cyl(g, 0.05, 0.06, 0.4, 0x8a6a48, 1.1, 0.4, HD + 0.6, { seg: 6 });
    // 큰 창 + 유리문
    win(g, -1.05, 1.15, HD - 0.68, 0.9, 0.9, 0, true);
    win(g, 1.0, 1.15, HD - 0.68, 0.7, 0.9, 0, true);
    MV.box(g, 0.95, 1.5, 0.05, null, 0, 1.0, HD - 0.65, { material: glassMat(), shadow: false });
    MV.box(g, 0.06, 1.5, 0.07, null, 0, 1.0, HD - 0.62, { material: trimMat(), shadow: false });
    door(g, { color: 0x4a6a7a });
  }

  var BUILDERS = [hut, gable, attic, terrace, greenhouse, cabin, domeHouse, cube, hanok, tower,
    thatch, brick, nordic, blackGable, blueRoof, stacked, arch, stoneHouse, balcony, villa];

  // 템플릿 20개를 한 번만 지어 구워 둔다.
  MV.buildHouseTemplates = function () {
    MV.tplRoot = new T.Group();
    MV.tplRoot.visible = false;
    MV.root.add(MV.tplRoot);
    MV.houseTemplates = [];
    for (var i = 0; i < BUILDERS.length; i++) {
      var g = new T.Group();
      yard(g, { color: 0xf4826a, seed: i });
      BUILDERS[i](g, { color: 0x8a5a3a, seed: i });
      MV.flatten(g);
      MV.tplRoot.add(g);
      MV.houseTemplates.push(g);
    }
  };

  // 집 한 채 — 템플릿을 복제하고 주인 색 표시를 얹는다.
  MV.makeHouse = function (parent, opt) {
    var n = MV.houseTemplates.length;
    var style = ((opt.style | 0) % n + n) % n;
    var tpl = MV.houseTemplates[style] || MV.houseTemplates[0];
    var g = MV.group(parent, opt.x, 0, opt.z, 0);
    if (opt.lookAt) g.lookAt(opt.lookAt[0], 0, opt.lookAt[1]);
    var c = tpl.clone(true);
    c.visible = true;
    g.add(c);
    // 주인 색 — 문패 띠·화분·우편함 깃발
    var col = opt.color === undefined ? 0xf4826a : opt.color;
    MV.box(g, 1.2, 0.06, 0.06, null, 0, 1.72, HD + 0.12, { material: MV.mat(col, { rough: 0.6 }), shadow: false });
    MV.rbox(g, 0.3, 0.14, 0.03, 0.01, null, 0, 1.16, HD + 0.12, { material: MV.mat(col, { rough: 0.55 }) });
    if (opt.label !== false) {
      MV.textPlane(g, [(opt.house === undefined ? 1 : opt.house + 1) + '호'], 0.26, 0, 1.16, HD + 0.15, { px: 96, color: '#4a3f30' });
    }
    g.userData.style = style;
    g.userData.house = opt.house;
    return g;
  };

  // 스타일 이름 — 화면·검사용 (econ::HOUSE_STYLES 와 같은 순서)
  MV.HOUSE_STYLE_NAMES = ['아담 오두막', '기와집', '다락방 2층집', '테라스 하우스', '유리 온실집',
    '통나무 산장', '돔 하우스', '모던 큐브', '한옥 처마집', '시계탑 저택',
    '초가집', '벽돌 2층집', '북유럽 빨간집', '검은 박공집', '파란 지붕집',
    '층층 다락집', '아치 창집', '돌담 집', '발코니 탑집', '베란다 별장'];
})();
