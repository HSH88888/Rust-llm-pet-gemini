/*!
 * 러스트 펫 3D 마을 — v3.0.0 (Three.js 복귀)
 *
 * · 승인 시안(core/town/works/fun/solar)의 마을을 그대로 쓴다:
 *   북쪽 3배 놀이공원 · 남쪽 그랑프리 서킷 · 북서 협동조합 공장 · 서쪽 태양광 11열.
 * · 러스트 엔진(world.rs·econ.rs·새 뇌)이 0.5초마다 내려주는 스냅샷을 60fps 로 보간한다.
 * · 로봇 15마리 · 놀이기구 실제 탑승 · 1인칭 · 건물 27곳 실내(지붕·앞벽 컷어웨이) ·
 *   감정 아이콘·몸짓 · 지도식 두 손가락 팬/줌/회전 · 이름표 좌표를 HUD 에 넘긴다.
 */
(function () {
  'use strict';

  var T = window.THREE;
  var MV = window.MV;
  var errEl = document.getElementById('err');
  var canvas = document.getElementById('gl');
  var Android = window.Android || null;

  function fail(msg) {
    if (errEl) { errEl.hidden = false; errEl.textContent = msg; }
    if (Android && Android.error) { try { Android.error(msg); } catch (e) {} }
  }
  function bridge(name, arg) {
    if (!Android) return;
    try { if (typeof Android[name] === 'function') Android[name](arg); } catch (e) {}
  }
  if (!T || !MV) { fail('three.js 를 불러오지 못했어요.'); return; }
  window.addEventListener('error', function (ev) {
    if (ev && ev.message) fail('화면 오류: ' + ev.message);
  });

  // ------------------------------------------------------------ 도구
  var D2R = Math.PI / 180;
  function clamp(v, lo, hi) { return v < lo ? lo : (v > hi ? hi : v); }
  function lerp(a, b, t) { return a + (b - a) * t; }
  function approach(cur, target, rate, dt) { return cur + (target - cur) * (1 - Math.exp(-rate * dt)); }
  function wrapPi(a) { while (a > Math.PI) a -= Math.PI * 2; while (a < -Math.PI) a += Math.PI * 2; return a; }
  function hexColor(c) { return (clamp(c[0] | 0, 0, 255) << 16) | (clamp(c[1] | 0, 0, 255) << 8) | clamp(c[2] | 0, 0, 255); }

  // ------------------------------------------------------------ 마을 짓기
  try {
    MV.init('gl');
    MV.buildTown();
    MV.buildWorks();
    MV.buildAmusement();
    MV.buildSolar();
  } catch (e) {
    fail('마을을 짓지 못했어요: ' + e.message);
    return;
  }
  var renderer = MV.renderer;
  var scene = MV.scene;
  var camera = MV.camera;
  try { renderer.setPixelRatio(1); renderer.shadowMap.type = T.PCFSoftShadowMap; } catch (e) {}
  camera.fov = 42;
  camera.near = 0.1;
  camera.far = 2000;
  function resize() {
    var w = window.innerWidth, h = window.innerHeight;
    renderer.setSize(w, h, false);
    camera.aspect = w / Math.max(1, h);
    camera.updateProjectionMatrix();
  }
  resize();
  window.addEventListener('resize', resize);

  var RIDES = MV.rides || {};
  var GROUND = MV.GROUND || { X0: -118, X1: 92, Z: 84, R: 16 };

  // ------------------------------------------------------------ 건물 목록(27곳)
  var SHOP_NAMES = ['씽씽 장비', '뚝딱 건축', '포근 가구', '냠냠 마트', '달콤 카페', '번쩍 충전소'];
  var HOUSE_COLORS = [0xf4826a, 0x63c9a8, 0x6fa8f0, 0xb491e0, 0xf2c14e, 0xe98fb4, 0x7fd1d1, 0xf0b06a, 0x9fd16f, 0xc8a0e8];
  var BUILDINGS = [];
  (function () {
    for (var i = 0; i < 10; i++) {
      var a = 36 * i * D2R;
      BUILDINGS.push({
        id: BUILDINGS.length, kind: 'house', house: i,
        name: '보금자리 ' + (i + 1) + '호', x: Math.sin(a) * 13.6, z: Math.cos(a) * 13.6,
        w: 3.0, d: 2.8, yaw: a + Math.PI, color: HOUSE_COLORS[i]
      });
    }
    for (var d = 0; d < 5; d++) {
      BUILDINGS.push({
        id: BUILDINGS.length, kind: 'house', house: 10 + d,
        name: '보금자리 ' + (11 + d) + '호', x: 11.8 + (d - 2) * 4.6, z: 25.0,
        w: 2.9, d: 2.6, yaw: 0, color: HOUSE_COLORS[(d + 3) % 10]
      });
    }
    for (var s = 0; s < 6; s++) {
      BUILDINGS.push({
        id: BUILDINGS.length, kind: 'shop', shop: s,
        name: SHOP_NAMES[s], x: 23.4, z: -8.0 + s * 3.2,
        w: 3.2, d: 2.4, yaw: Math.PI / 2, color: 0xead9b8
      });
    }
    BUILDINGS.push({ id: BUILDINGS.length, kind: 'garage', name: '차고 · 자동차 판매', x: -47.6, z: 9.8, w: 6.8, d: 5.6, yaw: Math.PI / 2, color: 0xcfd6dc });
    BUILDINGS.push({ id: BUILDINGS.length, kind: 'repair', name: '수리소 · 튜닝', x: -47.6, z: -9.4, w: 7.2, d: 6.4, yaw: Math.PI / 2, color: 0xd8d0c0 });
    BUILDINGS.push({ id: BUILDINGS.length, kind: 'factory', name: '협동조합 공장', x: -76, z: -48, w: 12.8, d: 10.4, yaw: Math.PI, color: 0xd9c8a4 });
    BUILDINGS.push({ id: BUILDINGS.length, kind: 'bank', name: '마을 은행', x: 31.5, z: 15.0, w: 8.4, d: 6.4, yaw: 0, color: 0xe8e2d0 });
    BUILDINGS.push({ id: BUILDINGS.length, kind: 'ticket', name: '놀이공원 매표소', x: 8.6, z: -37.6, w: 3.2, d: 2.6, yaw: 0, color: 0xffd7b0 });
    BUILDINGS.push({ id: BUILDINGS.length, kind: 'music', name: '마을 광장 · 음악당', x: 35.2, z: -15.4, w: 8.0, d: 6.0, yaw: 0, color: 0xf2e4c8 });
  })();
  var HOUSES = BUILDINGS.filter(function (b) { return b.kind === 'house'; });

  // 문 앞을 건물 id 로 고르는 픽 박스 — 보이지 않지만 레이캐스트는 된다.
  var pickMat = new T.MeshBasicMaterial({ transparent: true, opacity: 0, depthWrite: false, colorWrite: false });
  var pickBoxes = [];
  BUILDINGS.forEach(function (b) {
    var h = b.kind === 'house' ? 2.4 : 3.6;
    var m = new T.Mesh(new T.BoxGeometry(b.w, h, b.d), pickMat);
    m.position.set(b.x, h / 2, b.z);
    m.rotation.y = b.yaw;
    m.userData.building = b.id;
    scene.add(m);
    pickBoxes.push(m);
  });

  // ------------------------------------------------------------ 상태
  var app = {
    world: null,
    pets: [],
    robots: [],
    clock: 0,
    selected: 0,
    eye: -1,
    interior: -1,
    interiorGroup: null,
    interiorBuilding: null,
    cam: { az: -0.30, el: 0.74, dist: 132, tx: -10, tz: 6 },
    camGoal: null,
    night: false,
    lastOverlay: 0,
    ready: false,
    parked: []
  };

  // ------------------------------------------------------------ 카메라
  function eyeHeight(p) { return (p.ride ? 1.0 : 0.0); }
  function updateCamera(dt) {
    if (app.eye >= 0 && app.robots[app.eye]) {
      var r = app.robots[app.eye];
      var p = app.pets[app.eye];
      var eyeOff = 0.94;
      if (p && p.ride) eyeOff = 1.55;
      camera.position.set(r.group.position.x, r.group.position.y + eyeOff, r.group.position.z);
      var yaw = (p ? p.yaw : 0) + app.eyeLookYaw;
      var pitch = app.eyePitch;
      var look = new T.Vector3(
        camera.position.x + Math.sin(yaw) * Math.cos(pitch) * 6,
        camera.position.y + Math.sin(pitch) * 6,
        camera.position.z - Math.cos(yaw) * Math.cos(pitch) * 6
      );
      camera.lookAt(look);
      return;
    }
    if (app.interior >= 0) {
      var b = app.interiorBuilding;
      var base = interiorOrigin(b);
      var c = app.cam;
      var tgt = new T.Vector3(base.x, base.y + 0.9, base.z);
      camera.position.set(
        tgt.x + Math.sin(c.az) * Math.cos(c.el) * c.dist,
        tgt.y + Math.sin(c.el) * c.dist,
        tgt.z + Math.cos(c.az) * Math.cos(c.el) * c.dist
      );
      camera.lookAt(tgt);
      return;
    }
    var c2 = app.cam;
    c2.dist   = clamp(c2.dist, 2.0, 260);
    c2.el = clamp(c2.el, 0.12, 1.42);
    var target = new T.Vector3(c2.tx, 0.6, c2.tz);
    camera.position.set(
      target.x + Math.sin(c2.az) * Math.cos(c2.el) * c2.dist,
      target.y + Math.sin(c2.el) * c2.dist,
      target.z + Math.cos(c2.az) * Math.cos(c2.el) * c2.dist
    );
    camera.lookAt(target);
  }

  function panCamera(dx, dy) {
    // 화면에서 손가락이 흐른 방향으로 지도가 따라온다(1:1 감각).
    var c = app.cam;
    var scale = c.dist * 0.0022;
    var rightX = Math.cos(c.az), rightZ = -Math.sin(c.az);
    var fwdX = Math.sin(c.az), fwdZ = Math.cos(c.az);
    if (app.interior >= 0) {
      c.tx += dx * scale;
      c.tz += dy * scale;
      return;
    }
    c.tx -= (rightX * dx + fwdX * dy) * scale;
    c.tz -= (rightZ * dx + fwdZ * dy) * scale;
  }

  // ------------------------------------------------------------ 로봇
  var GLYPHS = {
    joy: '😊', flutter: '💓', love: '❤️', touched: '🥹', proud: '😤', grateful: '🙏',
    cheer: '💪', excited: '🤩', playful: '😜', curious: '🤔', focus: '🧐', calm: '😌',
    languid: '😑', sleepy: '😴', spacedout: '💫', hungry: '🍙', shy: '😳', surprise: '😮',
    flustered: '😵', bewildered: '😕', relief: '😊', comfort: '🤗', sorry: '😢',
    gloomy: '😔', sulky: '😒', wronged: '😣', jealous: '😠', wary: '👀', grumble: '😤', exhausted: '🥵'
  };
  var iconCache = {};
  function emotionIcon(key, color) {
    var k = key + '|' + color;
    if (iconCache[k]) return iconCache[k];
    var c = document.createElement('canvas');
    c.width = c.height = 128;
    var g = c.getContext('2d');
    g.beginPath();
    g.arc(64, 64, 54, 0, Math.PI * 2);
    g.fillStyle = 'rgba(255,255,255,0.94)';
    g.fill();
    g.lineWidth = 7;
    g.strokeStyle = '#' + ('000000' + color.toString(16)).slice(-6);
    g.stroke();
    g.font = '64px "Noto Color Emoji","Apple Color Emoji","Segoe UI Emoji",sans-serif';
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    g.fillText(GLYPHS[key] || '🙂', 64, 70);
    var tex = new T.CanvasTexture(c);
    if (T.SRGBColorSpace) tex.colorSpace = T.SRGBColorSpace;
    var sp = new T.Sprite(new T.SpriteMaterial({ map: tex, transparent: true, depthTest: false }));
    sp.scale.set(0.62, 0.62, 1);
    sp.renderOrder = 20;
    iconCache[k] = sp;
    return sp;
  }

  function makeRobot(p, i) {
    var col = hexColor(p.color || [200, 200, 200]);
    var g = MV.makeRobot({ x: p.x, z: p.z, face: 0, color: col, led: hexColor(p.state ? p.state.color : p.color) });
    if (!g) return null;
    var parts = g.userData.parts || {};
    g.userData.armsBase = parts.arms ? parts.arms.map(function (a) { return a.rotation.z; }) : [];
    var icon = emotionIcon(p.state ? p.state.emotionKey : 'calm', (p.state ? hexColor(p.state.color) : col));
    var holder = new T.Group();
    holder.position.set(0, 1.42, 0);
    holder.add(icon);
    g.add(holder);
    // 탭하기 쉽게 — 눈에 보이지 않는 넉넉한 집기 상자.
    var pick = new T.Mesh(new T.SphereGeometry(0.72, 8, 6),
      new T.MeshBasicMaterial({ transparent: true, opacity: 0, depthWrite: false, colorWrite: false }));
    pick.position.set(0, 0.55, 0);
    g.add(pick);
    var r = {
      group: g, parts: parts, icon: icon, iconHolder: holder,
      target: new T.Vector3(p.x, 0, p.z), yaw: p.yaw || 0,
      hop: 0, wave: 0, nod: 0, tilt: 0, spinWheel: 0, seated: false, lastState: -1,
      hideAtHome: false, iconOn: 1
    };
    app.robots[i] = r;
    return r;
  }

  function rebuildRobots() {
    app.robots.forEach(function (r) { if (r && r.group) scene.remove(r.group); });
    app.robots = [];
    app.pets.forEach(function (p, i) { makeRobot(p, i); });
  }

  // ------------------------------------------------------------ 놀이기구 애니메이션
  var COASTER_T = 0;
  function animateRides(dt) {
    var c = app.clock;
    if (RIDES.ferris) RIDES.ferris.wheel.rotation.z = -c * 0.16;
    if (RIDES.carousel) RIDES.carousel.spin.rotation.y = c * 0.5;
    if (RIDES.viking) RIDES.viking.ship.rotation.z = 0.36 + Math.sin(c * 0.62) * 0.5;
    if (RIDES.drop) {
      var t = c % 26;
      var y = 13.0;
      if (t < 9) y = 2.0 + (t / 9) * 20.0;
      else if (t < 11.5) y = 22.0;
      else if (t < 13.5) y = 22.0 - ((t - 11.5) / 2) * 19.0;
      else y = 3.0 + Math.sin((t - 13.5) * 0.6) * 0.15;
      RIDES.drop.car.position.y = y;
    }
    if (RIDES.bumper) {
      RIDES.bumper.cars.forEach(function (car, i) {
        var h = RIDES.bumper.home[i];
        var a = c * 0.32 + i * 1.7;
        car.position.x = h[0] + Math.cos(a) * 1.6;
        car.position.z = h[1] + Math.sin(a * 0.9) * 1.2;
        car.rotation.y = a + 1.2;
      });
    }
    if (RIDES.coaster && RIDES.coaster.cars.length) {
      RIDES.coaster.cars.forEach(function (car, k) {
        var t = ((c * 0.055 - k * 0.012) % 1 + 1) % 1;
        var pos = RIDES.coaster.curve.getPoint(t);
        var tan = RIDES.coaster.curve.getTangent(t);
        car.position.set(pos.x, pos.y + 0.16, pos.z);
        car.rotation.y = Math.atan2(tan.x, tan.z);
      });
    }
    // 서킷 위 자동차 2대 — 트랙을 천천히 돈다.
    app.parked.forEach(function (car, k) {
      var p = (c * 0.012 + k * 0.5) % 1;
      var q = circuitPoint(p);
      var d = circuitDir(p);
      car.position.set(q[0], 0, q[1]);
      car.rotation.y = Math.atan2(d[0], d[1]);
    });
  }

  // ------------------------------------------------------------ 신호 빛 구슬
  var orbPool = [];
  function orbAt(i) {
    if (orbPool[i]) return orbPool[i];
    var m = new T.Mesh(new T.SphereGeometry(0.075, 8, 6),
      new T.MeshStandardMaterial({ color: 0xfff0c0, emissive: 0xffc94e, emissiveIntensity: 1.6, roughness: 0.3 }));
    m.visible = false;
    scene.add(m);
    orbPool[i] = m;
    return m;
  }
  function animateTalks() {
    var talks = (app.world && app.world.talk) || [];
    var used = 0;
    talks.forEach(function (t) {
      var a = app.robots[t.fromId], b = app.robots[t.toId];
      if (!a || !b || app.interior >= 0) return;
      var p0 = a.group.position, p1 = b.group.position;
      for (var k = 0; k < 3; k++) {
        var u = clamp((t.progress || 0) - k * 0.11, 0, 1);
        var orb = orbAt(used++);
        orb.visible = true;
        orb.position.set(
          lerp(p0.x, p1.x, u),
          lerp(p0.y + 1.25, p1.y + 1.25, u) + Math.sin(u * Math.PI) * 0.85,
          lerp(p0.z, p1.z, u)
        );
        orb.material.emissive.setHex(t.replyType === 'comfort' ? 0x8fe8c4 : 0xffc94e);
      }
    });
    for (var i = used; i < orbPool.length; i++) orbPool[i].visible = false;
  }

  // ------------------------------------------------------------ 서킷 경로(화면용)
  var CIRCUIT_CTRL = [
    [-56, 74], [-26, 74], [4, 74], [34, 74], [56, 72.5], [74, 66], [81, 56], [72, 48],
    [56, 49.5], [42, 55.5], [28, 47.5], [14, 55], [0, 47.5], [-14, 55], [-28, 48],
    [-40, 46.5], [-56, 46.5], [-70, 48], [-86, 51], [-100, 57], [-102, 67], [-92, 73.5], [-74, 74]
  ];
  var CIRCUIT_PTS = (function () {
    var out = [], n = CIRCUIT_CTRL.length, SEG = 24;
    function cr(a, b, c, d, t) {
      var t2 = t * t, t3 = t2 * t;
      var f = function (p0, p1, p2, p3) {
        return 0.5 * ((2 * p1) + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2 + (-p0 + 3 * p1 - 3 * p2 + p3) * t3);
      };
      return [f(a[0], b[0], c[0], d[0]), f(a[1], b[1], c[1], d[1])];
    }
    for (var i = 0; i < n; i++) {
      for (var k = 0; k < SEG; k++) out.push(cr(CIRCUIT_CTRL[(i + n - 1) % n], CIRCUIT_CTRL[i], CIRCUIT_CTRL[(i + 1) % n], CIRCUIT_CTRL[(i + 2) % n], k / SEG));
    }
    return out;
  })();
  function circuitIndex(p) {
    var n = CIRCUIT_PTS.length;
    return ((Math.floor(((p % 1) + 1) % 1 * n)) % n);
  }
  function circuitPoint(p) { return CIRCUIT_PTS[circuitIndex(p)]; }
  function circuitDir(p) {
    var a = CIRCUIT_PTS[circuitIndex(p - 0.002)], b = CIRCUIT_PTS[circuitIndex(p + 0.002)];
    var dx = b[0] - a[0], dz = b[1] - a[1], d = Math.hypot(dx, dz) || 1;
    return [dx / d, dz / d];
  }
  (function buildCars() {
    if (!MV.makeCar) return;
    var cols = [0xe05a4a, 0x6fa8f0];
    for (var k = 0; k < 2; k++) {
      var c = MV.makeCar(0, 0, 0, cols[k]);
      if (c) { c.scale.setScalar(1.0); app.parked.push(c); }
    }
  })();

  // ------------------------------------------------------------ 스냅샷
  function applySnapshot(w) {
    app.world = w;
    app.selected = w.selected | 0;
    app.pets = w.pets || [];
    if (app.robots.length !== app.pets.length) rebuildRobots();
    app.pets.forEach(function (p, i) {
      var r = app.robots[i];
      if (!r) { r = makeRobot(p, i); if (!r) return; }
      r.pet = p;
      r.say = p.say || '';
      if (p.state && p.state.id !== r.lastState) {
        r.lastState = p.state.id;
        r.iconHolder.remove(r.icon);
        r.icon = emotionIcon(p.state.emotionKey, hexColor(p.state.color || p.color));
        r.iconHolder.add(r.icon);
        // 몸짓 — 감정이 바뀔 때 한 번
        var e = p.state.emotionKey;
        if (e === 'joy' || e === 'excited' || e === 'cheer') { r.hop = 1.0; r.wave = 1.0; }
        else if (e === 'proud' || e === 'grateful') { r.nod = 1.0; }
        else if (e === 'curious' || e === 'bewildered') { r.tilt = 1.0; }
        else if (e === 'sleepy' || e === 'languid') { r.tilt = 0.8; }
      }
      if (r.parts && r.parts.led && r.parts.led.material && p.state) {
        r.parts.led.material.emissive.setHex(hexColor(p.state.color || p.color));
      }
    });
    // 밤낮
    var hour = w.time ? w.time.hour : 12;
    applyTime(hour, w.time ? w.time.night : false, w.time && w.time.daylight !== undefined ? w.time.daylight : 1);
    // 운동장 HUD 정보
    app.summary = w.summary || '';
  }

  function applyTime(hour, night, daylight) {
    app.night = !!night;
    var day = clamp(daylight === undefined ? 1 : daylight, 0, 1);
    if (MV.sun) MV.sun.intensity = 0.14 + 0.80 * day;
    if (MV.hemi) MV.hemi.intensity = 0.10 + 0.34 * day;
    if (MV.fill) MV.fill.intensity = 0.03 + 0.13 * day;
    var bg = new T.Color(0xdcecf6).lerp(new T.Color(0x22314f), night ? 0.72 : 0.0);
    if (scene.background && scene.background.setHex) scene.background = bg;
    else scene.background = bg;
    if (scene.fog) scene.fog.color.copy(bg);
    var dome = MV.dome;
    if (dome && dome.material) {
      dome.material.color.setRGB(night ? 0.26 : 1, night ? 0.31 : 1, night ? 0.52 : 1);
    }
  }

  // ------------------------------------------------------------ 1인칭 / 실내
  app.eyeLookYaw = 0;
  app.eyePitch = -0.05;

  function interiorOrigin(b) {
    return { x: 0, y: 600, z: b.id * 26 - 340 };
  }
  function clearInterior() {
    if (app.interiorGroup) {
      app.interiorGroup.traverse(function (o) {
        if (o.material && o.material.dispose) { try { o.material.dispose(); } catch (e) {} }
      });
      scene.remove(app.interiorGroup);
      app.interiorGroup = null;
    }
    if (app.hidden) {
      app.hidden.forEach(function (c) { c.visible = true; });
      app.hidden = null;
    }
    app.interior = -1;
    app.interiorBuilding = null;
  }

  function furnitureRoom(group, b, h) {
    var w = 7.0, d = 5.6;
    var wood = MV.mat(0xc9a276, { rough: 0.8 });
    var soft = MV.mat(0xf4e6cf, { rough: 0.9 });
    MV.box(group, w, 0.12, d, null, 0, 0.06, 0, { material: MV.mat(0xe6d6b8, { rough: 0.95 }), shadow: false });
    // 벽 3면(앞벽은 컷어웨이)
    MV.box(group, w, h, 0.16, null, 0, h / 2, -d / 2, { material: MV.mat(0xf6efe2, { rough: 0.95 }) });
    MV.box(group, 0.16, h, d, null, -w / 2, h / 2, 0, { material: MV.mat(0xefe6d6, { rough: 0.95 }) });
    MV.box(group, 0.16, h, d, null, w / 2, h / 2, 0, { material: MV.mat(0xefe6d6, { rough: 0.95 }) });
    // 문틀(앞벽 자리)
    // 앞벽은 완전히 걷어 낸다(컷어웨이) — 문턱만 낮게 남긴다.
    MV.box(group, w, 0.1, 0.2, null, 0, 0.06, d / 2, { material: MV.mat(0xd9c8a4, { rough: 0.95 }), shadow: false });
    var kind = b.kind;
    if (kind === 'house') {
      MV.rbox(group, 1.9, 0.4, 1.2, 0.15, null, -2.2, 0.42, -1.5, { material: soft });
      MV.rbox(group, 1.5, 0.6, 0.3, 0.12, null, -2.2, 0.9, -2.05, { material: wood });
      MV.box(group, 1.4, 0.7, 0.8, null, 1.8, 0.45, -1.6, { material: wood });
      MV.cyl(group, 0.36, 0.42, 0.5, 0xd8b27a, 1.8, 1.05, -1.6, { seg: 12, rough: 0.7 });
      MV.box(group, 1.7, 0.05, 1.0, null, 0.4, 0.04, 0.6, { material: MV.mat(0xf0b6a6, { rough: 0.95 }), shadow: false });
      MV.box(group, 0.7, 1.1, 0.3, null, 2.9, 0.6, 1.4, { material: wood });
      MV.sph(group, 0.28, 0x7fb069, -2.8, 0.9, 1.9, { wseg: 8, hseg: 6 });
      for (var s = 0; s < 3; s++) {
        MV.box(group, 0.35, 0.35, 0.05, null, -1.2 + s * 0.5, 0.6, -2.4, { material: MV.mat(0x8fb8d8), shadow: false });
      }
    } else if (kind === 'shop') {
      MV.box(group, 4.2, 0.9, 0.7, null, 0, 0.45, 0.4, { material: wood });
      MV.box(group, 4.4, 0.09, 0.8, null, 0, 0.94, 0.4, { material: MV.mat(0xfff3d8) });
      for (var k = 0; k < 5; k++) {
        MV.box(group, 0.7, 1.7, 0.4, null, -2.6, 0.85, -1.9, { material: MV.mat(0xe2d2b4) });
        MV.sph(group, 0.16, [0xff9d8a, 0xffd166, 0x8fd6b4, 0x9fc2f2, 0xc7a9ef][k], -2.6, 0.45, -1.5, { wseg: 7, hseg: 5 });
      }
    } else if (kind === 'garage') {
      for (var c2 = 0; c2 < 2; c2++) {
        var car = MV.makeCar(-1.6 + c2 * 3.2, 0.2, 0.4, [0xe05a4a, 0x6fa8f0][c2]);
        if (car) { car.position.set(-1.2 + c2 * 2.4, 0.05, 0.2); group.add(car); }
      }
      MV.box(group, 0.4, 2.2, 0.4, null, -2.8, 1.1, -1.6, { material: MV.mat(0x9aa3ab, { metal: 0.5 }) });
      MV.box(group, 0.4, 2.2, 0.4, null, 2.8, 1.1, -1.6, { material: MV.mat(0x9aa3ab, { metal: 0.5 }) });
    } else if (kind === 'repair') {
      MV.box(group, 2.4, 0.3, 1.4, null, 0, 1.1, -1.4, { material: MV.mat(0x8a949c, { metal: 0.4 }) });
      MV.box(group, 0.3, 1.0, 0.3, null, 0, 0.5, -1.4, { material: MV.mat(0x6d7681) });
      for (var t2 = 0; t2 < 4; t2++) {
        MV.cyl(group, 0.34, 0.34, 0.22, 0x2a2a32, -2.6, 0.12 + t2 * 0.24, 0.8, { seg: 10, rough: 0.9 });
      }
      MV.box(group, 1.0, 0.8, 0.5, null, 2.4, 0.5, 0.9, { material: MV.mat(0xd35a42) });
    } else if (kind === 'factory') {
      MV.box(group, 5.6, 0.5, 1.0, null, 0, 0.5, 0.2, { material: MV.mat(0x5b6069, { metal: 0.5 }) });
      for (var m = 0; m < 3; m++) {
        MV.box(group, 1.0, 1.5, 1.0, null, -2.2 + m * 2.2, 0.85, -1.6, { material: MV.mat(0x78909c, { metal: 0.4 }) });
        MV.cyl(group, 0.22, 0.22, 0.7, 0xc9d2d8, -2.2 + m * 2.2, 1.6, -1.6, { seg: 8, rough: 0.5 });
      }
      for (var bx = 0; bx < 4; bx++) {
        MV.box(group, 0.7, 0.7, 0.7, null, 2.2 + (bx % 2) * 0.8, 0.4 + (bx > 1 ? 0.7 : 0), -0.9, { material: MV.mat(0xc9a276) });
      }
    } else if (kind === 'bank') {
      MV.box(group, 4.6, 1.0, 0.8, null, 0, 0.5, 0.6, { material: MV.mat(0xdcd3bd) });
      MV.box(group, 4.8, 0.1, 0.9, null, 0, 1.03, 0.6, { material: MV.mat(0xfff6e2) });
      MV.box(group, 1.8, 2.2, 1.4, null, 2.3, 1.1, -1.7, { material: MV.mat(0x8d949b, { metal: 0.6 }) });
      MV.sph(group, 0.16, 0xffd166, 0, 1.35, -2.4, { wseg: 7, hseg: 5 });
    } else if (kind === 'ticket') {
      MV.box(group, 3.2, 0.9, 0.8, null, 0, 0.45, 0.3, { material: MV.mat(0xffc59a) });
      MV.box(group, 3.4, 0.08, 0.9, null, 0, 0.92, 0.3, { material: MV.mat(0xfff3d8) });
      MV.box(group, 0.5, 1.0, 0.5, null, -2.2, 0.5, 1.4, { material: MV.mat(0xd35a42) });
      MV.box(group, 0.5, 1.0, 0.5, null, 2.2, 0.5, 1.4, { material: MV.mat(0xd35a42) });
    } else if (kind === 'music') {
      MV.box(group, 5.2, 0.5, 2.2, null, 0, 0.25, -1.6, { material: MV.mat(0xa9714a) });
      MV.box(group, 1.2, 0.9, 0.5, null, -1.4, 0.9, -1.6, { material: MV.mat(0x2b2b33) });
      MV.box(group, 1.8, 0.12, 0.6, null, 1.1, 1.0, -1.4, { material: MV.mat(0xfff3d8) });
      for (var sd = 0; sd < 4; sd++) {
        MV.rbox(group, 0.8, 0.5, 0.6, 0.12, null, -1.8 + sd * 1.2, 0.3, 1.4, { material: MV.mat(0xc86a5a) });
      }
    }
  }

  function enterBuilding(id) {
    var b = BUILDINGS[id];
    if (!b) return;
    clearInterior();
    app.eye = -1;
    app.interior = id;
    app.interiorBuilding = b;
    var base = interiorOrigin(b);
    var group = new T.Group();
    group.position.set(base.x, base.y, base.z);
    furnitureRoom(group, b, 2.6);
    scene.add(group);
    app.interiorGroup = group;
    // 실내에 있는 동안 마을·들판·산을 감춘다 — 로봇(방 안으로 옮겨 앉힐 몸)은 남긴다.
    app.hidden = [];
    var robotSet = app.robots.map(function (r) { return r && r.group; });
    scene.children.forEach(function (c) {
      if (c === group || c.isLight || c === MV.root) return;
      if (c.visible) { c.visible = false; app.hidden.push(c); }
    });
    if (MV.root) {
      MV.root.children.forEach(function (c) {
        if (robotSet.indexOf(c) < 0 && c.visible) { c.visible = false; app.hidden.push(c); }
      });
    }
    app.cam.az = -0.55;
    app.cam.el = 0.55;
    app.cam.dist = 12.5;
    // 실내 손님 자리
    app.interiorSeats = [];
    var occupants = interiorOccupants(b);
    occupants.forEach(function (idx, k) {
      app.interiorSeats.push({ pet: idx, x: -1.8 + (k % 4) * 1.2, z: 1.6 - Math.floor(k / 4) * 1.1 });
    });
    bridge('buildingInfo', buildingInfoText(b));
  }

  function interiorOccupants(b) {
    var out = [];
    app.pets.forEach(function (p, i) {
      if (b.kind === 'house') {
        // 집 주인은 언제나 방 안에 있다 — 밖에 있으면 잠시 들어와 있는 셈으로 보여 준다.
        if (i === b.house) out.push(i);
        else if (p.atHome) {
          var hb = HOUSE_BY_POS(p.homeX, p.homeZ);
          if (hb && hb.house === b.house) out.push(i);
        }
      } else if (b.kind === 'shop') {
        if (p.mode === 'shop' && Math.abs(p.x - 23.4) < 6 && Math.abs(p.z - b.z) < 3) out.push(i);
      } else if (b.kind === 'factory') {
        if (p.mode === 'job' && Math.abs(p.x + 76) < 8 && Math.abs(p.z + 48) < 7) out.push(i);
      } else if (b.kind === 'bank') {
        if (p.mode === 'bank') out.push(i);
      } else if (b.kind === 'park') {
        if (p.mode === 'park') out.push(i);
      }
    });
    return out.slice(0, 8);
  }
  function HOUSE_BY_POS(x, z) {
    var best = null, bd = 3.0;
    HOUSES.forEach(function (b) {
      var d = Math.hypot(b.x - x, b.z - z);
      if (d < bd) { bd = d; best = b; }
    });
    return best;
  }

  function buildingInfoText(b) {
    // PetHud 가 읽는 key=value 형식 — name · owner · tier · detail · state
    var out = ['name=' + b.name];
    if (b.kind === 'house') {
      var own = app.pets[b.house];
      if (own) out.push('owner=' + own.name);
      out.push('tier=' + (own ? (own.house || 1) : 1));
      out.push('detail=가구 ' + ((own && own.furniture && own.furniture.join(', ')) || '아직 없음'));
      out.push('state=' + (own ? (own.homeActivityLabel || own.hint || '쉬는 중') : '빈 집'));
    } else if (b.kind === 'shop') {
      out.push('owner=상인 장돌');
      out.push('state=상가 6칸 중 ' + (b.shop + 1) + '번째');
      if (app.world && app.world.shops && app.world.shops[b.shop]) out.push('detail=매출 ' + fmt(app.world.shops[b.shop].revenue));
    } else if (b.kind === 'factory') {
      out.push('owner=협동조합');
      var f = app.world && app.world.factory;
      if (f) out.push('state=금고 ' + fmt(f.vault) + ' · 생산 ' + fmt(f.production));
      var pw = app.world && app.world.power;
      if (pw) out.push('detail=태양광 ' + Math.round(pw.kw) + 'kW / 수요 ' + Math.round(pw.demand) + 'kW · 자급 ' + Math.round(pw.supplyRate * 100) + '%');
    } else if (b.kind === 'bank') {
      out.push('owner=은행장 금술');
      var bk = app.world && app.world.bank;
      if (bk) out.push('state=예금 ' + fmt(bk.deposits) + ' · 대출 ' + fmt(bk.loans));
    } else {
      out.push('state=문이 열려 있어요');
    }
    return out.join('\n');
  }
  function fmt(v) { v = Math.round(v || 0); return v.toLocaleString('ko-KR') + '원'; }

  function exitInterior() {
    clearInterior();
    app.cam.az = -0.32; app.cam.el = 0.60; app.cam.dist = 96;
    bridge('buildingInfo', '');
  }

  // ------------------------------------------------------------ 로봇 애니메이션
  var tmpV = new T.Vector3();
  function seatFor(p, r) {
    var c = app.clock;
    if (p.ride === 'ferris' && RIDES.ferris) {
      var k = (p.id || 0) % RIDES.ferris.cabins;
      var a = c * 0.16 + k / RIDES.ferris.cabins * Math.PI * 2;
      var v = new T.Vector3(Math.cos(a) * RIDES.ferris.r, Math.sin(a) * RIDES.ferris.r - 0.95, 0);
      RIDES.ferris.wheel.localToWorld(v);
      return { pos: v, yaw: 0 };
    }
    if (p.ride === 'carousel' && RIDES.carousel) {
      var k2 = (p.id || 0) % RIDES.carousel.horses;
      var a2 = c * 0.5 + k2 / RIDES.carousel.horses * Math.PI * 2;
      var v2 = new T.Vector3(Math.cos(a2) * RIDES.carousel.r, 1.18 + Math.abs(Math.sin(c * 2.4 + k2)) * 0.2, Math.sin(a2) * RIDES.carousel.r);
      RIDES.carousel.spin.localToWorld(v2);
      return { pos: v2, yaw: -a2 + Math.PI / 2 };
    }
    if (p.ride === 'coaster' && RIDES.coaster) {
      var k3 = (p.id || 0) % 4;
      var t = ((c * 0.055 - k3 * 0.012) % 1 + 1) % 1;
      var q = RIDES.coaster.curve.getPoint(t);
      var tan = RIDES.coaster.curve.getTangent(t);
      return { pos: new T.Vector3(q.x, q.y + 0.34, q.z), yaw: Math.atan2(tan.x, tan.z) };
    }
    return null;
  }

  // 경기 중인 두 로봇의 자리 — 타원 트랙(맨몸)·그랑프리 서킷(자동차)
  function racePose(id) {
    var r = app.world && app.world.race;
    if (!r || r.phase === 'idle' || r.phase === 'call') return null;
    var slot = -1;
    if (id === r.aId) slot = 0;
    else if (id === r.bId) slot = 1;
    if (slot < 0) return null;
    var prog = slot === 0 ? (r.progressA || 0) : (r.progressB || 0);
    var laps = Math.max(1, r.laps || 1);
    var p = clamp(prog / laps, 0, 1);
    if (r.kind === 'car') {
      var q = circuitPoint(p);
      var d = circuitDir(p);
      var lane = slot === 0 ? 1 : -1;
      return { x: q[0] + d[1] * 1.25 * lane, z: q[1] - d[0] * 1.25 * lane, yaw: Math.atan2(d[0], d[1]) };
    }
    var lane2 = slot === 0 ? 0.45 : -0.45;
    var a = p * Math.PI * 2;
    var x = -33 + Math.cos(a) * (11 + lane2);
    var z = Math.sin(a) * (19 + lane2);
    return { x: x, z: z, yaw: Math.atan2(-Math.sin(a) * 11, Math.cos(a) * 19) };
  }

  function animatePets(dt) {
    app.pets.forEach(function (p, i) {
      var r = app.robots[i];
      if (!r) return;
      var g = r.group;
      // 1인칭이면 그 로봇 몸은 감춘다.
      g.visible = !(app.eye === i);
      var seat = p.ride ? seatFor(p, r) : null;
      var racing = (!seat && app.interior < 0) ? racePose(p.id) : null;
      var inRoom = null;
      if (app.interior >= 0 && app.interiorSeats) {
        for (var k = 0; k < app.interiorSeats.length; k++) {
          if (app.interiorSeats[k].pet === i) inRoom = app.interiorSeats[k];
        }
      }
      if (racing) {
        g.visible = (app.eye !== i);
        g.position.set(racing.x, 0, racing.z);
        g.rotation.y = racing.yaw;
        g.scale.setScalar(1.0);
        r.target.set(racing.x, 0, racing.z);
      } else if (seat) {
        r.seated = true;
        g.visible = (app.eye !== i);
        g.position.set(seat.pos.x, seat.pos.y, seat.pos.z);
        g.rotation.y = seat.yaw;
        g.scale.setScalar(0.86);
        r.target.set(seat.pos.x, seat.pos.y, seat.pos.z);
      } else if (inRoom) {
        g.visible = (app.eye !== i);
        var base = interiorOrigin(app.interiorBuilding);
        g.position.set(base.x + inRoom.x, base.y + 0.13, base.z + inRoom.z);
        g.rotation.y = Math.atan2(base.x - g.position.x, base.z - g.position.z);
        g.scale.setScalar(1.0);
        r.seated = false;
        r.target.copy(g.position);
      } else {
        // 집에 들어가 쉬는 로봇은 마을에서 보이지 않는다.
        var hide = p.atHome;
        r.seated = false;
        if (hide) {
          g.visible = false;
          if (p.homeX !== undefined) r.target.set(p.homeX, 0, p.homeZ);
        } else if (app.interior < 0) {
          r.target.set(p.x, Math.max(0, p.y || 0), p.z);
        }
        if (!hide) {
          g.scale.setScalar(1.0);
          var speed = Math.hypot(r.target.x - g.position.x, r.target.z - g.position.z) / Math.max(dt, 0.001);
          g.position.x = approach(g.position.x, r.target.x, 9, dt);
          g.position.z = approach(g.position.z, r.target.z, 9, dt);
          g.position.y = approach(g.position.y, r.target.y, 9, dt);
          var want = p.yaw || 0;
          g.rotation.y += wrapPi(want - g.rotation.y) * (1 - Math.exp(-8 * dt));
          // 바퀴·걸음
          if (r.parts && r.parts.wheels) {
            var roll = speed * dt * 2.2;
            r.parts.wheels.forEach(function (w) { w.rotation.y += roll; });
          }
          r.walk = clamp(speed * 0.5, 0, 1);
        }
      }
      // 몸짓·숨쉬기
      var bob = r.parts && r.parts.bob;
      if (bob) {
        r.hop = Math.max(0, r.hop - dt * 2.6);
        r.wave = Math.max(0, r.wave - dt * 1.4);
        r.nod = Math.max(0, r.nod - dt * 1.8);
        r.tilt = Math.max(0, r.tilt - dt * 1.4);
        var hopY = Math.abs(Math.sin((1 - r.hop) * Math.PI)) * 0.34 * r.hop;
        var breathe = Math.sin(app.clock * 2.2 + i) * 0.012;
        bob.position.y = breathe + hopY + (r.walk ? Math.abs(Math.sin(app.clock * 9 + i)) * 0.03 : 0);
        if (r.parts.arms) {
          r.parts.arms.forEach(function (arm, k) {
            var base = (r.group.userData.armsBase || [])[k] || 0;
            arm.rotation.z = base + (k === 0 ? -1 : 1) * (r.wave * 0.9 + Math.sin(app.clock * 7) * 0.06 * r.walk);
          });
        }
        if (r.parts.head) {
          r.parts.head.rotation.x = r.nod * Math.sin(app.clock * 9) * 0.25;
          r.parts.head.rotation.z = r.tilt * 0.28;
        }
      }
      // 감정 아이콘 — 가끔 보이고 위아래로 떠 있다.
      if (r.iconHolder) {
        var show = !p.atHome && app.interior < 0 && !p.ride;
        r.iconHolder.visible = show;
        if (show) {
          r.iconHolder.position.y = 1.44 + Math.sin(app.clock * 2.4 + i * 1.3) * 0.04;
          r.iconHolder.rotation.y = -g.rotation.y + app.cam.az * 0.0;
        }
      }
    });
  }

  // ------------------------------------------------------------ 손짓(터치)
  var touch = { active: false, x: 0, y: 0, startX: 0, startY: 0, at: 0, moved: false, multi: false, dist: 0, ang: 0, mx: 0, my: 0 };
  function dist2(a, b) { return Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY); }
  function angle2(a, b) { return Math.atan2(b.clientY - a.clientY, b.clientX - a.clientX); }
  canvas.addEventListener('touchstart', function (e) {
    e.preventDefault();
    if (e.touches.length === 1) {
      var t = e.touches[0];
      touch.active = true; touch.multi = false; touch.moved = false;
      touch.x = touch.startX = t.clientX; touch.y = touch.startY = t.clientY;
      touch.at = Date.now();
    } else if (e.touches.length >= 2) {
      touch.multi = true; touch.active = false;
      touch.dist = dist2(e.touches[0], e.touches[1]);
      touch.ang = angle2(e.touches[0], e.touches[1]);
      touch.mx = (e.touches[0].clientX + e.touches[1].clientX) / 2;
      touch.my = (e.touches[0].clientY + e.touches[1].clientY) / 2;
    }
  }, { passive: false });
  canvas.addEventListener('touchmove', function (e) {
    e.preventDefault();
    if (e.touches.length >= 2) {
      touch.multi = true;
      var d = dist2(e.touches[0], e.touches[1]);
      var a = angle2(e.touches[0], e.touches[1]);
      var mx = (e.touches[0].clientX + e.touches[1].clientX) / 2;
      var my = (e.touches[0].clientY + e.touches[1].clientY) / 2;
      if (touch.dist > 4 && d > 4) {
        var scale = d / touch.dist;
        if (app.eye >= 0) {
          // 1인칭에서는 확대 없이 시선만.
        } else {
          app.cam.dist = clamp(app.cam.dist / scale, 2.0, 260);
        }
      }
      var da = wrapPi(a - touch.ang);
      if (Math.abs(da) > 0.004 && Math.abs(da) < 0.6 && app.eye < 0) {
        app.cam.az -= da;
      }
      if (Math.abs(mx - touch.mx) > 0.5 || Math.abs(my - touch.my) > 0.5) {
        if (app.eye >= 0) {
          app.eyeLookYaw -= (mx - touch.mx) * 0.005;
          app.eyePitch = clamp(app.eyePitch - (my - touch.my) * 0.004, -0.9, 0.7);
        } else {
          panCamera(mx - touch.mx, my - touch.my);
        }
      }
      touch.dist = d; touch.ang = a; touch.mx = mx; touch.my = my;
      return;
    }
    if (!touch.active || e.touches.length !== 1) return;
    var t = e.touches[0];
    var dx = t.clientX - touch.x, dy = t.clientY - touch.y;
    touch.x = t.clientX; touch.y = t.clientY;
    if (Math.abs(t.clientX - touch.startX) > 8 || Math.abs(t.clientY - touch.startY) > 8) touch.moved = true;
    if (app.eye >= 0) {
      app.eyeLookYaw -= dx * 0.005;
      app.eyePitch = clamp(app.eyePitch - dy * 0.004, -0.9, 0.7);
    } else {
      app.cam.az -= dx * 0.006;
      app.cam.el = clamp(app.cam.el + dy * 0.004, 0.12, 1.42);
    }
  }, { passive: false });
  canvas.addEventListener('touchend', function (e) {
    e.preventDefault();
    if (touch.active && !touch.multi && !touch.moved && Date.now() - touch.at < 340) {
      tapAt(touch.startX, touch.startY);
    }
    touch.active = false;
    if (e.touches.length === 0) touch.multi = false;
  }, { passive: false });
  canvas.addEventListener('touchcancel', function () { touch.active = false; touch.multi = false; }, { passive: false });

  // 마우스(데스크톱 브라우저 확인용)
  var mouse = { down: false, x: 0, y: 0, moved: false, at: 0, sx: 0, sy: 0 };
  canvas.addEventListener('mousedown', function (e) { mouse.down = true; mouse.moved = false; mouse.at = Date.now(); mouse.x = mouse.sx = e.clientX; mouse.y = mouse.sy = e.clientY; });
  canvas.addEventListener('mousemove', function (e) {
    if (!mouse.down) return;
    var dx = e.clientX - mouse.x, dy = e.clientY - mouse.y;
    mouse.x = e.clientX; mouse.y = e.clientY;
    if (Math.abs(e.clientX - mouse.sx) > 6 || Math.abs(e.clientY - mouse.sy) > 6) mouse.moved = true;
    if (app.eye >= 0) { app.eyeLookYaw -= dx * 0.005; app.eyePitch = clamp(app.eyePitch - dy * 0.004, -0.9, 0.7); }
    else { app.cam.az -= dx * 0.006; app.cam.el = clamp(app.cam.el + dy * 0.004, 0.12, 1.42); }
  });
  canvas.addEventListener('mouseup', function (e) {
    if (mouse.down && !mouse.moved && Date.now() - mouse.at < 340) tapAt(mouse.sx, mouse.sy);
    mouse.down = false;
  });
  canvas.addEventListener('wheel', function (e) {
    e.preventDefault();
    if (app.eye < 0) app.cam.dist = clamp(app.cam.dist * (1 + Math.sign(e.deltaY) * 0.1), 2.0, 260);
  }, { passive: false });

  var raycaster = new T.Raycaster();
  function tapAt(cx, cy) {
    var rect = canvas.getBoundingClientRect();
    var nx = ((cx - rect.left) / rect.width) * 2 - 1;
    var ny = -((cy - rect.top) / rect.height) * 2 + 1;
    raycaster.setFromCamera(new T.Vector2(nx, ny), camera);
    // 로봇 먼저
    var robotGroups = app.robots.filter(function (r) { return r && r.group && r.group.visible; }).map(function (r) { return r.group; });
    var hits = raycaster.intersectObjects(robotGroups, true);
    if (hits.length) {
      var o = hits[0].object;
      while (o && o.parent && o.userData.petIndex === undefined) o = o.parent;
      if (o && o.userData.petIndex !== undefined) {
        bridge('pick', o.userData.petIndex | 0);
        bridge('screenTap');
        return;
      }
    }
    // 건물
    var bh = raycaster.intersectObjects(pickBoxes, false);
    if (bh.length) {
      bridge('screenTap');
      bridge('building', bh[0].object.userData.building | 0);
      return;
    }
    bridge('screenTap');
    bridge('pick', -1);
  }

  // ------------------------------------------------------------ 화면 좌표(HUD 이름표)
  function headPoint(p, i) {
    var r = app.robots[i];
    if (!r || !r.group) return null;
    if (r.group.visible === false) return null;
    if (app.interior >= 0) {
      var seated = false;
      if (app.interiorSeats) {
        for (var k = 0; k < app.interiorSeats.length; k++) if (app.interiorSeats[k].pet === i) seated = true;
      }
      if (!seated) return null;
    } else if (p && p.atHome) {
      return null;
    }
    tmpV.set(r.group.position.x, r.group.position.y + 1.18, r.group.position.z);
    tmpV.project(camera);
    if (tmpV.z < -1 || tmpV.z > 1) return null;
    var rect = canvas.getBoundingClientRect();
    var dpr = window.devicePixelRatio || 1;
    var x = (tmpV.x * 0.5 + 0.5) * rect.width * dpr;
    var y = (-tmpV.y * 0.5 + 0.5) * rect.height * dpr;
    return [x, y];
  }
  function postOverlay() {
    if (!Android) return;
    var parts = [];
    for (var i = 0; i < app.pets.length; i++) {
      var q = headPoint(app.pets[i], i);
      if (!q) { parts.push('x'); continue; }
      parts.push(Math.round(q[0]) + ',' + Math.round(q[1]));
    }
    // 화면 px 기준 — WebView 와 네이티브 뷰가 같은 크기다(HUD 가 dp 로 보정).
    bridge('overlay', parts.join(' '));
  }

  // ------------------------------------------------------------ 루프
  var last = performance.now();
  function frame(now) {
    var dt = Math.min(0.05, Math.max(0.001, (now - last) / 1000));
    last = now;
    app.clock += dt;
    try {
      animateRides(dt);
      animatePets(dt);
      animateTalks();
      updateCamera(dt);
      if (now - app.lastOverlay > 90) { app.lastOverlay = now; postOverlay(); }
      renderer.render(scene, camera);
    } catch (e) {
      if (!app.errOnce) { app.errOnce = true; fail('그리기 오류: ' + e.message); }
    }
    requestAnimationFrame(frame);
  }

  // ------------------------------------------------------------ Java → JS
  window.PetApp = {
    push: function (json) {
      try {
        var w = JSON.parse(json);
        if (!w || w.ok === false) return;
        applySnapshot(w);
        if (!app.ready) { app.ready = true; bridge('ready'); }
        if (app.interior >= 0 && app.interiorBuilding) bridge('buildingInfo', buildingInfoText(app.interiorBuilding));
      } catch (e) {
        fail('장면 JSON 오류: ' + e.message);
      }
    },
    setEye: function (id) {
      id = id | 0;
      if (id < 0 || id >= app.pets.length) { app.eye = -1; return; }
      app.eye = id;
      app.eyeLookYaw = 0;
      app.eyePitch = -0.05;
      bridge('eyeChanged', id);
    },
    enterBuilding: function (id) { enterBuilding(id | 0); },
    exitInterior: function () { exitInterior(); },
    home: function () {
      app.eye = -1;
      exitInterior();
      app.cam.az = -0.30; app.cam.el = 0.74; app.cam.dist = 132; app.cam.tx = -10; app.cam.tz = 6;
    },
    look: function (name) { // front · side · top · park · circuit · coop
      app.eye = -1;
      exitInterior();
      if (name === 'top') { app.cam.el = 1.38; app.cam.dist = 250; app.cam.tx = -10; app.cam.tz = 0; }
      else if (name === 'park') { app.cam.el = 0.55; app.cam.dist = 90; app.cam.tx = 22; app.cam.tz = -54; }
      else if (name === 'coop') { app.cam.el = 0.5; app.cam.dist = 60; app.cam.tx = -86; app.cam.tz = -38; }
      else if (name === 'circuit') { app.cam.el = 0.6; app.cam.dist = 150; app.cam.tx = 0; app.cam.tz = 60; }
      else { app.cam.el = 0.60; app.cam.dist = 96; app.cam.tx = -8; app.cam.tz = 2; }
    },
    pause: function () {},
    resume: function () { last = performance.now(); }
  };

  window.__screen = function (i) {
    var q = headPoint(app.pets[i], i);
    return q ? [q[0] / (window.devicePixelRatio || 1), q[1] / (window.devicePixelRatio || 1)] : null;
  };

  // 디버그(헤드리스 검사용) — 앱 동작에는 쓰지 않는다.
  window.__peek = function () {
    return {
      interior: app.interior, seats: app.interiorSeats,
      robot0: app.robots[0] ? {
        vis: app.robots[0].group.visible,
        pos: app.robots[0].group.position.toArray(),
        parentVis: app.robots[0].group.parent ? app.robots[0].group.parent.visible : null,
        hidden: app.hidden ? app.hidden.length : -1
      } : null,
      cam: camera.position.toArray()
    };
  };

  // 로봇 그룹에 petIndex 를 붙인다(레이캐스트에서 찾기).
  var origMake = makeRobot;
  makeRobot = function (p, i) {
    var r = origMake(p, i);
    if (r && r.group) r.group.userData.petIndex = i;
    return r;
  };

  app.cam.el = 0.74;
  app.cam.dist = 132;
  updateCamera(0.016);
  // 화면이 준비됐다고 알린다 — Java 가 마지막 스냅샷을 다시 밀어 준다.
  setTimeout(function () { bridge('ready'); }, 0);
  requestAnimationFrame(frame);
})();
