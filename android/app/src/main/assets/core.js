/* 러스트 LLM 펫 — 3D 마을 리빌딩 시안 (Three.js)
 * core.js : 렌더러·하늘·조명·대지·강·산·구름·기본 도구
 */
(function () {
  'use strict';
  var T = window.THREE;
  var MV = window.MV = window.MV || {};
  MV.T = T;

  // ---------------------------------------------------------------- 도구
  var geoCache = {};
  function key(a) { return a.join('/'); }

  MV.mat = function (color, o) {
    o = o || {};
    var c = color;
    if (typeof color === 'function') c = color();
    return new T.MeshStandardMaterial({
      color: c,
      roughness: o.rough !== undefined ? o.rough : 0.85,
      metalness: o.metal !== undefined ? o.metal : 0.03,
      emissive: o.emissive !== undefined ? o.emissive : 0x000000,
      emissiveIntensity: o.emissiveIntensity !== undefined ? o.emissiveIntensity : 1,
      transparent: !!o.transparent,
      opacity: o.opacity !== undefined ? o.opacity : 1,
      flatShading: !!o.flat,
      side: o.side || T.FrontSide
    });
  };
  MV.basic = function (color, o) {
    o = o || {};
    return new T.MeshBasicMaterial({
      color: color,
      transparent: !!o.transparent,
      opacity: o.opacity !== undefined ? o.opacity : 1,
      side: o.side || T.FrontSide,
      depthWrite: o.depthWrite !== undefined ? o.depthWrite : true
    });
  };

  MV.roundedBoxGeo = function (w, h, d, r) {
    var k = key(['rb', w, h, d, r]);
    if (geoCache[k]) return geoCache[k];
    var s = new T.Shape();
    var x = -w / 2, y = -h / 2;
    s.moveTo(x + r, y);
    s.lineTo(x + w - r, y);
    s.quadraticCurveTo(x + w, y, x + w, y + r);
    s.lineTo(x + w, y + h - r);
    s.quadraticCurveTo(x + w, y + h, x + w - r, y + h);
    s.lineTo(x + r, y + h);
    s.quadraticCurveTo(x, y + h, x, y + h - r);
    s.lineTo(x, y + r);
    s.quadraticCurveTo(x, y, x + r, y);
    var geo = new T.ExtrudeGeometry(s, {
      depth: Math.max(0.01, d - 0.02), bevelEnabled: true,
      bevelSize: 0.012, bevelThickness: 0.012, bevelSegments: 2, curveSegments: 4
    });
    geo.translate(0, 0, -(d - 0.02) / 2);
    geo.computeVertexNormals();
    geoCache[k] = geo;
    return geo;
  };
  MV.boxGeo = function (w, h, d) {
    var k = key(['b', w, h, d]);
    if (!geoCache[k]) geoCache[k] = new T.BoxGeometry(w, h, d);
    return geoCache[k];
  };
  MV.cylGeo = function (rt, rb, h, seg) {
    var k = key(['c', rt, rb, h, seg]);
    if (!geoCache[k]) geoCache[k] = new T.CylinderGeometry(rt, rb, h, seg || 14);
    return geoCache[k];
  };
  MV.sphGeo = function (r, a, b) {
    var k = key(['s', r, a, b]);
    if (!geoCache[k]) geoCache[k] = new T.SphereGeometry(r, a || 12, b || 9);
    return geoCache[k];
  };
  MV.coneGeo = function (r, h, seg) {
    var k = key(['k', r, h, seg]);
    if (!geoCache[k]) geoCache[k] = new T.ConeGeometry(r, h, seg || 4);
    return geoCache[k];
  };

  MV.box = function (parent, w, h, d, color, x, y, z, o) {
    o = o || {};
    var m = new T.Mesh(MV.boxGeo(w, h, d), o.material || MV.mat(color, o));
    m.position.set(x, y, z);
    if (o.rx) m.rotation.x = o.rx;
    if (o.ry) m.rotation.y = o.ry;
    if (o.rz) m.rotation.z = o.rz;
    m.castShadow = o.shadow !== false;
    m.receiveShadow = true;
    parent.add(m);
    return m;
  };
  MV.rbox = function (parent, w, h, d, r, color, x, y, z, o) {
    o = o || {};
    var m = new T.Mesh(MV.roundedBoxGeo(w, h, d, r), o.material || MV.mat(color, o));
    m.position.set(x, y, z);
    if (o.rx) m.rotation.x = o.rx;
    if (o.ry) m.rotation.y = o.ry;
    if (o.rz) m.rotation.z = o.rz;
    m.castShadow = o.shadow !== false;
    m.receiveShadow = true;
    parent.add(m);
    return m;
  };
  MV.cyl = function (parent, rt, rb, h, color, x, y, z, o) {
    o = o || {};
    var m = new T.Mesh(MV.cylGeo(rt, rb, h, o.seg), o.material || MV.mat(color, o));
    m.position.set(x, y, z);
    if (o.rx) m.rotation.x = o.rx;
    if (o.ry) m.rotation.y = o.ry;
    if (o.rz) m.rotation.z = o.rz;
    m.castShadow = o.shadow !== false;
    m.receiveShadow = true;
    parent.add(m);
    return m;
  };
  MV.sph = function (parent, r, color, x, y, z, o) {
    o = o || {};
    var m = new T.Mesh(MV.sphGeo(r, o.wseg, o.hseg), o.material || MV.mat(color, o));
    m.position.set(x, y, z);
    if (o.sx || o.sy || o.sz) m.scale.set(o.sx || 1, o.sy || 1, o.sz || 1);
    m.castShadow = o.shadow !== false;
    m.receiveShadow = true;
    parent.add(m);
    return m;
  };
  MV.cone = function (parent, r, h, color, x, y, z, o) {
    o = o || {};
    var m = new T.Mesh(MV.coneGeo(r, h, o.seg), o.material || MV.mat(color, o));
    m.position.set(x, y, z);
    if (o.rx) m.rotation.x = o.rx;
    if (o.ry) m.rotation.y = o.ry;
    if (o.rz) m.rotation.z = o.rz;
    m.castShadow = o.shadow !== false;
    m.receiveShadow = true;
    parent.add(m);
    return m;
  };

  MV.group = function (parent, x, y, z, ry) {
    var g = new T.Group();
    g.position.set(x || 0, y || 0, z || 0);
    if (ry) g.rotation.y = ry;
    (parent || MV.scene).add(g);
    return g;
  };

  // ---------------------------------------------------------------- 글자 텍스처
  // 줄 배열로 간판·표지판·라벨을 그린다. 픽셀 크기는 world 크기에 맞춰 잡는다.
  var KO_FONT = '"Noto Sans CJK KR", "Noto Sans KR", sans-serif';
  MV.makeTextCanvas = function (lines, opt) {
    opt = opt || {};
    var px = opt.px || 96;              // 한 줄 기본 글자 크기(px)
    var pad = opt.pad !== undefined ? opt.pad : 0.34;
    var canvas = document.createElement('canvas');
    var ctx = canvas.getContext('2d');
    var items = lines.map(function (l) {
      return (typeof l === 'string') ? { text: l, size: 1, weight: 700, color: opt.color || '#33302c' } : l;
    });
    var font = function (it) { return (it.weight || 700) + ' ' + Math.round(px * (it.size || 1)) + 'px ' + KO_FONT; };
    ctx.font = font(items[0]);
    var wMax = 0, hSum = 0;
    items.forEach(function (it) {
      ctx.font = font(it);
      wMax = Math.max(wMax, ctx.measureText(it.text).width);
      hSum += px * (it.size || 1) * (it.lh || 1.24);
    });
    var W = Math.ceil(wMax + px * pad * 2);
    var H = Math.ceil(hSum + px * pad * 1.5);
    canvas.width = W; canvas.height = H;
    ctx = canvas.getContext('2d');
    if (opt.bg) {
      ctx.fillStyle = opt.bg;
      var r = opt.radius !== undefined ? opt.radius : px * 0.28;
      var x0 = px * 0.06, y0 = px * 0.06, w0 = W - px * 0.12, h0 = H - px * 0.12;
      ctx.beginPath();
      ctx.moveTo(x0 + r, y0);
      ctx.lineTo(x0 + w0 - r, y0); ctx.quadraticCurveTo(x0 + w0, y0, x0 + w0, y0 + r);
      ctx.lineTo(x0 + w0, y0 + h0 - r); ctx.quadraticCurveTo(x0 + w0, y0 + h0, x0 + w0 - r, y0 + h0);
      ctx.lineTo(x0 + r, y0 + h0); ctx.quadraticCurveTo(x0, y0 + h0, x0, y0 + h0 - r);
      ctx.lineTo(x0, y0 + r); ctx.quadraticCurveTo(x0, y0, x0 + r, y0);
      ctx.closePath();
      ctx.globalAlpha = opt.bgAlpha !== undefined ? opt.bgAlpha : 1;
      ctx.fill();
      ctx.globalAlpha = 1;
      if (opt.border) {
        ctx.lineWidth = px * 0.06;
        ctx.strokeStyle = opt.border;
        ctx.stroke();
      }
    }
    var y = px * pad * 0.8;
    ctx.textBaseline = 'top';
    ctx.textAlign = 'center';
    items.forEach(function (it) {
      ctx.font = font(it);
      ctx.fillStyle = it.color || '#33302c';
      var lh = px * (it.size || 1) * (it.lh || 1.24);
      ctx.fillText(it.text, W / 2, y + lh * 0.04);
      y += lh;
    });
    return canvas;
  };

  // 평면 간판 — w(world 폭), 캔버스 비율로 높이를 자동 계산
  MV.textPlane = function (parent, lines, w, x, y, z, o) {
    o = o || {};
    var c = MV.makeTextCanvas(lines, o);
    var tex = new T.CanvasTexture(c);
    tex.anisotropy = 8;
    tex.generateMipmaps = true;
    tex.minFilter = T.LinearMipmapLinearFilter;
    tex.magFilter = T.LinearFilter;
    if (T.SRGBColorSpace) tex.colorSpace = T.SRGBColorSpace;
    var h = w * c.height / c.width;
    var m = new T.Mesh(new T.PlaneGeometry(w, h),
      new T.MeshBasicMaterial({ map: tex, transparent: true, alphaTest: 0.02, depthWrite: true }));
    m.position.set(x, y, z);
    if (o.rx) m.rotation.x = o.rx;
    if (o.ry) m.rotation.y = o.ry;
    if (o.rz) m.rotation.z = o.rz;
    parent.add(m);
    return m;
  };

  // 공중 라벨(스프라이트) — 탑뷰 구역 이름
  MV.labelSprite = function (text, w, opt) {
    opt = opt || {};
    var lines = Array.isArray(text) ? text : [text];
    var c = MV.makeTextCanvas(lines, {
      px: opt.px || 96,
      bg: opt.bg || 'rgba(255,255,255,0.92)',
      bgAlpha: 1,
      color: opt.color || '#2f3b39',
      border: opt.border || 'rgba(90,110,104,0.35)',
      pad: 0.36
    });
    var tex = new T.CanvasTexture(c);
    tex.anisotropy = 8;
    if (T.SRGBColorSpace) tex.colorSpace = T.SRGBColorSpace;
    var mat = new T.SpriteMaterial({ map: tex, transparent: true, depthTest: false, depthWrite: false });
    var sp = new T.Sprite(mat);
    sp.scale.set(w, w * c.height / c.width, 1);
    sp.renderOrder = 999;
    return sp;
  };

  // ---------------------------------------------------------------- 도로/트랙 띠
  // points: [[x,z],...]  halfW: 반폭  y: 높이
  MV.ribbon = function (parent, points, halfW, y, color, o) {
    o = o || {};
    var pos = [], idx = [], uv = [];
    var n = points.length;
    var closed = !!o.closed;
    for (var i = 0; i < n; i++) {
      var p = points[i];
      var prev = points[closed ? (i - 1 + n) % n : Math.max(0, i - 1)];
      var next = points[closed ? (i + 1) % n : Math.min(n - 1, i + 1)];
      var dx = next[0] - prev[0], dz = next[1] - prev[1];
      var d = Math.hypot(dx, dz) || 1;
      var nx = -dz / d, nz = dx / d;
      var hw = (typeof halfW === 'function') ? halfW(i / (n - 1)) : halfW;
      pos.push(p[0] + nx * hw, y, p[1] + nz * hw);
      pos.push(p[0] - nx * hw, y, p[1] - nz * hw);
      uv.push(0, i / 2); uv.push(1, i / 2);
    }
    var rows = closed ? n : n - 1;
    for (var j = 0; j < rows; j++) {
      var a = 2 * j, b = 2 * ((j + 1) % n);
      idx.push(a, b, a + 1, b, b + 1, a + 1);
    }
    var geo = new T.BufferGeometry();
    geo.setAttribute('position', new T.Float32BufferAttribute(pos, 3));
    geo.setAttribute('uv', new T.Float32BufferAttribute(uv, 2));
    geo.setIndex(idx);
    geo.computeVertexNormals();
    var m = new T.Mesh(geo, o.material || MV.mat(color, { rough: o.rough !== undefined ? o.rough : 0.94 }));
    m.receiveShadow = true;
    m.castShadow = false;
    parent.add(m);
    return m;
  };

  MV.catmullClosed = function (ctrl, samplesPerSeg) {
    var n = ctrl.length, out = [];
    var seg = samplesPerSeg || 12;
    function cr(p0, p1, p2, p3, t) {
      var t2 = t * t, t3 = t2 * t;
      var f = function (a, b, c, d) {
        return 0.5 * ((2 * b) + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t2 + (-a + 3 * b - 3 * c + d) * t3);
      };
      return [f(p0[0], p1[0], p2[0], p3[0]), f(p0[1], p1[1], p2[1], p3[1])];
    }
    for (var i = 0; i < n; i++) {
      for (var k = 0; k < seg; k++) {
        out.push(cr(ctrl[(i - 1 + n) % n], ctrl[i], ctrl[(i + 1) % n], ctrl[(i + 2) % n], k / seg));
      }
    }
    return out;
  };

  // ---------------------------------------------------------------- 초기화
  MV.init = function (canvasId) {
    var canvas = document.getElementById(canvasId);
    var renderer = new T.WebGLRenderer({ canvas: canvas, antialias: true, preserveDrawingBuffer: true });
    renderer.setPixelRatio(1);
    renderer.shadowMap.enabled = true;
    renderer.shadowMap.type = T.PCFSoftShadowMap;
    renderer.toneMapping = T.NoToneMapping;
    MV.renderer = renderer;
    MV.dome = null;

    var scene = new T.Scene();
    MV.scene = scene;
    scene.background = new T.Color(0xdcecf6);
    scene.fog = new T.Fog(0xd8e7ef, 260, 1100);

    var camera = new T.PerspectiveCamera(34, 1.6, 1, 3000);
    MV.camera = camera;

    MV.root = new T.Group();
    scene.add(MV.root);

    // ---- 하늘 그라디언트
    (function sky() {
      var c = document.createElement('canvas');
      c.width = 8; c.height = 512;
      var g = c.getContext('2d');
      var gr = g.createLinearGradient(0, 0, 0, 512);
      gr.addColorStop(0.00, '#4a93c8');
      gr.addColorStop(0.26, '#7db6dd');
      gr.addColorStop(0.44, '#aed4e9');
      gr.addColorStop(0.52, '#d8e7ef');
      gr.addColorStop(1.00, '#d8e7ef');
      g.fillStyle = gr; g.fillRect(0, 0, 8, 512);
      var tex = new T.CanvasTexture(c);
      if (T.SRGBColorSpace) tex.colorSpace = T.SRGBColorSpace;
      var dome = new T.Mesh(new T.SphereGeometry(1400, 32, 24),
        new T.MeshBasicMaterial({ map: tex, side: T.BackSide, fog: false, depthWrite: false }));
      scene.add(dome);
      MV.dome = dome;
      MV.skyTex = tex;
    })();

    // ---- 조명 (오후 햇빛, 남서쪽)
    var hemi = new T.HemisphereLight(0xe8f6ff, 0x87a06e, 0.40);
    scene.add(hemi);
    MV.hemi = hemi;
    MV.fill = null;
    var key = new T.DirectionalLight(0xfff4dc, 0.88);
    key.position.set(-150, 190, 150);
    key.castShadow = true;
    key.shadow.mapSize.set(2048, 2048);
    key.shadow.camera.left = -150;
    key.shadow.camera.right = 150;
    key.shadow.camera.top = 150;
    key.shadow.camera.bottom = -150;
    key.shadow.camera.far = 620;
    key.shadow.camera.near = 20;
    key.shadow.camera.far = 760;
    key.shadow.bias = -0.0004;
    key.shadow.normalBias = 0.03;
    key.shadow.radius = 2.0;
    key.target.position.set(-6, 0, 0);
    scene.add(key.target);
    scene.add(key);
    MV.sun = key;

    var fill = new T.DirectionalLight(0xbcd6ff, 0.16);
    fill.position.set(160, 90, -140);
    scene.add(fill);
    MV.fill = fill;
    var amb = new T.AmbientLight(0xffffff, 0.07);
    scene.add(amb);

    buildTerrain();
    buildNature();
    return MV;
  };

  // ---------------------------------------------------------------- 대지
  var GROUND = MV.GROUND = { X0: -118, X1: 92, Z: 84, R: 16 };
  MV.groundY = 0;

  function roundedRectShape(x0, x1, z0, z1, r) {
    var s = new T.Shape();
    var x = x0, y = z0, w = x1 - x0, h = z1 - z0;
    s.moveTo(x + r, y);
    s.lineTo(x + w - r, y);
    s.quadraticCurveTo(x + w, y, x + w, y + r);
    s.lineTo(x + w, y + h - r);
    s.quadraticCurveTo(x + w, y + h, x + w - r, y + h);
    s.lineTo(x + r, y + h);
    s.quadraticCurveTo(x, y + h, x, y + h - r);
    s.lineTo(x, y + r);
    s.quadraticCurveTo(x, y, x + r, y);
    return s;
  }

  MV.roundedRectPoints = function (x0, x1, z0, z1, r, step) {
    step = step || 3;
    var pts = [];
    var corners = [
      [x1 - r, z0 + r, -Math.PI / 2, 0],
      [x1 - r, z1 - r, 0, Math.PI / 2],
      [x0 + r, z1 - r, Math.PI / 2, Math.PI],
      [x0 + r, z0 + r, Math.PI, Math.PI * 1.5]
    ];
    for (var c = 0; c < 4; c++) {
      var cc = corners[c];
      var n = Math.max(2, Math.round((Math.PI / 2 * r) / step));
      for (var k = 0; k <= n; k++) {
        var a = cc[2] + (cc[3] - cc[2]) * (k / n);
        pts.push([cc[0] + Math.cos(a) * r, cc[1] + Math.sin(a) * r]);
      }
    }
    return pts;
  };

  function grassTexture() {
    var c = document.createElement('canvas');
    c.width = c.height = 512;
    var g = c.getContext('2d');
    g.fillStyle = '#9ccb74'; g.fillRect(0, 0, 512, 512);
    for (var i = 0; i < 5200; i++) {
      var x = Math.random() * 512, y = Math.random() * 512;
      var r = 0.8 + Math.random() * 3.4;
      var t = Math.random();
      g.fillStyle = t < 0.42 ? 'rgba(126,181,102,0.50)' : (t < 0.78 ? 'rgba(176,214,142,0.46)' : 'rgba(213,232,176,0.38)');
      g.beginPath(); g.arc(x, y, r, 0, 6.2832); g.fill();
    }
    var tex = new T.CanvasTexture(c);
    tex.wrapS = tex.wrapT = T.RepeatWrapping;
    tex.repeat.set(7, 5.8);
    if (T.SRGBColorSpace) tex.colorSpace = T.SRGBColorSpace;
    return tex;
  }

  function buildTerrain() {
    var G = GROUND;
    // 바깥 들판
    var outer = new T.Mesh(new T.PlaneGeometry(5200, 5200),
      MV.mat(0xa6cb83, { rough: 1 }));
    outer.rotation.x = -Math.PI / 2;
    outer.position.y = -0.06;
    outer.receiveShadow = true;
    MV.root.add(outer);

    // 대지 흙 테두리
    var rimPts = MV.roundedRectPoints(G.X0 - 2.4, G.X1 + 2.4, -G.Z - 2.4, G.Z + 2.4, G.R + 2.4, 2.4);
    MV.ribbon(MV.root, rimPts, 2.6, 0.004, 0xdcc79a, { closed: true, rough: 1 });

    // 대지 잔디
    var shape = roundedRectShape(G.X0, G.X1, -G.Z, G.Z, G.R);
    var geo = new T.ShapeGeometry(shape, 12);
    var gtex = grassTexture();
    var plate = new T.Mesh(geo, new T.MeshStandardMaterial({
      color: 0xffffff, map: gtex, roughness: 0.98, metalness: 0.0
    }));
    plate.rotation.x = -Math.PI / 2;
    plate.position.y = 0.01;
    plate.receiveShadow = true;
    MV.root.add(plate);

    // 공원 잔디(조금 더 진한 초록)
    var lawn = new T.Mesh(new T.CircleGeometry(5.4, 72), MV.mat(0x8cc96e, { rough: 0.98 }));
    lawn.rotation.x = -Math.PI / 2;
    lawn.position.y = 0.022;
    lawn.receiveShadow = true;
    MV.root.add(lawn);
    var lawnEdge = new T.Mesh(new T.TorusGeometry(5.4, 0.09, 6, 96), MV.mat(0x74ae5c, { rough: 0.98 }));
    lawnEdge.rotation.x = Math.PI / 2;
    lawnEdge.position.y = 0.03;
    MV.root.add(lawnEdge);
  }

  // ---------------------------------------------------------------- 강·산·구름
  function waterLine(a, b, width) {
    var dx = b[0] - a[0], dz = b[1] - a[1];
    var len = Math.hypot(dx, dz);
    var steps = Math.max(2, Math.ceil(len / 26));
    var pts = [];
    for (var i = 0; i <= steps; i++) {
      var t = i / steps;
      pts.push([a[0] + dx * t + Math.sin(t * 5.2) * len * 0.012, a[1] + dz * t + Math.cos(t * 4.1) * len * 0.012]);
    }
    var water = MV.ribbon(MV.root, pts, width / 2, 0.02, 0x8fd0e4, { rough: 0.18, metal: 0.5 });
    water.material.transparent = true;
    water.material.opacity = 0.95;
    // 둑
    MV.ribbon(MV.root, pts, width / 2 + 2.2, 0.012, 0xe9dcae, { rough: 1 });
    return pts;
  }

  function mountainRange(cx, cz, count, spread, minH, maxH, dist, tint) {
    var g = new T.Group();
    for (var i = 0; i < count; i++) {
      var a = (i / count) * Math.PI * 2;
      var rr = dist + Math.sin(i * 2.7) * 22;
      var x = cx + Math.cos(a) * rr * spread;
      var z = cz + Math.sin(a) * rr;
      var h = minH + ((i * 37) % 100) / 100 * (maxH - minH);
      var rad = h * (0.9 + ((i * 13) % 10) / 26);
      var col = new T.Color(tint).lerp(new T.Color(0xe4efef), 0.28 + 0.24 * ((i * 7) % 10) / 10);
      var m = new T.Mesh(MV.coneGeo(1, 1, 7), new T.MeshBasicMaterial({ color: col, fog: true }));
      m.scale.set(rad, h, rad);
      m.position.set(x, h / 2 - 4, z);
      m.rotation.y = i * 0.7;
      g.add(m);
      if (h > maxH * 0.78) {
        var cap = new T.Mesh(MV.coneGeo(1, 1, 7), new T.MeshBasicMaterial({ color: 0xf4fbff, fog: true }));
        cap.scale.set(rad * 0.3, h * 0.26, rad * 0.3);
        cap.position.set(x, h - h * 0.13 - 4, z);
        cap.rotation.y = i * 0.7;
        g.add(cap);
      }
    }
    MV.root.add ? null : null;
    MV.scene.add(g);
    return g;
  }

  function cloudPuff(x, y, z, s) {
    var g = new T.Group();
    var m = new T.MeshBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.92, fog: false });
    [[0, 0, 0, 1], [-1.5, -0.18, 0.2, 0.72], [1.45, -0.2, -0.15, 0.8], [-0.5, 0.55, -0.1, 0.62], [0.7, 0.5, 0.15, 0.58]].forEach(function (p) {
      var b = new T.Mesh(MV.sphGeo(1, 10, 8), m);
      b.position.set(p[0] * s, p[1] * s, p[2] * s);
      b.scale.set(s * p[3], s * p[3] * 0.62, s * p[3] * 0.8);
      g.add(b);
    });
    g.position.set(x, y, z);
    MV.scene.add(g);
    return g;
  }

  function farTree(x, z, s, col) {
    var g = new T.Group();
    g.position.set(x, 0, z);
    g.scale.setScalar(s);
    var leaf = MV.mat(col || 0x5f9f57, { flat: true, rough: 1 });
    var m1 = new T.Mesh(new T.IcosahedronGeometry(1, 0), leaf);
    m1.position.y = 1.3; m1.scale.set(1.1, 1.0, 1.1);
    g.add(m1);
    var m2 = new T.Mesh(new T.IcosahedronGeometry(0.7, 0), leaf);
    m2.position.set(0.6, 0.95, 0.3);
    g.add(m2);
    MV.scene.add(g);
    return g;
  }

  function distantForest() {
    // 마을 둘레 시골 풍경 — 대지 밖 60~200m에 나무 숲·밭·강이 이어진다.
    var seed = 7;
    function rnd() { seed = (seed * 16807) % 2147483647; return seed / 2147483647; }

    // 강 — 마을 뒤(북쪽)로 흐르고 서남쪽으로 빠진다
    var riverPts = [[-420, 220], [-300, 40], [-220, -60], [-120, -96], [0, -100], [120, -118], [240, -170], [380, -280]];
    waterLine(riverPts[0], riverPts[1], 26);
    for (var i = 1; i < riverPts.length - 1; i++) waterLine(riverPts[i], riverPts[i + 1], 22 - i * 1.2);
    // 다리 (마을 북쪽 길)
    (function bridge() {
      var g = MV.group(MV.scene, 50, 0, -107.5, -0.16);
      MV.box(g, 50, 0.5, 5.0, null, 0, 1.4, 0, { material: MV.mat(0xcdbb98, { rough: 0.9 }) });
      for (var k = 0; k < 4; k++) {
        MV.box(g, 0.7, 1.6, 0.7, null, -19 + k * 13, 0.8, 0, { material: MV.mat(0xb8a684, { rough: 0.9 }) });
      }
      [-2.2, 2.2].forEach(function (z) {
        MV.box(g, 48, 0.14, 0.16, null, 0, 2.3, z, { material: MV.mat(0xe8dcc0, { rough: 0.8 }) });
      });
    })();
    // 마을 북쪽 길 (대지 → 다리)
    MV.ribbon(MV.scene, [[50, -60], [50, -88], [50, -104], [48, -140], [40, -200]], 2.2, 0.02, 0xdcc9a6, { rough: 0.96 });
    // 마을 남쪽 길 (서킷 동쪽을 돌아 나간다)
    MV.ribbon(MV.scene, [[95, 6], [104, 40], [116, 84], [136, 132]], 2.4, 0.02, 0xdcc9a6, { rough: 0.96 });

    // 밭 — 이랑 무늬 원판 대신 줄무늬 판
    function farmPlot(cx, cz, w, d, rot, colA, colB) {
      var g = MV.group(MV.scene, cx, 0, cz, rot);
      MV.box(g, w, 0.06, d, null, 0, 0.03, 0, { material: MV.mat(colA, { rough: 1 }), shadow: false });
      var n = Math.floor(w / 1.6);
      for (var i = 0; i < n; i++) {
        MV.box(g, 0.9, 0.08, d * 0.94, null, -w / 2 + 0.8 + i * 1.6, 0.05, 0, { material: MV.mat(colB, { rough: 1 }), shadow: false });
      }
      return g;
    }
    var FARM_COLS = [[0xc9cf8a, 0xb4bd6e], [0xd6c69a, 0xc0ae7e], [0xa9c98a, 0x8fb56e], [0xd8cdb4, 0xc4b596]];
    var farms = [[-70, -66, 20, 12, 0.1], [-46, -64, 22, 15, -0.05], [80, -70, 22, 12, 0.06],
      [-56, 100, 24, 15, 0.04], [-16, 104, 22, 14, -0.03],
      [40, 100, 26, 15, 0.08], [76, 104, 20, 13, -0.06], [-104, -66, 18, 12, 0.02]];
    farms.forEach(function (f, i) {
      var c = FARM_COLS[i % 4];
      farmPlot(f[0], f[1], f[2], f[3], f[4], c[0], c[1]);
    });

    // 나무 숲 — 강가·밭두렁·대지 둘레
    for (var c2 = 0; c2 < 34; c2++) {
      var a2 = rnd() * Math.PI * 2;
      var r2 = 52 + rnd() * 130;
      var cx2 = Math.cos(a2) * r2, cz2 = Math.sin(a2) * r2;
      if (cx2 > -132 && cx2 < 106 && cz2 > -92 && cz2 < 94) continue;
      var n2 = 4 + Math.floor(rnd() * 6);
      for (var j = 0; j < n2; j++) {
        farTree(cx2 + (rnd() - 0.5) * 26, cz2 + (rnd() - 0.5) * 22,
          2.4 + rnd() * 2.2, rnd() < 0.5 ? 0x5f9f57 : 0x6fae5f);
      }
    }
    // 둔덕 — 마을을 감싸는 낮은 언덕
    // 마을 둘레 숲 belt — 지평선 쪽으로 이어지는 나무 띠
    function belt(x0, z0, x1, z1, n, s0, s1) {
      for (var i = 0; i < n; i++) {
        var t = n === 1 ? 0 : i / (n - 1);
        var px = x0 + (x1 - x0) * t + (rnd() - 0.5) * 16;
        var pz = z0 + (z1 - z0) * t + (rnd() - 0.5) * 14;
        farTree(px, pz, s0 + rnd() * (s1 - s0), rnd() < 0.5 ? 0x5f9f57 : 0x6aa85e);
        if (rnd() < 0.65) farTree(px + (rnd() - 0.5) * 18, pz + (rnd() - 0.5) * 14, s0 + rnd() * (s1 - s0), 0x5a9752);
      }
    }
    belt(-260, -118, 240, -128, 34, 3.2, 5.4);
    belt(-170, -95, -180, 110, 12, 3.0, 4.6);
    belt(165, -80, 172, 120, 11, 3.0, 4.6);
    belt(-120, 135, 150, 145, 18, 3.0, 4.8);

    // 강가 버들
    for (var k = 0; k < 40; k++) {
      var t = k / 39;
      var px = -300 + t * 560;
      var pz = -104 - Math.sin(t * 3.1) * 16 + (k % 2) * 8;
      farTree(px + (rnd() - 0.5) * 12, pz + (rnd() - 0.5) * 10, 2.2 + rnd() * 1.6, 0x74b26a);
    }
  }

  function buildNature() {
    // 강 — 서쪽 대각선 · 동쪽 대각선 · 먼 북쪽
    waterLine([-520, 300], [-150, -260], 40);
    waterLine([170, -330], [430, 190], 32);
    waterLine([-700, -420], [700, -520], 50);

    // 먼 산맥 (북쪽·동쪽·서쪽)

    distantForest();

    // 구름
    cloudPuff(-330, 150, -320, 30);
    cloudPuff(60, 175, -430, 38);
    cloudPuff(360, 140, -220, 26);
    cloudPuff(-470, 128, 90, 24);
    cloudPuff(190, 158, 380, 32);
    cloudPuff(-70, 138, 470, 26);
  }

  // ---------------------------------------------------------------- 나무
  MV.tree = function (x, z, s, o) {
    o = o || {};
    var g = new T.Group();
    g.position.set(x, 0, z);
    g.scale.setScalar(s || 1);
    g.rotation.y = (x * 1.7 + z * 0.9) % 3.14;
    MV.cyl(g, 0.1, 0.16, 1.0, o.trunk || 0x9a6a45, 0, 0.5, 0, { seg: 8, rough: 0.95 });
    var leafA = MV.mat(o.leaf || 0x5fae5a, { flat: true, rough: 0.92 });
    var leafB = MV.mat(o.leaf2 || 0x4f9c4c, { flat: true, rough: 0.92 });
    var l1 = new T.Mesh(new T.IcosahedronGeometry(0.82, 0), leafA);
    l1.position.set(0, 1.5, 0); l1.castShadow = true; l1.receiveShadow = true; g.add(l1);
    var l2 = new T.Mesh(new T.IcosahedronGeometry(0.6, 0), leafB);
    l2.position.set(0.42, 1.22, 0.18); l2.castShadow = true; g.add(l2);
    var l3 = new T.Mesh(new T.IcosahedronGeometry(0.55, 0), leafA);
    l3.position.set(-0.38, 1.25, -0.24); l3.castShadow = true; g.add(l3);
    MV.root.add(g);
    return g;
  };

  MV.bench = function (x, z, ry) {
    var g = MV.group(MV.root, x, 0, z, ry);
    var wood = MV.mat(0xc08a55, { rough: 0.88 });
    var wood2 = MV.mat(0xa97745, { rough: 0.9 });
    var frame = MV.mat(0x585049, { metal: 0.5, rough: 0.5 });
    MV.rbox(g, 1.5, 0.1, 0.54, 0.03, null, 0, 0.62, 0, { material: wood });
    MV.rbox(g, 1.46, 0.45, 0.09, 0.03, null, 0, 0.86, -0.24, { material: wood2, rx: -0.12 });
    [-0.6, 0.6].forEach(function (sx) {
      MV.box(g, 0.09, 0.6, 0.48, null, sx, 0.3, 0, { material: frame });
      MV.box(g, 0.075, 0.62, 0.075, null, sx, 0.92, -0.27, { material: frame, rx: -0.12 });
    });
    return g;
  };

  MV.lamp = function (x, z, h) {
    h = h || 2.3;
    var g = MV.group(MV.root, x, 0, z, 0);
    var pole = MV.mat(0x6b5a49, { metal: 0.6, rough: 0.45 });
    MV.cyl(g, 0.06, 0.085, h, null, 0, h / 2, 0, { material: pole, seg: 8 });
    MV.cyl(g, 0.14, 0.18, 0.1, null, 0, 0.05, 0, { material: pole, seg: 10 });
    var globe = new T.Mesh(MV.sphGeo(0.21, 12, 10),
      new T.MeshStandardMaterial({ color: 0xfff6de, emissive: 0xffca6e, emissiveIntensity: 1.1, roughness: 0.35 }));
    globe.position.y = h + 0.12;
    g.add(globe);
    MV.cone(g, 0.22, 0.14, null, 0, h + 0.34, 0, { material: pole });
    return g;
  };
})();
