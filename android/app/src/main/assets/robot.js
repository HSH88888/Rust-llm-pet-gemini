/*!
 * robot.js — 클로드판(Rust-llm-pet-claude) 로봇 리그 그대로.
 *
 * 트레드(캐터필러)·사각 섀시·집게 팔·쌍안경 헤드(유리 렌즈)·개성 안테나 4종·
 * 가슴 9×7 도트매트릭스 LED·바닥 그림자·선택 링·머리 위 이름+보유 금액 표·말풍선.
 * 판단은 러스트(엔진)가 하고, 여기서는 state.face/motion/chest 를 그대로 재생만 한다.
 *
 * 쓰는 쪽: window.PetRig.Robot(p, parent) — parent 는 MV.root 같은 THREE.Group.
 */
(function () {
  'use strict';
  var T = window.THREE;
  function clamp(v, lo, hi) { return v < lo ? lo : (v > hi ? hi : v); }
  function approach(cur, target, rate, dt) {
    return cur + (target - cur) * clamp(1 - Math.exp(-rate * dt), 0, 1);
  }
  function wrapAngle(a) {
    while (a > Math.PI) a -= Math.PI * 2;
    while (a < -Math.PI) a += Math.PI * 2;
    return a;
  }
  var geoCache = {};
  // 가슴 LED 프레임 표 — Java 가 화면을 띄운 뒤 window.__CHEST__ 로 넣어 준다(늦게 와도 된다).
  var CHEST = window.__CHEST__ || null;
  function chestTable() {
    if (!CHEST) CHEST = window.__CHEST__ || null;
    return CHEST;
  }

  function css(rgb) {
    if (!rgb) return '#ffc48c';
    if (rgb.isColor) {
      return 'rgb(' + Math.round(rgb.r * 255) + ',' + Math.round(rgb.g * 255) + ',' + Math.round(rgb.b * 255) + ')';
    }
    if (rgb.length < 3) return '#ffc48c';
    return 'rgb(' + Math.round(rgb[0]) + ',' + Math.round(rgb[1]) + ',' + Math.round(rgb[2]) + ')';
  }
  function shade(rgb, f) {
    var r = clamp((rgb && rgb[0] || 255) * f, 0, 255);
    var g = clamp((rgb && rgb[1] || 200) * f, 0, 255);
    var b = clamp((rgb && rgb[2] || 150) * f, 0, 255);
    return new T.Color(r / 255, g / 255, b / 255);
  }

  function roundedBoxGeo(w, h, d, r) {
    var key = [w, h, d, r].join('/');
    if (geoCache[key]) return geoCache[key];
    var shape = new T.Shape();
    var x = -w / 2;
    var y = -h / 2;
    shape.moveTo(x + r, y);
    shape.lineTo(x + w - r, y);
    shape.quadraticCurveTo(x + w, y, x + w, y + r);
    shape.lineTo(x + w, y + h - r);
    shape.quadraticCurveTo(x + w, y + h, x + w - r, y + h);
    shape.lineTo(x + r, y + h);
    shape.quadraticCurveTo(x, y + h, x, y + h - r);
    shape.lineTo(x, y + r);
    shape.quadraticCurveTo(x, y, x + r, y);
    var geo = new T.ExtrudeGeometry(shape, {
      depth: Math.max(0.01, d - 0.02),
      bevelEnabled: true,
      bevelSize: 0.012,
      bevelThickness: 0.012,
      bevelSegments: 2,
      curveSegments: 4
    });
    geo.translate(0, 0, -(d - 0.02) / 2);
    geo.computeVertexNormals();
    geoCache[key] = geo;
    return geo;
  }
  function boxGeo(w, h, d) {
    var key = 'b' + w + '/' + h + '/' + d;
    if (!geoCache[key]) geoCache[key] = new T.BoxGeometry(w, h, d);
    return geoCache[key];
  }
  function cylGeo(rt, rb, h, seg) {
    var key = 'c' + rt + '/' + rb + '/' + h + '/' + seg;
    if (!geoCache[key]) geoCache[key] = new T.CylinderGeometry(rt, rb, h, seg || 10);
    return geoCache[key];
  }
  function sphereGeo(r) {
    var key = 's' + r;
    if (!geoCache[key]) geoCache[key] = new T.SphereGeometry(r, 10, 8);
    return geoCache[key];
  }

  var shadowTex = (function () {
    var c = document.createElement('canvas');
    c.width = 128;
    c.height = 128;
    var g = c.getContext('2d');
    var grad = g.createRadialGradient(64, 64, 4, 64, 64, 62);
    grad.addColorStop(0, 'rgba(48,30,20,0.92)');
    grad.addColorStop(0.55, 'rgba(48,30,20,0.45)');
    grad.addColorStop(1, 'rgba(48,30,20,0)');
    g.fillStyle = grad;
    g.fillRect(0, 0, 128, 128);
    return new T.CanvasTexture(c);
  })();

  function LensCanvas() {
    this.canvas = document.createElement('canvas');
    this.canvas.width = 128;
    this.canvas.height = 128;
    this.ctx = this.canvas.getContext('2d');
    this.tex = new T.CanvasTexture(this.canvas);
  }
  LensCanvas.prototype.draw = function (eye, colorHex) {
    var g = this.ctx;
    g.clearRect(0, 0, 128, 128);
    g.fillStyle = colorHex;
    g.strokeStyle = colorHex;
    g.shadowColor = colorHex;
    g.shadowBlur = 18;
    g.lineWidth = 9;
    g.lineCap = 'round';
    g.lineJoin = 'round';
    var cx = 64;
    var cy = 64;
    switch (eye) {
      case 'happy_arc':
      case 'crescent':
        g.beginPath();
        g.arc(cx, cy + 8, 34, Math.PI * 1.12, Math.PI * 1.88);
        g.stroke();
        break;
      case 'closed':
        g.beginPath();
        g.moveTo(cx - 32, cy);
        g.lineTo(cx + 32, cy);
        g.stroke();
        break;
      case 'wink':
        g.beginPath();
        g.arc(cx - 6, cy + 4, 30, Math.PI * 1.1, Math.PI * 1.9);
        g.stroke();
        g.beginPath();
        g.arc(cx + 18, cy + 6, 7, 0, Math.PI * 2);
        g.fill();
        break;
      case 'wide':
        g.beginPath();
        g.arc(cx, cy, 40, 0, Math.PI * 2);
        g.stroke();
        g.beginPath();
        g.arc(cx, cy, 16, 0, Math.PI * 2);
        g.fill();
        break;
      case 'half':
        g.beginPath();
        g.arc(cx, cy + 10, 30, Math.PI, Math.PI * 2);
        g.fill();
        break;
      case 'squint':
        g.beginPath();
        g.moveTo(cx - 32, cy - 10);
        g.lineTo(cx + 30, cy + 2);
        g.stroke();
        break;
      case 'cross':
        g.beginPath();
        g.moveTo(cx - 26, cy - 26);
        g.lineTo(cx + 26, cy + 26);
        g.moveTo(cx + 26, cy - 26);
        g.lineTo(cx - 26, cy + 26);
        g.stroke();
        break;
      case 'spiral':
        g.beginPath();
        for (var i = 0; i < 90; i++) {
          var a = i * 0.32;
          var r = 2 + i * 0.32;
          var px = cx + Math.cos(a) * r;
          var py = cy + Math.sin(a) * r;
          if (i === 0) g.moveTo(px, py); else g.lineTo(px, py);
        }
        g.stroke();
        break;
      case 'star':
        g.beginPath();
        for (var k = 0; k < 10; k++) {
          var ang = -Math.PI / 2 + k * Math.PI / 5;
          var rad = k % 2 === 0 ? 40 : 16;
          var sx = cx + Math.cos(ang) * rad;
          var sy = cy + Math.sin(ang) * rad;
          if (k === 0) g.moveTo(sx, sy); else g.lineTo(sx, sy);
        }
        g.closePath();
        g.fill();
        break;
      case 'heart':
        g.beginPath();
        g.moveTo(cx, cy + 30);
        g.bezierCurveTo(cx - 44, cy + 2, cx - 30, cy - 34, cx - 10, cy - 24);
        g.bezierCurveTo(cx - 2, cy - 20, cx, cy - 12, cx, cy - 8);
        g.bezierCurveTo(cx, cy - 12, cx + 2, cy - 20, cx + 10, cy - 24);
        g.bezierCurveTo(cx + 30, cy - 34, cx + 44, cy + 2, cx, cy + 30);
        g.closePath();
        g.fill();
        break;
      case 'tear':
        g.beginPath();
        g.arc(cx, cy - 4, 24, 0, Math.PI * 2);
        g.fill();
        g.beginPath();
        g.moveTo(cx + 26, cy + 16);
        g.bezierCurveTo(cx + 40, cy + 34, cx + 38, cy + 44, cx + 26, cy + 44);
        g.bezierCurveTo(cx + 14, cy + 44, cx + 12, cy + 34, cx + 26, cy + 16);
        g.fill();
        break;
      case 'dot':
        g.beginPath();
        g.arc(cx, cy, 14, 0, Math.PI * 2);
        g.fill();
        break;
      case 'sparkle':
        g.beginPath();
        g.arc(cx, cy, 18, 0, Math.PI * 2);
        g.fill();
        g.beginPath();
        g.moveTo(cx, cy - 44);
        g.lineTo(cx + 7, cy - 24);
        g.lineTo(cx, cy - 18);
        g.lineTo(cx - 7, cy - 24);
        g.closePath();
        g.fill();
        break;
      default:
        g.beginPath();
        g.arc(cx, cy, 26, 0, Math.PI * 2);
        g.fill();
        g.beginPath();
        g.arc(cx + 9, cy - 9, 8, 0, Math.PI * 2);
        g.fillStyle = '#ffffff';
        g.shadowBlur = 0;
        g.fill();
        break;
    }
    this.tex.needsUpdate = true;
  };

  function Robot(p, parent) {
    this._parent = parent;
    this.id = p.id;
    this.group = new T.Group();
    this.body = new T.Group();
    this.head = new T.Group();
    this.arms = [];
    this.antennas = [];
    this.tips = [];
    this.wheels = [];
    this.cur = { x: p.x || 0, y: p.y || 0, z: p.z || 0 };
    this.target = { x: p.x || 0, y: p.y || 0, z: p.z || 0 };
    // v4.1.3 — 스냅숏을 이어 그릴 때의 속도(감쇠 용수철). 0.5초 틱 마디에서 속도가
    // 툭 바뀌지 않고 이어지게 하려고 속도를 따로 들고 있는다.
    this.vx = 0;
    this.vz = 0;
    this.tx = p.x || 0;
    this.tz = p.z || 0;
    this.smooth = false;
    this.tracked = false;
    this.face = Math.PI - (p.yaw !== undefined ? p.yaw : (Math.PI / 2 - (p.face || 0)));
    this.targetFace = this.face;
    this.stateId = -1;
    this.data = p;
    this.pulse = Math.random() * 6.28;
    this.lastX = this.cur.x;
    this.lastZ = this.cur.z;
    this.speed = 0;
    this.effects = [];
    this.nextEffect = 1 + Math.random() * 2;
    this.lens = [new LensCanvas(), new LensCanvas()];
    this.mouthCanvas = document.createElement('canvas');
    this.mouthCanvas.width = 192;
    this.mouthCanvas.height = 64;
    this.mouthCtx = this.mouthCanvas.getContext('2d');
    this.mouthTex = new T.CanvasTexture(this.mouthCanvas);
    this.build(p);
  }

  Robot.prototype.build = function (p) {
    var bodyColor = shade(p.color, 0.72);
    var accentColor = shade(p.accent, 0.88);
    this.bodyMat = new T.MeshStandardMaterial({
      color: bodyColor, metalness: 0.48, roughness: 0.48
    });
    this.darkMat = new T.MeshStandardMaterial({
      color: new T.Color(0x23232c), metalness: 0.72, roughness: 0.34
    });
    this.accentMat = new T.MeshStandardMaterial({
      color: accentColor, metalness: 0.3, roughness: 0.6
    });
    this.ledMat = new T.MeshBasicMaterial({ color: 0xffd27a });
    this.ledMat2 = new T.MeshBasicMaterial({ color: 0xfff0c0 });
    this.glassMat = new T.MeshStandardMaterial({
      color: new T.Color(0x0c0c12), metalness: 0.9, roughness: 0.12
    });

    // ---- 캐터필러 궤도 2개
    var self = this;
    [-1, 1].forEach(function (side) {
      var tread = new T.Mesh(boxGeo(0.22, 0.2, 0.52), self.darkMat);
      tread.position.set(side * 0.29, 0.12, 0);
      tread.castShadow = true;
      tread.receiveShadow = true;
      self.body.add(tread);
      // 무한궤도 이빨
      var beltMat = new T.MeshStandardMaterial({
        color: shade(p.accent, 0.55), metalness: 0.5, roughness: 0.6
      });
      var belt = new T.Mesh(boxGeo(0.235, 0.055, 0.46), beltMat);
      belt.position.set(side * 0.29, 0.185, 0);
      self.body.add(belt);
      for (var w = -1; w <= 1; w += 2) {
        var gear = new T.Mesh(cylGeo(0.075, 0.075, 0.06, 14), self.darkMat);
        gear.rotation.z = Math.PI / 2;
        gear.position.set(side * 0.4, 0.11, w * 0.16);
        self.body.add(gear);
        var hub = new T.Mesh(cylGeo(0.026, 0.026, 0.07, 10), self.ledMat);
        hub.rotation.z = Math.PI / 2;
        hub.position.set(side * 0.43, 0.11, w * 0.16);
        self.body.add(hub);
        self.wheels.push(gear);
      }
    });

    // ---- 섀시
    var chassis = new T.Mesh(roundedBoxGeo(0.64, 0.38, 0.42, 0.08), this.bodyMat);
    chassis.position.set(0, 0.46, 0);
    chassis.castShadow = true;
    chassis.receiveShadow = true;
    this.body.add(chassis);

    var bumper = new T.Mesh(roundedBoxGeo(0.62, 0.075, 0.4, 0.03), this.accentMat);
    bumper.position.set(0, 0.255, 0);
    this.body.add(bumper);

    var collar = new T.Mesh(roundedBoxGeo(0.5, 0.1, 0.34, 0.04), this.darkMat);
    collar.position.set(0, 0.71, 0);
    this.body.add(collar);

    var topPlate = new T.Mesh(roundedBoxGeo(0.5, 0.035, 0.32, 0.02), this.accentMat);
    topPlate.position.set(0, 0.665, 0);
    this.body.add(topPlate);

    var rivetMat = new T.MeshStandardMaterial({ color: new T.Color(0x6a5a52), metalness: 0.8, roughness: 0.35 });
    [[-0.27, 0.33], [0.27, 0.33], [-0.27, 0.61], [0.27, 0.61]].forEach(function (rv) {
      var r = new T.Mesh(new T.SphereGeometry(0.016, 6, 5), rivetMat);
      r.position.set(rv[0], rv[1], 0.212);
      self.body.add(r);
    });

    // ---- 가슴 LED 패널
    var panel = new T.Mesh(roundedBoxGeo(0.36, 0.32, 0.05, 0.03), this.glassMat);
    panel.position.set(0, 0.5, 0.21);
    this.body.add(panel);

    // 가슴 LED 창 — 9×7 점 화면. 프레임은 러스트(chest.rs)가 계산해 둔 것을 재생만 한다.
    this.chestCanvas = document.createElement('canvas');
    this.chestCanvas.width = 9 * 8;
    this.chestCanvas.height = 7 * 8;
    this.chestTex = new T.CanvasTexture(this.chestCanvas);
    this.chestTex.minFilter = T.LinearFilter;
    // 유리 패널 앞면(0.21 + 0.015 + 베벨 0.012 = 0.237)과 1mm 차이면 먼 거리에서
    // 깊이 정밀도에 밀려 검은 유리가 LED 를 덮는다(가슴 표시창이 사라져 보이던 원인).
    // 9mm 앞으로 두고 깊이 쓰기를 꺼서 어떤 거리에서도 점이 유리에 가리지 않게 한다.
    var chestScreen = new T.Mesh(new T.PlaneGeometry(0.3, 0.233),
      new T.MeshBasicMaterial({ map: this.chestTex, transparent: true, depthWrite: false }));
    chestScreen.position.set(0, 0.505, 0.246);
    chestScreen.renderOrder = 12;
    this.body.add(chestScreen);
    this.chestFrame = -1;
    this.chestKey = '';

    // ---- 갑판 표시창(입) — 로봇은 말하지 않고 LED 로만 표정을 낸다
    //  v4.1.3 — 가슴 LED 창(0.246)이 v4.1.2 에서 유리 앞으로 나오면서(9mm) 이 입(0.243)을
    //  통째로 가렸다. 가슴 LED 가 켜지면 웃는 입이 사라져 버려서, 입을 LED **앞**(0.252)으로
    //  옮겼다(claude 판과 같은 순서: 유리 → LED → 입).  둘 다 보인다.
    var mouth = new T.Mesh(
      new T.PlaneGeometry(0.32, 0.11),
      new T.MeshBasicMaterial({ map: this.mouthTex, transparent: true, depthWrite: false })
    );
    mouth.position.set(0, 0.41, 0.252);
    mouth.renderOrder = 13;
    this.body.add(mouth);

    // ---- 집게 팔 2개
    [-1, 1].forEach(function (side) {
      var shoulder = new T.Group();
      shoulder.position.set(side * 0.34, 0.6, 0);
      var joint = new T.Mesh(cylGeo(0.05, 0.05, 0.07, 12), self.darkMat);
      joint.rotation.z = Math.PI / 2;
      shoulder.add(joint);
      var upper = new T.Mesh(roundedBoxGeo(0.08, 0.2, 0.1, 0.03), self.bodyMat);
      upper.position.set(0, -0.11, 0);
      upper.castShadow = true;
      shoulder.add(upper);
      var elbow = new T.Mesh(sphereGeo(0.045), self.darkMat);
      elbow.position.set(0, -0.23, 0);
      shoulder.add(elbow);
      var fore = new T.Mesh(roundedBoxGeo(0.07, 0.18, 0.08, 0.025), self.bodyMat);
      fore.position.set(0, -0.33, 0);
      shoulder.add(fore);
      var claw = new T.Group();
      claw.position.set(0, -0.44, 0);
      [-1, 1].forEach(function (s2) {
        var finger = new T.Mesh(boxGeo(0.028, 0.09, 0.03), self.darkMat);
        finger.position.set(s2 * 0.035, -0.025, 0);
        finger.rotation.z = s2 * 0.35;
        claw.add(finger);
      });
      var wrist = new T.Mesh(sphereGeo(0.02), self.ledMat);
      claw.add(wrist);
      shoulder.add(claw);
      shoulder.userData.side = side;
      self.body.add(shoulder);
      self.arms.push(shoulder);
    });

    // ---- 목 + 쌍안경 카메라 헤드
    var neck = new T.Mesh(cylGeo(0.055, 0.065, 0.13, 12), this.darkMat);
    neck.position.set(0, 0.81, 0);
    this.body.add(neck);

    this.head.position.set(0, 0.93, 0);
    this.body.add(this.head);
    var housing = new T.Mesh(roundedBoxGeo(0.56, 0.28, 0.28, 0.06), this.bodyMat);
    housing.castShadow = true;
    this.head.add(housing);
    var brow = new T.Mesh(roundedBoxGeo(0.5, 0.05, 0.05, 0.02), this.accentMat);
    brow.position.set(0, 0.15, 0.1);
    this.head.add(brow);

    this.pupils = [];
    var selfHead = this;
    [-1, 1].forEach(function (side, idx) {
      var barrel = new T.Mesh(cylGeo(0.078, 0.088, 0.1, 16), selfHead.darkMat);
      barrel.rotation.x = Math.PI / 2;
      barrel.position.set(side * 0.115, 0.0, 0.14);
      selfHead.head.add(barrel);
      var bezel = new T.Mesh(new T.TorusGeometry(0.08, 0.013, 6, 14), selfHead.accentMat);
      bezel.position.set(side * 0.115, 0, 0.192);
      selfHead.head.add(bezel);
      var glass = new T.Mesh(new T.CircleGeometry(0.074, 20), selfHead.glassMat);
      glass.position.set(side * 0.115, 0, 0.188);
      selfHead.head.add(glass);
      var pupil = new T.Mesh(
        new T.PlaneGeometry(0.12, 0.12),
        new T.MeshBasicMaterial({
          map: selfHead.lens[idx].tex, transparent: true, depthWrite: false
        })
      );
      pupil.position.set(side * 0.115, 0, 0.195);
      selfHead.head.add(pupil);
      selfHead.pupils.push(pupil);
    });

    // ---- 개성 안테나 4종 (끝에 신호 램프)
    var style = p.id % 4;
    var tipMat = new T.MeshBasicMaterial({ color: 0xffd27a });
    if (style === 0) {
      var stalk = new T.Mesh(cylGeo(0.01, 0.012, 0.26, 8), this.darkMat);
      stalk.position.set(0, 0.26, -0.02);
      this.head.add(stalk);
      var tip = new T.Mesh(sphereGeo(0.026), tipMat);
      tip.position.set(0, 0.39, -0.02);
      this.head.add(tip);
      this.tips.push(tip);
    } else if (style === 1) {
      [-0.09, 0.09].forEach(function (sx) {
        var st = new T.Mesh(cylGeo(0.008, 0.01, 0.18, 6), self.darkMat);
        st.position.set(sx, 0.22, castZ(sx));
        self.head.add(st);
        var tp = new T.Mesh(sphereGeo(0.022), tipMat);
        tp.position.set(sx, 0.32, castZ(sx));
        self.head.add(tp);
        self.tips.push(tp);
      });
    } else if (style === 2) {
      var mast = new T.Mesh(cylGeo(0.01, 0.012, 0.16, 8), this.darkMat);
      mast.position.set(0, 0.21, -0.03);
      this.head.add(mast);
      var dish = new T.Mesh(cylGeo(0.09, 0.09, 0.012, 16), this.accentMat);
      dish.position.set(0, 0.3, -0.03);
      dish.rotation.x = -0.5;
      this.head.add(dish);
      var dtip = new T.Mesh(sphereGeo(0.025), tipMat);
      dtip.position.set(0, 0.33, 0.05);
      this.head.add(dtip);
      this.tips.push(dtip);
    } else {
      var stalk2 = new T.Mesh(cylGeo(0.012, 0.012, 0.13, 8), this.darkMat);
      stalk2.position.set(0, 0.19, -0.02);
      this.head.add(stalk2);
      var ball = new T.Mesh(sphereGeo(0.045), tipMat);
      ball.position.set(0, 0.28, -0.02);
      this.head.add(ball);
      this.tips.push(ball);
    }

    // ---- 바닥 그림자 + 선택 링
    this.shadow = new T.Mesh(
      new T.PlaneGeometry(1.0, 1.0),
      new T.MeshBasicMaterial({ color: 0x4a3428, map: shadowTex, transparent: true, depthWrite: false, opacity: 0.85 })
    );
    this.shadow.rotation.x = -Math.PI / 2;
    this.shadow.position.y = 0.012;
    this.group.add(this.shadow);

    this.ring = new T.Mesh(
      new T.TorusGeometry(0.44, 0.014, 6, 28),
      new T.MeshBasicMaterial({ color: 0xffc440, transparent: true, opacity: 0.9 })
    );
    this.ring.rotation.x = -Math.PI / 2;
    this.ring.position.y = 0.02;
    this.ring.visible = false;
    this.group.add(this.ring);

    this.group.add(this.body);
    this.pickables = [chassis, housing];
    for (var pi = 0; pi < this.pickables.length; pi++) {
      this.pickables[pi].userData.petId = this.id;
    }

    // ---- 머리 위 이름·보유 금액 표 (v1.3.0 경제 HUD)
    this.labelCanvas = document.createElement('canvas');
    this.labelCanvas.width = 384;
    this.labelCanvas.height = 96;
    this.labelCtx = this.labelCanvas.getContext('2d');
    this.labelTex = new T.CanvasTexture(this.labelCanvas);
    this.labelTex.minFilter = T.LinearFilter;
    this.label = new T.Sprite(new T.SpriteMaterial({
      map: this.labelTex, transparent: true, depthWrite: false
    }));
    this.label.scale.set(1.42, 0.355, 1);
    this.label.position.set(0, 1.62, 0);
    this.group.add(this.label);

    // ---- 말풍선(내기 제안·판정) — 필요할 때만 보인다
    this.bubbleCanvas = document.createElement('canvas');
    this.bubbleCanvas.width = 512;
    this.bubbleCanvas.height = 160;
    this.bubbleCtx = this.bubbleCanvas.getContext('2d');
    this.bubbleTex = new T.CanvasTexture(this.bubbleCanvas);
    this.bubble = new T.Sprite(new T.SpriteMaterial({
      map: this.bubbleTex, transparent: true, depthWrite: false
    }));
    this.bubble.scale.set(1.9, 0.59, 1);
    this.bubble.position.set(0, 2.28, 0);
    this.bubble.visible = false;
    this.group.add(this.bubble);

       var host = this._parent || (window.MV && MV.root) || window.__stage;
    host.add(this.group);
  };

  /** 참: 만 원 단위 금액 표기 — 1,024만 / 9,800원 */
  function moneyText(n) {
    n = Math.max(0, Math.round(n || 0));
    var s = String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ',');
    if (n >= 10000) {
      var man = Math.round(n / 10000);
      return String(man).replace(/\B(?=(\d{3})+(?!\d))/g, ',') + '만';
    }
    return s + '원';
  }

  /** 머리 위 이름·금액을 다시 그린다(금액이 바뀔 때만). */
  Robot.prototype.drawLabel = function (p) {
    var text = (p.role === 'referee' ? '심판 ' : (p.role === 'merchant' ? '상인 ' : '')) + p.name;
    var key = text + '|' + p.money;
    if (this.labelKey === key) return;
    this.labelKey = key;
    var g = this.labelCtx;
    var w = this.labelCanvas.width;
    var h = this.labelCanvas.height;
    g.clearRect(0, 0, w, h);
    var pad = 10;
    g.fillStyle = p.role === 'villager' || !p.role ? 'rgba(255,252,244,0.88)' : 'rgba(255,240,214,0.92)';
    var r = 22;
    g.beginPath();
    g.moveTo(pad + r, pad);
    g.lineTo(w - pad - r, pad);
    g.quadraticCurveTo(w - pad, pad, w - pad, pad + r);
    g.lineTo(w - pad, h - pad - r);
    g.quadraticCurveTo(w - pad, h - pad, w - pad - r, h - pad);
    g.lineTo(pad + r, h - pad);
    g.quadraticCurveTo(pad, h - pad, pad, h - pad - r);
    g.lineTo(pad, pad + r);
    g.quadraticCurveTo(pad, pad, pad + r, pad);
    g.fill();
    g.textBaseline = 'middle';
    g.textAlign = 'left';
    g.font = 'bold 36px "Noto Sans KR", Roboto, sans-serif';
    g.fillStyle = '#3a2e3c';
    g.fillText(text, pad + 18, h / 2);
    g.textAlign = 'right';
    g.fillStyle = p.money < 500000 ? '#b0402e' : '#1d5c3a';
    g.fillText(moneyText(p.money), w - pad - 18, h / 2);
    this.labelTex.needsUpdate = true;
  };

  /** 말풍선 한 줄 — 내기 제안·판정을 머리 위에 띄운다. */
  Robot.prototype.say = function (text, ms) {
    var g = this.bubbleCtx;
    var w = this.bubbleCanvas.width;
    var h = this.bubbleCanvas.height;
    g.clearRect(0, 0, w, h);
    g.fillStyle = 'rgba(255,252,244,0.95)';
    g.strokeStyle = 'rgba(150,120,90,0.35)';
    g.lineWidth = 4;
    var r = 28;
    g.beginPath();
    g.moveTo(6 + r, 6);
    g.lineTo(w - 6 - r, 6);
    g.quadraticCurveTo(w - 6, 6, w - 6, 6 + r);
    g.lineTo(w - 6, h - 6 - r);
    g.quadraticCurveTo(w - 6, h - 6, w - 6 - r, h - 6);
    g.lineTo(6 + r, h - 6);
    g.quadraticCurveTo(6, h - 6, 6, h - 6 - r);
    g.lineTo(6, 6 + r);
    g.quadraticCurveTo(6, 6, 6 + r, 6);
    g.closePath();
    g.fill();
    g.stroke();
    g.fillStyle = '#3a2e3c';
    g.font = 'bold 40px "Noto Sans KR", Roboto, sans-serif';
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    var msg = String(text || '');
    // 너무 길면 두 줄로 나눈다
    if (msg.length > 16) {
      var cut = msg.length >> 1;
      g.font = 'bold 34px "Noto Sans KR", Roboto, sans-serif';
      g.fillText(msg.slice(0, cut), w / 2, h / 2 - 26);
      g.fillText(msg.slice(cut), w / 2, h / 2 + 26);
    } else {
      g.fillText(msg, w / 2, h / 2);
    }
    this.bubbleTex.needsUpdate = true;
    this.bubble.visible = true;
    this.bubbleUntil = performance.now() + (ms || 2400);
  };

  function castZ(sx) { return sx > 0 ? 0.02 : -0.02; }

  Robot.prototype.apply = function (p, animate) {
    this.data = p;
    this.drawLabel(p);
    this.label.visible = true;
    this.target.x = p.x;
    this.target.y = p.y;
    this.target.z = p.z;
    this.targetFace = Math.PI - (p.yaw !== undefined ? p.yaw : (Math.PI / 2 - (p.face || 0)));
    if (!animate) {
      this.cur.x = p.x;
      this.cur.y = p.y;
      this.cur.z = p.z;
      this.face = this.targetFace;
    }
    if (p.state.id !== this.stateId) {
      this.stateId = p.state.id;
      this.paint(p);
    }
    this.tint(p);
  };

  Robot.prototype.tint = function (p) {
    var c = p.state.color || [255, 200, 120];
    var a = p.state.accent || [255, 236, 180];
    if (this.stateColor !== c.join(',')) {
      this.stateColor = c.join(',');
      this.ledMat.color.setRGB(c[0] / 255, c[1] / 255, c[2] / 255);
      this.ledMat2.color.setRGB(
        Math.min(1, (c[0] + 60) / 255),
        Math.min(1, (c[1] + 60) / 255),
        Math.min(1, (c[2] + 60) / 255)
      );
      this.ring.material.color.setRGB(a[0] / 255, a[1] / 255, a[2] / 255);
      for (var i = 0; i < this.tips.length; i++) this.tips[i].material = this.ledMat;
      this.lensDirty = true;
    }
    this.gaugeVals = [
      clamp(p.energy || 0, 0, 1),
      clamp(p.confidence || 0, 0, 1),
      clamp((p.state.id % 4) / 3, 0.08, 1)
    ];
  };

  /** 가슴 LED 한 프레임 — 프레임이 바뀔 때만 다시 그린다. */
  Robot.prototype.drawChest = function (now) {
    var ch = this.data && this.data.chest;
    var CT = chestTable();
    if (!ch || !CT || !CT.states) return;
    var entry = CT.states[ch.id] || CT.states[0];
    var fps = (entry.fps || 5) * (ch.speed || 1);
    var n = entry.f.length;
    var fi = Math.floor((now / 1000) * fps + (ch.phase || 0) * n) % n;
    var key = ch.id + '/' + ch.glow + '/' + ch.color.join(',');
    if (fi === this.chestFrame && key === this.chestKey) return;
    this.chestFrame = fi;
    this.chestKey = key;
    var g = this.chestCanvas.getContext('2d');
    var W = CT.w || 9;
    var H = CT.h || 7;
    var cell = this.chestCanvas.width / W;
    var frameStr = entry.f[fi];
    g.fillStyle = '#16131f';
    g.fillRect(0, 0, this.chestCanvas.width, this.chestCanvas.height);
    var c = ch.color;
    var glow = ch.glow === undefined ? 1 : ch.glow;
    for (var y = 0; y < H; y++) {
      for (var x = 0; x < W; x++) {
        var v = frameStr.charCodeAt(y * W + x) - 48;
        if (v > 0) {
          var k = (v / 9) * glow;
          g.fillStyle = 'rgba(' + Math.min(255, c[0] + 40) + ',' + Math.min(255, c[1] + 40) + ',' + Math.min(255, c[2] + 40) + ',' + (0.25 + 0.75 * k).toFixed(2) + ')';
        } else {
          g.fillStyle = 'rgba(255,255,255,0.06)';
        }
        g.fillRect(x * cell + 1, y * cell + 1, cell - 2, cell - 2);
      }
    }
    this.chestTex.needsUpdate = true;
  };

  Robot.prototype.paint = function (p) {
    var face = p.state.face || {};
    var c = p.state.color || [255, 200, 120];
    var hex = css(c);
    for (var i = 0; i < this.lens.length; i++) {
      this.lens[i].draw(face.eye || 'round', hex);
    }
    this.drawMouth(face.mouth || 'smile', face.mouthOpen || 0.2, face.mouthWidth || 1, hex);
  };

  Robot.prototype.drawMouth = function (mouth, open, width, hex) {
    var g = this.mouthCtx;
    var w = this.mouthCanvas.width;
    var h = this.mouthCanvas.height;
    g.clearRect(0, 0, w, h);
    g.strokeStyle = hex;
    g.fillStyle = hex;
    g.shadowColor = hex;
    g.shadowBlur = 10;
    g.lineWidth = 7;
    g.lineCap = 'round';
    var cx = w / 2;
    var cy = h / 2;
    var halfW = 40 * width;
    var o = open * 34;
    g.lineWidth = 11;
    g.shadowBlur = 16;
    switch (mouth) {
      case 'open_smile':
      case 'grin':
        g.beginPath();
        g.moveTo(cx - halfW, cy - 4);
        g.quadraticCurveTo(cx, cy + 8 + o * 1.4, cx + halfW, cy - 4);
        g.closePath();
        g.fill();
        break;
      case 'small_o':
        g.beginPath();
        g.arc(cx, cy, 8 + o * 0.6, 0, Math.PI * 2);
        g.fill();
        break;
      case 'gasp':
        g.beginPath();
        g.ellipse(cx, cy, 14, 18, 0, 0, Math.PI * 2);
        g.fill();
        break;
      case 'wavy':
        g.beginPath();
        g.moveTo(cx - halfW, cy);
        g.bezierCurveTo(cx - halfW / 2, cy - 12, cx - 10, cy + 12, cx, cy);
        g.bezierCurveTo(cx + 10, cy - 12, cx + halfW / 2, cy + 12, cx + halfW, cy);
        g.stroke();
        break;
      case 'flat':
        g.beginPath();
        g.moveTo(cx - halfW * 0.7, cy);
        g.lineTo(cx + halfW * 0.7, cy);
        g.stroke();
        break;
      case 'pout':
        g.beginPath();
        g.arc(cx, cy + 8, 14, Math.PI * 1.15, Math.PI * 1.85);
        g.stroke();
        break;
      case 'frown':
        g.beginPath();
        g.arc(cx, cy + 16, 22, Math.PI * 1.2, Math.PI * 1.8);
        g.stroke();
        break;
      case 'cat':
        g.beginPath();
        g.arc(cx - 14, cy, 13, 0, Math.PI);
        g.arc(cx + 14, cy, 13, 0, Math.PI);
        g.stroke();
        break;
      case 'tongue':
        g.beginPath();
        g.arc(cx, cy - 2, 22, 0, Math.PI);
        g.stroke();
        g.beginPath();
        g.ellipse(cx + 8, cy + 12, 9, 12, 0, 0, Math.PI * 2);
        g.fill();
        break;
      case 'munch':
        g.beginPath();
        g.arc(cx, cy, 12, 0, Math.PI * 2);
        g.stroke();
        g.beginPath();
        g.arc(cx, cy, 5, 0, Math.PI * 2);
        g.fill();
        break;
      case 'yawn':
        g.beginPath();
        g.ellipse(cx, cy, 16, 8 + o * 0.7, 0, 0, Math.PI * 2);
        g.fill();
        break;
      case 'smirk':
        g.beginPath();
        g.moveTo(cx - halfW * 0.7, cy + 2);
        g.quadraticCurveTo(cx, cy + 4 + o, cx + halfW, cy - 8);
        g.stroke();
        break;
      case 'smile':
      default:
        g.beginPath();
        g.arc(cx, cy - 6, halfW * 0.7, Math.PI * 0.18, Math.PI * 0.82);
        g.stroke();
        break;
    }
    this.mouthTex.needsUpdate = true;
  };

  Robot.prototype.headWorld = function (target) {
    return this.head.getWorldPosition(target);
  };
  Robot.prototype.tipWorld = function (target) {
    if (this.tips.length === 0) return this.headWorld(target);
    return this.tips[0].getWorldPosition(target);
  };

  /** 화면이 보간해 정한 자리를 그대로 따라가게 한다(스냅샷 보간용). */
  Robot.prototype.follow = function (x, y, z, smooth, snap) {
    this.target.x = x;
    this.target.y = y;
    this.target.z = z;
    this.driven = true;
    this.smooth = smooth !== false;
    if (snap || !this.smooth || !this.tracked) {
      this.tracked = true;
      this.cur.x = x;
      this.cur.y = y;
      this.cur.z = z;
      this.vx = 0;
      this.vz = 0;
      this.tx = x;
      this.tz = z;
    }
  };

  Robot.prototype.update = function (dt, now, isSelected, talk, otherPos, lookAtCamera) {
    var p = this.data;
    if (!p) return;
    var st = p.state;
    var moving = Math.abs(this.target.x - this.cur.x) + Math.abs(this.target.z - this.cur.z);
    if (!this.driven) {
      // 엔진 좌표를 그대로 쓰지 않는 경우(놀이기구·실내)만 스스로 목표로 다가간다.
      this.cur.x = approach(this.cur.x, this.target.x, 3.4, dt);
      this.cur.y = approach(this.cur.y, this.target.y, 8, dt);
      this.cur.z = approach(this.cur.z, this.target.z, 3.4, dt);
      this.vx = 0;
      this.vz = 0;
    } else if (this.smooth) {
      // v4.1.3 — 임계 감쇠 용수철 + **목표 속도 앞먹임**.
      //  목표(0.5초 스냅숏 사이를 직선으로 이은 자리)를 그대로 따라가면 틱마다 속도가 툭 바뀌고
      //  서 있을 때도 가속 없이 튀어나가 기계처럼 보였다. 걷는 로봇은 화면에서 한 번 더 다듬어
      //  출발·정지에 가감속이 붙고 방향 전환도 둥글게 돈다(claude 판의 approach 감각).
      //  ω=8.5rad/s — 0.35초에 90% 따라붙고, 앞먹임 때문에 정상 보행에서는 뒤처지지 않는다.
      if (Math.abs(this.target.y - this.cur.y) > 1.0) {
        // 탑승·하차·층 이동 — 높이는 그대로 맞춘다(공중을 떠다니면 안 된다).
        this.cur.y = this.target.y;
      } else {
        this.cur.y = approach(this.cur.y, this.target.y, 10, dt);
      }
      var ex = this.target.x - this.cur.x, ez = this.target.z - this.cur.z;
      if (ex * ex + ez * ez > 12.25) {   // 3.5m 넘게 벌어지면 순간 이동(Track 이 텔레포트로 본 틱)
        this.cur.x = this.target.x;
        this.cur.z = this.target.z;
        this.vx = 0;
        this.vz = 0;
        this.tx = this.target.x;
        this.tz = this.target.z;
      } else {
        // 목표가 스스로 움직이는 속도 — 6m/s 를 넘으면 텔레포트로 보고 잘라 낸다.
        var idt = dt > 1e-4 ? 1 / dt : 0;
        var vtx = (this.target.x - this.tx) * idt;
        var vtz = (this.target.z - this.tz) * idt;
        var sp2 = vtx * vtx + vtz * vtz;
        if (sp2 > 36) {
          var k2 = 6 / Math.sqrt(sp2);
          vtx *= k2;
          vtz *= k2;
        }
        this.tx = this.target.x;
        this.tz = this.target.z;
        // 헤드리스(느린 프레임)에서도 터지지 않게 1/60초 이하로 쪼개 적분한다.
        var h = dt, guard = 0;
        while (h > 1e-6 && guard < 12) {
          var st2 = h > 0.0167 ? 0.0167 : h;
          h -= st2;
          guard++;
          this.vx += (ex * 72.25 + (vtx - this.vx) * 17) * st2;   // ω²=72.25 · 2ω=17
          this.vz += (ez * 72.25 + (vtz - this.vz) * 17) * st2;
          this.cur.x += this.vx * st2;
          this.cur.z += this.vz * st2;
          ex = this.target.x - this.cur.x;
          ez = this.target.z - this.cur.z;
        }
      }
    }
    var dx = this.cur.x - this.lastX;
    var dz = this.cur.z - this.lastZ;
    var step = Math.sqrt(dx * dx + dz * dz);
    this.speed = approach(this.speed, step / Math.max(dt, 0.001), 6, dt);
    this.lastX = this.cur.x;
    this.lastZ = this.cur.z;

    var face = this.targetFace;
    if (talk && otherPos) {
      face = Math.atan2(otherPos.x - this.cur.x, otherPos.z - this.cur.z);
    } else if (this.speed > 0.02 && step > 0.0002) {
      face = Math.atan2(dx, dz);
    }
    this.face = this.face + wrapAngle(face - this.face) * clamp(1 - Math.exp(-7 * dt), 0, 1);

    var mo = st.motion || {};
    var bob = Math.abs(Math.sin((now * 0.001) * (1.4 + (mo.bounce || 0) * 2.2) + this.pulse)) *
      (0.008 + 0.035 * (mo.bounce || 0));
    var tremor = mo.tremor ? (Math.random() - 0.5) * mo.tremor * 0.02 : 0;
    this.group.position.set(this.cur.x + tremor, this.cur.y + bob, this.cur.z);
    this.group.rotation.y = this.face;

    // 통통 튀는 몸
    this.body.position.y = Math.abs(Math.sin(now * 0.001 * (1.1 + (mo.breathHz || 1) * 0.5))) * 0.012;
    this.body.rotation.z = Math.sin(now * 0.0009 + this.pulse) * 0.012;

    // 고개: 상대 로봇 또는 카메라를 본다
    var headYaw = 0;
    var headPitch = 0;
    if (talk && otherPos) {
      var toPartner = wrapAngle(Math.atan2(otherPos.x - this.cur.x, otherPos.z - this.cur.z) - this.face);
      headYaw = clamp(toPartner, -0.9, 0.9) * 0.55;
      headPitch = 0.12;
    } else if (lookAtCamera) {
      headYaw = clamp(wrapAngle(Math.atan2(camera.position.x - this.cur.x, camera.position.z - this.cur.z) - this.face), -0.8, 0.8);
      headPitch = 0.08;
    }
    this.head.rotation.y = approach(this.head.rotation.y, headYaw, 5, dt);
    this.head.rotation.x = approach(this.head.rotation.x, headPitch, 5, dt);
    this.head.rotation.z = -((mo.tilt || 0) * Math.PI / 180) * 0.6 +
      Math.sin(now * 0.001 * 1.6 + this.pulse) * 0.02;

    // 눈 깜빡임 — 렌즈 안 LED 가 셔터처럼 닫힌다.
    var rate = mo.blinkRate || 1;
    var period = 3.6 / Math.max(0.05, rate);
    var phase = ((now * 0.001 + this.pulse) % period) / period;
    var open = 1;
    if (phase > 0.93) open = Math.abs(Math.cos(((phase - 0.93) / 0.07) * Math.PI));
    for (var i = 0; i < this.pupils.length; i++) {
      this.pupils[i].scale.y = Math.max(0.08, open);
      this.pupils[i].position.y = talk ? Math.sin(now * 0.004 + i) * 0.008 : 0;
    }

    // 팔 자세 — 감정의 tail/paw 를 집게 팔로 옮긴다.
    var fc = st.face || {};
    var pose = this.armPose(fc.tail || 'wag', fc.tailWag || 0.5, fc.paw || 0.2, now);
    // v4.2.0 — 운전 중이면 **핸들을 잡은 자세**. 양팔을 앞으로 뻗어 살짝 안으로 모으고,
    //  조향각(p.steer, 화면에서 60fps 로 계산)에 맞춰 왼팔·오른팔이 번갈아 앞뒤로 돌아간다
    //  (= 핸들을 돌리는 손의 높이·앞뒤가 같이 움직이는 것).
    var drive = p.driving ? 1 : 0;
    var steer = drive ? clamp(p.steer || 0, -1, 1) : 0;
    for (var a = 0; a < this.arms.length; a++) {
      var arm = this.arms[a];
      var side = arm.userData.side;
      var ax = pose.x, az = pose.z * side + pose.sway * Math.sin(now * 0.001 * 6 + a);
      if (drive) {
        // x 가 음수면 팔이 앞(+Z)으로 뻗는다. 조향 방향쪽 팔은 더 앞·아래로, 반대쪽은 뒤·위로.
        //  -0.85 rad = 어깨에서 52° 앞·아래 — 손끝(0.44m)이 핸들 테두리에 닿는 각(카트 좌석 0.30m 기준).
        ax = -0.85 + side * steer * 0.22;
        az = -0.45 + side * steer * 0.10;
      }
      arm.rotation.x = approach(arm.rotation.x, ax, drive ? 8 : 6, dt);
      arm.rotation.z = approach(arm.rotation.z, az, drive ? 8 : 6, dt);
    }

    // 궤도 바퀴 회전
    var roll = this.speed * dt * 3.2;
    for (var w = 0; w < this.wheels.length; w++) {
      this.wheels[w].rotation.x += roll;
    }

    // 안테나 램프 — 신호를 보낼 때 깜빡인다.
    var blink = 0.55 + 0.45 * Math.abs(Math.sin(now * 0.001 * 4 + this.pulse));
    this.pulseLevel = blink;
    this.signalGlow = this.signalGlow === undefined ? 0 : this.signalGlow;
    var tipScale = 1 + this.signalGlow * 0.9;
    for (var t2 = 0; t2 < this.tips.length; t2++) {
      var tip = this.tips[t2];
      tip.scale.setScalar(tipScale * (this.tips.length > 1 ? 0.8 + blink * 0.2 : 1));
    }

    // 가슴 LED 창 — 지금 마음을 점 애니메이션으로
    this.drawChest(now);

    // 선택 링
    this.ring.visible = isSelected;
    if (isSelected) {
      var rs = 1 + Math.sin(now * 0.004) * 0.06;
      this.ring.scale.setScalar(rs);
      this.ring.material.opacity = 0.55 + 0.35 * Math.abs(Math.sin(now * 0.002));
    }

    this.shadow.material.opacity = 0.85 - clamp(this.cur.y * 3, 0, 0.4);
    this.shadow.position.y = 0.012 - this.cur.y;

    // 말풍선은 시간이 지나면 사라진다.
    if (this.bubble && this.bubble.visible && this.bubbleUntil && now > this.bubbleUntil) {
      this.bubble.visible = false;
    }
  };

  Robot.prototype.armPose = function (tail, wag, paw, now) {
    var x = 0.12;
    var z = 0.14;
    var sway = 0.1 * wag;
    switch (tail) {
      case 'up':
        x = -1.05 - paw * 0.35;
        z = 0.16;
        break;
      case 'curl':
        x = -0.35;
        z = -0.12;
        break;
      case 'wag':
        x = -0.12 - paw * 0.42;
        z = 0.1;
        sway = 0.28 * wag;
        break;
      case 'swish':
        x = -0.1;
        z = 0.14;
        sway = 0.42 * wag;
        break;
      case 'droop':
        x = 0.22;
        z = 0.05;
        sway = 0.04;
        break;
      case 'tuck':
        x = 0.35;
        z = -0.2;
        sway = 0.02;
        break;
      default:
        x = 0.15;
        z = 0.25;
    }
    return { x: x, z: z, sway: sway };
  };


  // ---------------------------------------------------------------- 내보내기
  window.PetRig = { Robot: Robot, moneyText: moneyText };
})();
