/* 러스트 LLM 펫 — 3D 마을 리빌딩 시안 (Three.js)
 * core.js : 렌더러·하늘·조명·대지·강·산·구름·기본 도구 · v3.2 축척(MV.S)
 */
(function () {
  'use strict';
  var T = window.THREE;
  var MV = window.MV = window.MV || {};
  MV.T = T;

  // ---------------------------------------------------------------- 축척
  // 마을 전체를 클로드판 축척으로 키운다. 빌더는 모두 **설계 단위**(layout.rs 와 같은 값)로
  // 쓰고, 이 배율 하나로 화면에 옮긴다. `layout.rs` 의 LAYOUT_SCALE 과 같은 값이어야 하며
  // `layout::tests::the_js_village_uses_the_same_scale` 이 두 값을 묶어 둔다.
  MV.S = 1.0;
  // 배치 검사용 — 심은 소품의 자리를 기록한다(앱 동작에는 쓰지 않는다).
  MV.propLog = [];
  MV.logProp = function (kind, x, z, r) { MV.propLog.push([kind, x, z, r || 0.3]); };

  // ---------------------------------------------------------------- 도구
  var geoCache = {};
  function key(a) { return a.join('/'); }

  // 같은 색·재질은 한 머티리얼을 같이 쓴다(병합·굽기 전에 같은 것끼리 묶이도록).
  var matCache = {};
  function matKey(color, o) {
    return [color, o.rough, o.metal, o.emissive, o.emissiveIntensity, o.transparent ? 1 : 0,
      o.opacity, o.flat ? 1 : 0, o.side || 0, o.vertexColors ? 1 : 0].join('|');
  }
  MV.mat = function (color, o) {
    o = o || {};
    var c = color;
    if (typeof color === 'function') c = color();
    var ck = null;
    if (typeof c === 'number') {
      ck = matKey(c, o) + (o.polyOffset ? '|po' + o.polyOffset[0] + ',' + o.polyOffset[1] : '');
      var hit = matCache[ck];
      if (hit) return hit;
    }
    var m = new T.MeshStandardMaterial({
      color: c,
      roughness: o.rough !== undefined ? o.rough : 0.85,
      metalness: o.metal !== undefined ? o.metal : 0.03,
      emissive: o.emissive !== undefined ? o.emissive : 0x000000,
      emissiveIntensity: o.emissiveIntensity !== undefined ? o.emissiveIntensity : 1,
      transparent: !!o.transparent,
      opacity: o.opacity !== undefined ? o.opacity : 1,
      flatShading: !!o.flat,
      vertexColors: !!o.vertexColors,
      side: o.side || T.FrontSide
    });
    // polygonOffset — 같은 자리에 겹친 바닥층이 거리 때문에 깜빡이는 것(Z-fighting)을 막는다.
    //  o.polyOffset = [factor, units]  (음수·양수 모두 three 규약대로 그대로 넘긴다)
    if (o.polyOffset) {
      m.polygonOffset = true;
      m.polygonOffsetFactor = o.polyOffset[0];
      m.polygonOffsetUnits = o.polyOffset[1];
    }
    if (typeof c === 'number') matCache[ck] = m;
    return m;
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
      bevelSize: 0.012, bevelThickness: 0.012, bevelSegments: 1, curveSegments: 2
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
    if (!geoCache[k]) geoCache[k] = new T.CylinderGeometry(rt, rb, h, seg || 9);
    return geoCache[k];
  };
  MV.sphGeo = function (r, a, b) {
    var k = key(['s', r, a, b]);
    if (!geoCache[k]) geoCache[k] = new T.SphereGeometry(r, a || 10, b || 8);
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

  // ---------------------------------------------------------------- 병합(그리기 호출 줄이기)
  // 한 그룹(집·가게·소품 묶음) 안의 **불투명 기본 재질** 조각들을 정점 색으로 구워
  // 하나의 메시로 합친다. 유리·금속·발광·투명·글자판은 그대로 둔다(빛･반짝임 유지).
  // 합친 뒤에도 모양·색은 같고, 그리기 호출만 줄어든다.
  MV.flatten = function (group, opt) {
    opt = opt || {};
    if (!group) return 0;
    group.updateMatrixWorld(true);
    var inv = new T.Matrix4().copy(group.matrixWorld).invert();
    var meshes = [];
    group.traverse(function (m) {
      if (m === group || !m.isMesh || m.isInstancedMesh) return;
      var mt = m.material;
      if (!mt || !mt.isMeshStandardMaterial || mt.map || mt.transparent) return;
      if (mt.emissive && mt.emissive.getHex() !== 0) return;
      if (mt.metalness >= 0.25) return;
      if (mt.vertexColors) return;
      if (m.children.length) return;
      if (m.userData.noMerge) return;
      meshes.push(m);
    });
    if (meshes.length < 2) return 0;
    var buckets = {};
    meshes.forEach(function (m) {
      var k = (m.castShadow ? 1 : 0) + '|' + (m.receiveShadow ? 1 : 0);
      (buckets[k] = buckets[k] || []).push(m);
    });
    var made = 0;
    Object.keys(buckets).forEach(function (k) {
      var list = buckets[k];
      if (list.length < 2) return;
      var pos = [], nor = [], uv = [], col = [];
      var mm = new T.Matrix4();
      var nm = new T.Matrix3();
      var v = new T.Vector3();
      list.forEach(function (m) {
        var g = m.geometry.index ? m.geometry.toNonIndexed() : m.geometry.clone();
        mm.multiplyMatrices(inv, m.matrixWorld);
        nm.getNormalMatrix(mm);
        g.applyMatrix4(mm);
        var p = g.attributes.position, n = g.attributes.normal, u = g.attributes.uv;
        var c = m.material.color;
        for (var i = 0; i < p.count; i++) {
          pos.push(p.getX(i), p.getY(i), p.getZ(i));
          if (n) nor.push(n.getX(i), n.getY(i), n.getZ(i));
          else nor.push(0, 1, 0);
          if (u) uv.push(u.getX(i), u.getY(i));
          else uv.push(0, 0);
          col.push(c.r, c.g, c.b);
        }
        g.dispose();
      });
      if (!pos.length) return;
      var geo = new T.BufferGeometry();
      geo.setAttribute('position', new T.Float32BufferAttribute(pos, 3));
      geo.setAttribute('normal', new T.Float32BufferAttribute(nor, 3));
      geo.setAttribute('uv', new T.Float32BufferAttribute(uv, 2));
      geo.setAttribute('color', new T.Float32BufferAttribute(col, 3));
      geo.computeBoundingSphere();
      var flat = MV.mat(0xffffff, { vertexColors: true, rough: opt.rough !== undefined ? opt.rough : 0.88, metal: 0.02 });
      var merged = new T.Mesh(geo, flat);
      var parts = k.split('|');
      merged.castShadow = parts[0] === '1';
      merged.receiveShadow = parts[1] === '1';
      group.add(merged);
      list.forEach(function (m) { if (m.parent) m.parent.remove(m); });
      made++;
    });
    return made;
  };

  // ---------------------------------------------------------------- 전역 굽기 (v4.0.0)
  // v3.4.0 은 마을의 정적 조각(나무·꽃·울타리·기와·연석·소품…)을 수천 개의 작은 메시로 그려
  // 그리기 호출이 4,996 이었다. 여기서는 **움직이지 않는 조각 전부**를 큰 메시 몇 개로 굽는다.
  //  · 정점 색으로 구운다 — 재질 수만큼 나뉘던 호출이 거칠기/금속 몇 묶음으로 줄어든다.
  //  · 글자판(map)·유리(transparent)·불빛(emissive)은 손대지 않고 같은 재질끼리만 합친다.
  //  · InstancedMesh(풀·들꽃·자갈·숲)도 인스턴스마다 행렬을 구워 넣는다 — 호출 하나가 통째로 사라진다.
  //  · 움직이는 것(로봇·자동차·집·기구 날개)은 `keep` 으로 넘겨 그대로 둔다.

  /** 메시/인스턴스 조각들을 하나의 BufferGeometry 로 굽는다(로컬 행렬 inv 기준). 정점 색 포함. */
  function bakeItems(items, inv) {
    if (!items.length) return null;
    // 1) 정점 수를 먼저 세어 한 번에 잡는다(수십만 개를 push 로 쌓으면 느리다)
    var n = 0;
    for (var k = 0; k < items.length; k++) {
      var g0 = items[k].geo;
      n += g0.index ? g0.index.count : g0.attributes.position.count;
    }
    var pos = new Float32Array(n * 3), nor = new Float32Array(n * 3), col = new Float32Array(n * 3);
    var mm = new T.Matrix4();
    var nm = new T.Matrix3();
    var o = 0;
    for (k = 0; k < items.length; k++) {
      var it = items[k];
      var g = it.geo.index ? it.geo.toNonIndexed() : it.geo.clone();
      mm.multiplyMatrices(inv, it.m4);
      nm.getNormalMatrix(mm);
      g.applyMatrix4(mm);
      var p = g.attributes.position, nn = g.attributes.normal, c = g.attributes.color;
      var mt = it.mat;
      var useVC = !!(c && mt && mt.vertexColors);
      var cr = mt && mt.color ? mt.color.r : 1, cg = mt && mt.color ? mt.color.g : 1, cb = mt && mt.color ? mt.color.b : 1;
      for (var i = 0; i < p.count; i++) {
        pos[o] = p.getX(i); pos[o + 1] = p.getY(i); pos[o + 2] = p.getZ(i);
        if (nn) { nor[o] = nn.getX(i); nor[o + 1] = nn.getY(i); nor[o + 2] = nn.getZ(i); } else { nor[o + 1] = 1; }
        if (useVC) { col[o] = c.getX(i) * cr; col[o + 1] = c.getY(i) * cg; col[o + 2] = c.getZ(i) * cb; }
        else { col[o] = cr; col[o + 1] = cg; col[o + 2] = cb; }
        o += 3;
      }
      g.dispose();
    }
    var geo = new T.BufferGeometry();
    geo.setAttribute('position', new T.Float32BufferAttribute(pos, 3));
    geo.setAttribute('normal', new T.Float32BufferAttribute(nor, 3));
    geo.setAttribute('color', new T.Float32BufferAttribute(col, 3));
    geo.computeBoundingSphere();
    return geo;
  }

  /** 굽기에 넣어도 되는 조각인가 — 글자·유리·불빛·스프라이트는 그대로 둔다. */
  function mergeable(m) {
    var mt = m.material;
    if (!mt || Array.isArray(mt)) return false;
    if (mt.map || mt.transparent || mt.alphaTest > 0) return false;
    if (mt.isSpriteMaterial || mt.isPointsMaterial) return false;
    if (!mt.isMeshStandardMaterial && !mt.isMeshBasicMaterial) return false;
    if (m.userData.noMerge) return false;
    return true;
  }

  /** 굽는 방법 — 불투명 Standard 는 정점 색 묶음, 그 밖(불빛·Basic)은 같은 재질끼리. */
  function bakeKind(m) {
    var mt = m.material;
    // polygonOffset 은 반드시 묶음 키에 들어가고, 합친 재질에도 그대로 이어진다(v4.2.1).
    //  안 그러면 바닥층의 깊이 밀어내기가 굽는 순간 사라져 Z-fighting 이 돌아온다.
    var po = mt.polygonOffset ? '|po' + mt.polygonOffsetFactor + ',' + mt.polygonOffsetUnits : '';
    var poArr = mt.polygonOffset ? [mt.polygonOffsetFactor, mt.polygonOffsetUnits] : null;
    if (mt.isMeshStandardMaterial && !(mt.emissive && mt.emissive.getHex() !== 0)) {
      return {
        vc: true,
        po: poArr,
        key: 'vc|' + Math.round((mt.roughness !== undefined ? mt.roughness : 0.9) * 3) +
          '|' + Math.round((mt.metalness !== undefined ? mt.metalness : 0) * 8) + po
      };
    }
    return { vc: false, po: poArr, key: 'm|' + mt.uuid + po };
  }

  /**
   * 마을 전체 굽기.
   * keep: 움직여서 굽지 말아야 할 노드들(자동차·집·기구 날개·로봇 …) — 그 안쪽은 통째로 남긴다.
   */
  MV.bakeStatic = function (root, keep) {
    if (!root) return { made: 0, src: 0 };
    root.updateMatrixWorld(true);
    var inv = new T.Matrix4().copy(root.matrixWorld).invert();
    var keepSet = {};
    (keep || []).forEach(function (nd) {
      if (!nd || !nd.traverse) return;
      nd.traverse(function (c) { keepSet[c.uuid] = 1; });
    });
    var buckets = {};   // 재질(또는 거칠기·금속) + 그림자 설정 → {mat, vc, items, meshes}
    var src = 0;
    var lm = new T.Matrix4(), wm = new T.Matrix4();
    function scan(node) {
      if (!node.visible) return;               // 감춘 그룹(집 템플릿 보관함)은 굽지 않는다
      if (keepSet[node.uuid]) return;          // 움직이는 그룹과 그 안쪽은 그대로 둔다
      if (node.isMesh && mergeable(node)) {
        var m = node;
        src++;
        var kind = bakeKind(m);
        var sk = kind.key + '|' + (m.castShadow ? 1 : 0) + '|' + (m.receiveShadow ? 1 : 0);
        var bk = buckets[sk];
        if (!bk) bk = buckets[sk] = { mat: m.material, vc: kind.vc, po: kind.po, items: [], meshes: [] };
        if (m.isInstancedMesh) {
          var arr = m.instanceMatrix.array;
          for (var i = 0; i < m.count; i++) {
            lm.fromArray(arr, i * 16);
            wm.multiplyMatrices(m.matrixWorld, lm);
            bk.items.push({ geo: m.geometry, mat: m.material, m4: wm.clone() });
          }
        } else {
          bk.items.push({ geo: m.geometry, mat: m.material, m4: m.matrixWorld });
        }
        bk.meshes.push(m);
      }
      for (var c = 0; c < node.children.length; c++) scan(node.children[c]);
    }
    scan(root);
    var made = 0;
    Object.keys(buckets).forEach(function (sk) {
      var bk = buckets[sk];
      if (!bk.items.length) return;
      if (bk.items.length < 2) return;          // 하나뿐이면 그대로 둔다
      var geo = bakeItems(bk.items, inv);
      if (!geo) return;
      var out;
      if (bk.vc) {
        var mt0 = bk.mat;
        out = new T.Mesh(geo, MV.mat(0xffffff, {
          vertexColors: true,
          rough: mt0.roughness !== undefined ? mt0.roughness : 0.9,
          metal: mt0.metalness !== undefined ? mt0.metalness : 0,
          polyOffset: bk.po
        }));
      } else {
        var m2 = bk.mat.clone();
        m2.vertexColors = true;
        out = new T.Mesh(geo, m2);
      }
      var sp = sk.split('|');
      out.castShadow = sp[sp.length - 2] === '1';
      out.receiveShadow = sp[sp.length - 1] === '1';
      root.add(out);
      made++;
      bk.meshes.forEach(function (m) { if (m.parent) m.parent.remove(m); });
    });
    return { made: made, src: src };
  };

  /**
   * 리그(로봇) 하나 굽기 — 애니메이션 단위(그룹) 안쪽의 고정 조각만 합친다.
   * 눈동자·안테나 끝·바퀴처럼 **개별로 움직이는 조각**은 skip 에 넣어 남긴다.
   */
  MV.bakeRig = function (group, skip) {
    if (!group) return 0;
    group.updateMatrixWorld(true);
    var skipSet = {};
    (skip || []).forEach(function (o) {
      if (!o) return;
      if (o.traverse) o.traverse(function (c) { skipSet[c.uuid] = 1; });
      else skipSet[o.uuid] = 1;
    });
    var made = 0;
    (function walk(node) {
      var list = [];
      for (var i = 0; i < node.children.length; i++) {
        var c = node.children[i];
        if (c.isMesh && !c.isInstancedMesh && !skipSet[c.uuid] && c.visible && mergeable(c)) list.push(c);
      }
      if (list.length > 1) {
        var inv = new T.Matrix4().copy(node.matrixWorld).invert();
        var buckets = {};
        for (var j = 0; j < list.length; j++) {
          var m = list[j];
          var kind = bakeKind(m);
          var k = kind.key + '|' + (m.castShadow ? 1 : 0) + '|' + (m.receiveShadow ? 1 : 0);
          var bk = buckets[k];
          if (!bk) bk = buckets[k] = { mat: m.material, vc: kind.vc, items: [], meshes: [] };
          bk.items.push({ geo: m.geometry, mat: m.material, m4: m.matrixWorld });
          bk.meshes.push(m);
        }
        Object.keys(buckets).forEach(function (k) {
          var bk = buckets[k];
          if (bk.items.length < 2) return;
          var geo = bakeItems(bk.items, inv);
          if (!geo) return;
          var out;
          if (bk.vc) {
            var mt0 = bk.mat;
            out = new T.Mesh(geo, MV.mat(0xffffff, {
              vertexColors: true,
              rough: mt0.roughness !== undefined ? mt0.roughness : 0.9,
              metal: mt0.metalness !== undefined ? mt0.metalness : 0
            }));
          } else {
            var m3 = bk.mat.clone();
            m3.vertexColors = true;
            out = new T.Mesh(geo, m3);
          }
          var sp = k.split('|');
          out.castShadow = sp[sp.length - 2] === '1';
          out.receiveShadow = sp[sp.length - 1] === '1';
          node.add(out);
          made++;
          bk.meshes.forEach(function (m) { if (m.parent) m.parent.remove(m); });
        });
      }
      // 하위 그룹(팔·머리·집게)은 애니메이션 단위라 따로 굽는다.
      var kids = node.children.slice();
      for (var q = 0; q < kids.length; q++) {
        var ch = kids[q];
        if (ch.isGroup) walk(ch);
      }
    })(group);
    return made;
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
    var renderer = new T.WebGLRenderer({ canvas: canvas, antialias: true, alpha: false, powerPreference: 'high-performance' });
    // v4.0.0 — v1.4.2(클로드판 build-2)의 렌더러 설정 그대로.
    //  · 화소 상한 1.5 — S25 의 DPR 3 을 그대로 쓰면 화소가 9배로 뛰어 60fps 가 안 나온다.
    //  · 톤매핑 없음 — v1.4.2 처럼 있는 그대로의 밝기·채도. (v3.x 의 ACES 0.82 가 창백함의 원인이었다)
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 1.5));
    renderer.shadowMap.enabled = true;
    renderer.shadowMap.type = T.PCFSoftShadowMap;
    renderer.toneMapping = T.NoToneMapping;
    renderer.toneMappingExposure = 1.0;
    // v1.4.2 와 같게 sRGB 출력 인코딩을 쓰지 않는다 — r128 은 색을 선형으로 바꾸지 않으므로
    // sRGB 로 내보내면 중간톤이 통째로 밝아져 창백해진다(그게 v3.x 가 하얗게 뜨던 원인).
    if (T.LinearEncoding !== undefined) renderer.outputEncoding = T.LinearEncoding;
    MV.renderer = renderer;
    MV.dome = null;

    var scene = new T.Scene();
    MV.scene = scene;
    scene.background = new T.Color(0xbfe4ff);
    scene.fog = new T.Fog(0xbfe4ff, 460, 1400);

    var camera = new T.PerspectiveCamera(34, 1.6, 1, 3000);
    MV.camera = camera;

    // 마을은 설계 단위 그대로 짓고 이 그룹 하나로 클로드 축척(×1.5)에 맞춰 그린다.
    MV.root = new T.Group();
    MV.root.scale.setScalar(MV.S);
    scene.add(MV.root);
    // 로봇은 모델 크기를 그대로 두어야 해서 배율 없는 그룹에 따로 산다.
    MV.actors = new T.Group();
    scene.add(MV.actors);
    // 먼 들판·강·다리도 같은 배율로(아니면 마을 안으로 들어온다).
    MV.far = new T.Group();
    MV.far.scale.setScalar(MV.S);
    scene.add(MV.far);

    // ---- 하늘 그라디언트
    (function sky() {
      var c = document.createElement('canvas');
      c.width = 8; c.height = 512;
      var g = c.getContext('2d');
      var gr = g.createLinearGradient(0, 0, 0, 512);
      // 지평선 색을 **안개색(0xbfe4ff)과 똑같이** 맞춘다(v4.1.1).
      // v4.1.0 은 지평선 자리 하늘이 #9fd0ff, 안개가 #bfe4ff 라서 대지가 끝나는 자리가
      // 더 밝은 띠로 갈라져 보였다(사용자 제보 "지평선이 없네" — 경계가 뿌옇게 뭉갠 띠).
      gr.addColorStop(0.00, '#3d80d8');
      gr.addColorStop(0.22, '#5f9ee8');
      gr.addColorStop(0.38, '#88bdf3');
      gr.addColorStop(0.47, '#a8d4fa');
      gr.addColorStop(0.52, '#bfe4ff');   // ← 안개색과 같은 지점(지평선)
      gr.addColorStop(0.62, '#c9e7fb');
      gr.addColorStop(1.00, '#bfe4ff');
      g.fillStyle = gr; g.fillRect(0, 0, 8, 512);
      var tex = new T.CanvasTexture(c);
      if (T.SRGBColorSpace) tex.colorSpace = T.SRGBColorSpace;
      else if (T.sRGBEncoding !== undefined) tex.encoding = T.sRGBEncoding;
      var dome = new T.Mesh(new T.SphereGeometry(2600, 32, 24),
        new T.MeshBasicMaterial({ map: tex, side: T.BackSide, fog: false, depthWrite: false }));
      scene.add(dome);
      MV.dome = dome;
      MV.skyTex = tex;
    })();

    // ---- 조명 — v1.4.2 의 따뜻하고 진한 조도 그대로(하늘빛 0.5 · 해 1.0 · 찬 반사 0.26 · 따뜻한 반사 0.2)
    // v3.x 는 하늘빛 0.26 · 반사 0.06 이라 그늘·재질이 회색으로 빠졌다.
    var hemi = new T.HemisphereLight(0xfff1d8, 0x6d5a4c, 0.5);
    scene.add(hemi);
    MV.hemi = hemi;
    MV.fill = null;
    var key = new T.DirectionalLight(0xfff4de, 1.0);
    key.position.set(170, 285, 150);
    key.castShadow = true;
    key.shadow.mapSize.set(2048, 2048);
    // 그림자 카메라는 **카메라가 보는 곳을 따라간다**(pet3d.js updateSunShadow).
    // 마을이 300m 로 커져 ±230 한 장으로는 22cm/텍셀이라 그림자가 거의 안 보였다.
    // ±42(84m) 상자면 4cm/텍셀 — 발밑 그림자가 또렷해진다.
    key.shadow.camera.left = -42;
    key.shadow.camera.right = 42;
    key.shadow.camera.top = 42;
    key.shadow.camera.bottom = -42;
    key.shadow.camera.near = 1;
    key.shadow.camera.far = 480;
    // v4.2.1 — 카메라가 620m 까지 물러나(호수 건너 보기) 넓은 바닥이 비스듬히 보일 때
    //  그림자 자체가 줄무늬로 비치던 것(shadow acne)을 막는다. 가까운 화면의 그림자는 그대로.
    key.shadow.bias = -0.00055;
    key.shadow.normalBias = 0.08;
    key.shadow.radius = 1.6;
    key.target.position.set(-9, 0, 0);
    scene.add(key.target);
    scene.add(key);
    MV.sun = key;

    var fill = new T.DirectionalLight(0xbdd2ff, 0.26);
    fill.position.set(-160, 120, -110);
    scene.add(fill);
    MV.fill = fill;
    var warm = new T.DirectionalLight(0xffc07a, 0.2);
    warm.position.set(-60, 80, -200);
    scene.add(warm);
    MV.warm = warm;
    var amb = new T.AmbientLight(0xfff3df, 0.0);
    scene.add(amb);

    buildTerrain();
    buildNature();
    return MV;
  };

  // ---------------------------------------------------------------- 대지
  // v4.2.0 — 놀이공원을 4배로 넓히며 대지를 북쪽으로 늘렸다(layout.rs GROUND_Z 와 같은 값).
  var GROUND = MV.GROUND = { X0: -118, X1: 92, Z: 128, R: 16 };
  MV.groundY = 0;

  // ---------------------------------------------------------------- 물 (v4.2.1)
  // 호수·강·다리 자리 — 나무를 심을 때 여기를 피한다. 예전에는 둘레 숲의 나무가 강·호수
  // **물 위에** 서 있었다(사용자 스크린샷). 좌표는 아래 buildLake / buildNature / distantForest 가
  // 실제로 그리는 값과 같아야 한다.
  MV.WATER = {
    lake: { x: 10, z: -250, rx: 118, rz: 62 },
    lines: [
      { a: [-520, 300], b: [-105, -248], half: 33 },   // 서쪽 강
      { a: [170, -330], b: [430, 190], half: 26 },     // 동쪽 강
      { a: [-30, -190], b: [-6, -118], half: 8 }       // 호수로 흘러드는 개울
    ],
    bridges: [
      { x: -129, z: -188, halfW: 22, halfD: 2.5, rot: 0.02 }   // 서쪽 강을 가로지르는 다리
    ]
  };

  /** (x,z) 가 물(또는 다리) 위인가 — m 만큼 여유를 두고 넓혀 본다. */
  MV.inWater = function (x, z, m) {
    m = m || 0;
    var W = MV.WATER;
    var L = W.lake;
    var ex = (x - L.x) / (L.rx + m), ez = (z - L.z) / (L.rz + m);
    if (ex * ex + ez * ez <= 1) return true;
    for (var i = 0; i < W.lines.length; i++) {
      var r = W.lines[i];
      var dx = r.b[0] - r.a[0], dz = r.b[1] - r.a[1];
      var L2 = dx * dx + dz * dz || 1;
      var t = ((x - r.a[0]) * dx + (z - r.a[1]) * dz) / L2;
      t = t < 0 ? 0 : (t > 1 ? 1 : t);
      var px = r.a[0] + dx * t, pz = r.a[1] + dz * t;
      if (Math.hypot(x - px, z - pz) <= r.half + 1.4 + m) return true;
    }
    for (var b = 0; b < W.bridges.length; b++) {
      var g = W.bridges[b];
      var c = Math.cos(-g.rot), s = Math.sin(-g.rot);
      var rx = (x - g.x) * c - (z - g.z) * s;
      var rz = (x - g.x) * s + (z - g.z) * c;
      if (Math.abs(rx) <= g.halfW + m && Math.abs(rz) <= g.halfD + m) return true;
    }
    return false;
  };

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
    g.fillStyle = '#7cbc4e'; g.fillRect(0, 0, 512, 512);
    for (var i = 0; i < 5200; i++) {
      var x = Math.random() * 512, y = Math.random() * 512;
      var r = 0.8 + Math.random() * 3.4;
      var t = Math.random();
      g.fillStyle = t < 0.42 ? 'rgba(104,168,74,0.55)' : (t < 0.78 ? 'rgba(154,204,108,0.48)' : 'rgba(196,222,138,0.38)');
      g.beginPath(); g.arc(x, y, r, 0, 6.2832); g.fill();
    }
    var tex = new T.CanvasTexture(c);
    tex.wrapS = tex.wrapT = T.RepeatWrapping;
    tex.repeat.set(7, 5.8);
    if (T.SRGBColorSpace) tex.colorSpace = T.SRGBColorSpace;
    else if (T.sRGBEncoding !== undefined) tex.encoding = T.sRGBEncoding;
    return tex;
  }

  function buildTerrain() {
    var G = GROUND;
    // 바깥 들판 — 마을 밖 어디까지 걸어가도 바닥이 밋밋한 단색으로 보이지 않게 잔디 결을 크게 깔아 둔다.
    var outer = new T.Mesh(new T.PlaneGeometry(5200, 5200),
      MV.mat(0x7fb857, { rough: 1 }));
    outer.rotation.x = -Math.PI / 2;
    outer.position.y = -0.06;
    outer.receiveShadow = true;
    try {
      var otex = grassTexture();
      otex.repeat.set(420, 420);
      outer.material = new T.MeshStandardMaterial({ color: 0xd8f0b8, map: otex, roughness: 1, metalness: 0 });
    } catch (e) {}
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

    // 잔디 얼룩 — 큰 판 위에 옅은 초록·노란 반점을 흩어 자연스럽게
    (function patches() {
      var seed = 5;
      function rnd() { seed = (seed * 16807) % 2147483647; return seed / 2147483647; }
      var light = [], dark = [], dry = [];
      for (var i = 0; i < 120; i++) {
        var x = G.X0 + rnd() * (G.X1 - G.X0);
        var z = -G.Z + rnd() * (G.Z * 2);
        var r = 2.5 + rnd() * 6.5;
        var item = { x: x, y: 0.014, z: z, rx: -Math.PI / 2, ry: rnd() * 3, sx: 1, sy: 1 };
        item.sx = 0.75 + rnd() * 0.6;
        var t = rnd();
        if (t < 0.36) light.push(item);
        else if (t < 0.72) dark.push(item);
        else dry.push(item);
      }
      var plane = new T.CircleGeometry(1, 18);
      MV.inst(MV.root, plane, MV.mat(0xb2d98a, { rough: 1 }), light, { shadow: false });
      MV.inst(MV.root, plane, MV.mat(0x83bd63, { rough: 1 }), dark, { shadow: false });
      MV.inst(MV.root, plane, MV.mat(0xc3d194, { rough: 1 }), dry, { shadow: false });
    })();

    // 공원 잔디(조금 더 진한 초록) — v3.4 부터 **타원**(반축 39.2×0.78 · 22×0.78), 가운데 (22, 1.5)
    var lawn = new T.Mesh(new T.CircleGeometry(1, 128), MV.mat(0x74bb4f, { rough: 0.98 }));
    lawn.rotation.x = -Math.PI / 2;
    lawn.scale.set(MV.HOUSE_RX * MV.PARK_K, MV.HOUSE_RZ * MV.PARK_K, 1);
    lawn.position.set(MV.VILLAGE_CX, 0.013, MV.VILLAGE_CZ);
    lawn.receiveShadow = true;
    MV.root.add(lawn);
    var lawnEdge = new T.Mesh(new T.TorusGeometry(1, 0.003, 5, 96), MV.mat(0x74ae5c, { rough: 0.98 }));
    lawnEdge.rotation.x = Math.PI / 2;
    lawnEdge.scale.set(MV.HOUSE_RX * MV.PARK_K, MV.HOUSE_RZ * MV.PARK_K, 1);
    lawnEdge.position.set(MV.VILLAGE_CX, 0.0155, MV.VILLAGE_CZ);
    MV.root.add(lawnEdge);
  }

  // ---------------------------------------------------------------- 강·산·호수·구름
  function waterLine(a, b, width, parent) {
    parent = parent || MV.root;
    var dx = b[0] - a[0], dz = b[1] - a[1];
    var len = Math.hypot(dx, dz);
    var steps = Math.max(2, Math.ceil(len / 26));
    var pts = [];
    for (var i = 0; i <= steps; i++) {
      var t = i / steps;
      pts.push([a[0] + dx * t + Math.sin(t * 5.2) * len * 0.012, a[1] + dz * t + Math.cos(t * 4.1) * len * 0.012]);
    }
    var water = MV.ribbon(parent, pts, width / 2, 0.02, 0x5fb2d4, { rough: 0.22, metal: 0.28 });
    water.material.transparent = true;
    water.material.opacity = 0.96;
    // 둑
    MV.ribbon(parent, pts, width / 2 + 1.4, 0.012, 0xdccd96, { rough: 1 });
    return pts;
  }

  /**
   * 먼 산맥 한 겹 — 마을을 한 바퀴 감싸는 **능선 띠**.
   *
   * v4.1.0 까지 이 자리에는 산을 세우는 함수가 정의만 되어 있고 부르는 곳이 없었다
   * (`mountainRange`). 그래서 3D 화면에 산이 하나도 없었고, 지평선은 민둥 들판이
   * 하늘과 맞닿은 자리만 남았다(사용자 제보 "산이 없네").
   *
   * 봉우리를 하나씩 세우면 멀리서 '콘' 여러 개가 흩어진 것처럼 보인다. 그래서 여기서는
   * **이어진 능선 하나**를 만든다 — 원 둘레를 봉우리 수만큼 접어 올린 띠(아래는 들판,
   * 위는 뾰족한 능선)에 정점 색으로 '아래는 옅고 위는 진한' 공기 원근을 넣는다.
   * 봉우리가 높은 곳은 눈(흰색)으로 칠한다. 거리별로 세 겹(가까운 산 → 중간 산 → 먼 산)을
   * 겹쳐 깔면 능선에 깊이가 생긴다. 한 겹이 그리기 호출 1번이다.
   */
  function mountainBand(o) {
    var N = o.count * o.seg;
    var seed = o.seed || 7;
    function rnd() { seed = (seed * 16807) % 2147483647; return seed / 2147483647; }
    var tops = [], jit = [];
    for (var p = 0; p < o.count; p++) tops.push(o.minH + rnd() * (o.maxH - o.minH));
    for (var j = 0; j <= N; j++) jit.push((rnd() - 0.5) * (o.rough || 0));
    var low = new T.Color(o.lowCol), high = new T.Color(o.highCol), snow = new T.Color(o.snowCol || 0xeaf4fb);
    var pos = [], col = [], idx = [];
    var c = new T.Color();
    for (var i = 0; i <= N; i++) {
      var a = (i / N) * Math.PI * 2;
      var pk = Math.floor(i / o.seg) % o.count;
      var u = (i % o.seg) / o.seg;
      var tri = 1 - Math.abs(2 * u - 1);                 // 골(0) → 봉우리(1)
      var y = tops[pk] * Math.pow(tri, o.sharp || 1.5) + jit[i];
      if (y < 0) y = 0;
      var x = Math.cos(a) * o.radius, z = Math.sin(a) * o.radius;
      pos.push(x, -2, z, x, y, z);
      // 아래(들판과 이어지는 옅은 색) → 위(진한 산 색)
      var t = Math.min(1, y / (o.maxH || 1));
      c.copy(low).lerp(high, 0.25 + 0.75 * Math.pow(t, 0.8));
      col.push(low.r, low.g, low.b);
      if (o.snowAt && y > o.snowAt) {
        c.lerp(snow, Math.min(0.92, (y - o.snowAt) / (o.snowFade || 26)));
      }
      col.push(c.r, c.g, c.b);
    }
    for (var k = 0; k < N; k++) {
      var b0 = k * 2, t0 = k * 2 + 1, b1 = (k + 1) * 2, t1 = (k + 1) * 2 + 1;
      idx.push(b0, b1, t0, b1, t1, t0);
    }
    var geo = new T.BufferGeometry();
    geo.setAttribute('position', new T.Float32BufferAttribute(pos, 3));
    geo.setAttribute('color', new T.Float32BufferAttribute(col, 3));
    geo.setIndex(idx);
    geo.computeVertexNormals();
    var m = new T.Mesh(geo, new T.MeshBasicMaterial({
      vertexColors: true, side: T.DoubleSide, fog: false
    }));
    m.castShadow = false;
    m.receiveShadow = false;
    // 밤에는 능선도 어두워져야 한다 — MeshBasicMaterial 은 빛을 받지 않으므로
    // applyTime(pet3d.js)이 이 재질의 color 를 곱해 밤빛으로 낮춘다.
    MV.ridgeMats = MV.ridgeMats || [];
    MV.ridgeMats.push(m.material);
    MV.far.add(m);
    return m;
  }

  /**
   * 호수 — 마을 북서쪽 들판. v4.1.0 까지 호수는 코드에 아예 없었다(사용자 제보 "호수가 없네").
   *
   * 모래 물가 → 얕은 물 → 넓은 수면 순으로 겹쳐 깔고, 수면에는 물결 캔버스 텍스처를 흘린다
   * (`MV.lakeTex` — pet3d.js frame 이 offset 을 조금씩 밀어 반짝이게 한다). 섬 하나와
   * 나룻배·부두를 두어 크기 감을 준다. 수면 메시만 굽지 않고 따로 둔다(텍스처를 움직여야 해서).
   */
  function buildLake(cx, cz, rx, rz) {
    var N = 72, ring = [];
    for (var i = 0; i < N; i++) {
      var a = (i / N) * Math.PI * 2;
      // 물가를 조금씩 흔든다 — 완전한 타원은 인공적으로 보인다.
      var wob = 1 + Math.sin(a * 3 + 0.7) * 0.05 + Math.sin(a * 5 + 2.1) * 0.03;
      ring.push([cx + Math.cos(a) * rx * wob, cz + Math.sin(a) * rz * wob]);
    }
    MV.ribbon(MV.far, ring, 6.5, 0.02, 0xdccb98, { closed: true, rough: 1 });       // 모래 물가
    MV.ribbon(MV.far, ring, 4.0, 0.034, 0xa6e0ee, { closed: true, rough: 0.4 });  // 얕은 물

    var c = document.createElement('canvas');
    c.width = c.height = 256;
    var g2 = c.getContext('2d');
    g2.fillStyle = '#5fb6dc'; g2.fillRect(0, 0, 256, 256);
    for (var k = 0; k < 240; k++) {
      var x = Math.random() * 256, y = Math.random() * 256, w = 5 + Math.random() * 20;
      g2.strokeStyle = 'rgba(255,255,255,' + (0.05 + Math.random() * 0.15).toFixed(3) + ')';
      g2.lineWidth = 0.8 + Math.random() * 1.6;
      g2.beginPath(); g2.moveTo(x, y); g2.lineTo(x + w, y + 0.7); g2.stroke();
    }
    for (var k2 = 0; k2 < 40; k2++) {
      var x2 = Math.random() * 256, y2 = Math.random() * 256;
      g2.fillStyle = 'rgba(255,255,255,' + (0.16 + Math.random() * 0.3).toFixed(3) + ')';
      g2.beginPath(); g2.arc(x2, y2, 0.8 + Math.random() * 1.4, 0, 6.2832); g2.fill();
    }
    var tex = new T.CanvasTexture(c);
    tex.wrapS = tex.wrapT = T.RepeatWrapping;
    tex.repeat.set(5, 3.2);
    if (T.SRGBColorSpace) tex.colorSpace = T.SRGBColorSpace;
    MV.lakeTex = tex;
    var water = new T.Mesh(new T.CircleGeometry(1, 72), new T.MeshStandardMaterial({
      color: 0xffffff, map: tex, roughness: 0.13, metalness: 0.42,
      transparent: true, opacity: 0.97
    }));
    water.rotation.x = -Math.PI / 2;
    water.position.set(cx, 0.05, cz);
    water.scale.set(rx - 3, rz - 3, 1);
    MV.scene.add(water);
    MV.lake = water;

    // 섬 하나 — 모래 둔덕 + 나무
    var icx = cx + rx * 0.3, icz = cz - rz * 0.16;
    var island = new T.Mesh(new T.CircleGeometry(1, 26), MV.mat(0xe4d5a4, { rough: 1 }));
    island.rotation.x = -Math.PI / 2;
    island.position.set(icx, 0.075, icz);
    island.scale.set(rx * 0.15, rz * 0.2, 1);
    MV.far.add(island);
    farTree(icx - rx * 0.03, icz, 2.6, 0x5f9f57, true);
    farTree(icx + rx * 0.05, icz - rz * 0.06, 2.0, 0x6aa85e, true);

    // 부두 — 물가에서 호수로
    var dockX = cx - rx * 0.52, dockZ = cz + rz * 0.72;
    var dock = MV.group(MV.far, dockX, 0, dockZ, 0.4);
    MV.box(dock, 2.0, 0.14, 16, null, 0, 0.28, -3, { material: MV.mat(0xb98f5e, { rough: 0.9 }) });
    for (var d = 0; d < 5; d++) {
      MV.box(dock, 0.3, 1.1, 0.3, null, -0.85, 0.55, 3.6 - d * 3.4, { material: MV.mat(0x8d6a44, { rough: 0.9 }) });
      MV.box(dock, 0.3, 1.1, 0.3, null, 0.85, 0.55, 3.6 - d * 3.4, { material: MV.mat(0x8d6a44, { rough: 0.9 }) });
    }
    // 나룻배 한 척
    var boat = MV.group(MV.far, dockX + 3.2, 0.1, dockZ - 8.5, 0.9);
    MV.box(boat, 1.1, 0.42, 3.0, null, 0, 0.2, 0, { material: MV.mat(0xf2e6cc, { rough: 0.85 }) });
    MV.box(boat, 0.9, 0.2, 2.2, null, 0, 0.42, 0, { material: MV.mat(0x8d6a44, { rough: 0.9 }) });
    return water;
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

  function farTree(x, z, s, col, force) {
    // 물 위·다리 위에는 나무를 세우지 않는다(v4.2.1). 섬나무처럼 일부러 물 안에 두는 것은 force.
    if (!force && MV.inWater(x, z, 2.0)) return null;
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
    MV.far.add(g);
    return g;
  }

  function distantForest() {
    // 마을 둘레 시골 풍경 — 대지 밖 60~200m에 나무 숲·밭·강이 이어진다.
    var seed = 7;
    function rnd() { seed = (seed * 16807) % 2147483647; return seed / 2147483647; }

    // 강 — v4.2.0 에서 **마을 대지 서쪽**으로 옮겼다. 강물·부두·유람선은 `harbor.js` 가
    //  같은 좌표(layout.rs RIVER_PTS)로 그린다. 여기서는 강 건너편 다리와 길만 둔다.
    (function bridge() {
      // 강을 동서로 가로지르는 다리 (강 중심 x −129 · z −188 부근)
      var g = MV.group(MV.far, -129, 0, -188, 0.02);
      MV.box(g, 44, 0.5, 5.0, null, 0, 1.4, 0, { material: MV.mat(0xcdbb98, { rough: 0.9 }) });
      for (var k = 0; k < 4; k++) {
        MV.box(g, 0.7, 1.6, 0.7, null, -16 + k * 11, 0.8, 0, { material: MV.mat(0xb8a684, { rough: 0.9 }) });
      }
      [-2.2, 2.2].forEach(function (z) {
        MV.box(g, 42, 0.14, 0.16, null, 0, 2.3, z, { material: MV.mat(0xe8dcc0, { rough: 0.8 }) });
      });
    })();
    // 강 동쪽 기슬 길 — 항구에서 북쪽 다리로
    MV.ribbon(MV.far, [[-104, -96], [-108, -136], [-118, -170], [-126, -186]], 2.2, 0.02, 0xdcc9a6, { rough: 0.96 });
    // 다리 건너 서쪽 들길
    MV.ribbon(MV.far, [[-138, -190], [-168, -198], [-212, -212]], 2.2, 0.02, 0xdcc9a6, { rough: 0.96 });
    // 마을 남쪽 길 (서킷 동쪽을 돌아 나간다)
    MV.ribbon(MV.far, [[95, 6], [104, 40], [116, 84], [136, 132]], 2.4, 0.02, 0xdcc9a6, { rough: 0.96 });

    // 밭 — 이랑 무늬 원판 대신 줄무늬 판
    function farmPlot(cx, cz, w, d, rot, colA, colB) {
      var g = MV.group(MV.far, cx, 0, cz, rot);
      MV.box(g, w, 0.06, d, null, 0, 0.03, 0, { material: MV.mat(colA, { rough: 1 }), shadow: false });
      var n = Math.floor(w / 1.6);
      for (var i = 0; i < n; i++) {
        MV.box(g, 0.9, 0.08, d * 0.94, null, -w / 2 + 0.8 + i * 1.6, 0.05, 0, { material: MV.mat(colB, { rough: 1 }), shadow: false });
      }
      return g;
    }
    var FARM_COLS = [[0xc9cf8a, 0xb4bd6e], [0xd6c69a, 0xc0ae7e], [0xa9c98a, 0x8fb56e], [0xd8cdb4, 0xc4b596]];
    // v4.2.0 — 공원이 4배로 넓어져 북쪽 밭들은 강 건너·대지 밖으로 물렸다.
    var farms = [[-172, -62, 20, 12, 0.1], [-208, 24, 22, 15, -0.05], [-166, -108, 20, 12, 0.06],
      [-56, 102, 24, 15, 0.04], [-16, 106, 22, 14, -0.03],
      [40, 102, 26, 15, 0.08], [76, 106, 20, 13, -0.06], [-206, 104, 18, 12, 0.02]];
    farms.forEach(function (f, i) {
      var c = FARM_COLS[i % 4];
      farmPlot(f[0], f[1], f[2], f[3], f[4], c[0], c[1]);
    });

    // 나무 숲 — 강가·밭두렁·대지 둘레
    for (var c2 = 0; c2 < 34; c2++) {
      var a2 = rnd() * Math.PI * 2;
      var r2 = 52 + rnd() * 130;
      var cx2 = Math.cos(a2) * r2, cz2 = Math.sin(a2) * r2;
      if (cx2 > -126 && cx2 < 100 && cz2 > -136 && cz2 < 136) continue;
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
    belt(-260, -152, 240, -160, 34, 3.2, 5.4);
    belt(-168, -95, -186, 110, 12, 3.0, 4.6);
    belt(165, -80, 172, 120, 11, 3.0, 4.6);
    belt(-120, 135, 150, 145, 18, 3.0, 4.8);
    // v4.2.1 — 호수 건너편(북·북서)까지 카메라가 갈 수 있게 되어, 그 너머에도 숲 띠를 둔다.
    //  제2의 마을을 지을 자리(호수 북쪽 ±400~500)는 비워 두고, 그 바깥 가장자리에만 심는다.
    belt(-330, -360, 330, -372, 30, 3.4, 6.0);
    belt(-320, -470, 300, -486, 26, 3.6, 6.4);
    belt(-420, -230, -430, 150, 14, 3.4, 5.6);
    belt(420, -180, 430, 190, 14, 3.4, 5.6);

    // 강가 버들
    for (var k = 0; k < 40; k++) {
      var t = k / 39;
      var px = -300 + t * 560;
      var pz = -104 - Math.sin(t * 3.1) * 16 + (k % 2) * 8;
      farTree(px + (rnd() - 0.5) * 12, pz + (rnd() - 0.5) * 10, 2.2 + rnd() * 1.6, 0x74b26a);
    }
  }

  function buildNature() {
    // 강 — 서쪽 대각선(호수로 흘러든다) · 동쪽 대각선 (v4.1.1: 더 넓고 진한 물빛으로 —
    //  안개에 묻혀 실오라기처럼 보이던 것을 화면에서 강으로 읽히게)
    waterLine([-520, 300], [-105, -248], 66);
    waterLine([170, -330], [430, 190], 52);

    // 먼 산맥 — 마을을 한 바퀴 감싸는 능선 세 겹(가까운 산 → 중간 산 → 먼 산)
    mountainBand({ radius: 760, count: 26, seg: 14, minH: 30, maxH: 74, sharp: 1.7, rough: 3, lowCol: 0x9ecd7c, highCol: 0x6b9a63, seed: 5 });
    mountainBand({ radius: 990, count: 22, seg: 14, minH: 58, maxH: 128, sharp: 1.75, rough: 4, lowCol: 0xa6c9bd, highCol: 0x567c8b, seed: 19 });
    mountainBand({ radius: 1215, count: 20, seg: 16, minH: 92, maxH: 186, sharp: 1.8, rough: 5, lowCol: 0xb9d5de, highCol: 0x7493a8, seed: 37 });

    distantForest();

    // 호수 — 마을 북쪽 들판. 기본 시점에서 마을 바로 위로 보이고, 서쪽 강이 이 호수로 흘러든다.
    buildLake(10, -250, 118, 62);
    waterLine([-30, -190], [-6, -118], 16);

    // 구름
    cloudPuff(-330, 150, -320, 30);
    cloudPuff(60, 175, -430, 38);
    cloudPuff(360, 140, -220, 26);
    cloudPuff(-470, 128, 90, 24);
    cloudPuff(190, 158, 380, 32);
    cloudPuff(-70, 138, 470, 26);
  }

  // ---------------------------------------------------------------- 나무
  // 종류: round(둥근) · pine(뾰족) · blossom(꽃나무) · autumn(가을색)
  MV.tree = function (x, z, s, o) {
    o = o || {};
    // 물 위에는 나무를 세우지 않는다(v4.2.1) — 강·호수 위에 서 있던 나무들.
    if (!o.force && MV.inWater && MV.inWater(x, z, 0.8)) return null;
    MV.logProp('tree', x, z, 0.55 * (s || 1));
    var kind = o.kind || 'round';
    var g = new T.Group();
    g.position.set(x, 0, z);
    g.scale.setScalar(s || 1);
    g.rotation.y = (x * 1.7 + z * 0.9) % 3.14;
    var trunkCol = kind === 'blossom' ? 0x9a6a55 : 0x8d6444;
    MV.cyl(g, 0.13, 0.2, 1.5, o.trunk || trunkCol, 0, 0.75, 0, { seg: 7, rough: 0.95 });
    // 뿌리 플레어
    MV.cone(g, 0.34, 0.32, null, 0, 0.14, 0, { material: MV.mat(trunkCol, { rough: 0.95 }), seg: 7 });
    var leafA, leafB, leafC;
    if (kind === 'blossom') {
      leafA = MV.mat(0xf7b6cb, { flat: true, rough: 0.9 });
      leafB = MV.mat(0xee9dbb, { flat: true, rough: 0.9 });
      leafC = MV.mat(0xffe0ea, { flat: true, rough: 0.9 });
    } else if (kind === 'autumn') {
      leafA = MV.mat(0xe8a33c, { flat: true, rough: 0.92 });
      leafB = MV.mat(0xd07a34, { flat: true, rough: 0.92 });
      leafC = MV.mat(0xf2c24e, { flat: true, rough: 0.92 });
    } else if (kind === 'pine') {
      leafA = MV.mat(0x3f7f4a, { flat: true, rough: 0.95 });
      leafB = MV.mat(0x356f42, { flat: true, rough: 0.95 });
      leafC = MV.mat(0x4a8f52, { flat: true, rough: 0.95 });
    } else {
      leafA = MV.mat(o.leaf || 0x5fae5a, { flat: true, rough: 0.92 });
      leafB = MV.mat(o.leaf2 || 0x4f9c4c, { flat: true, rough: 0.92 });
      leafC = MV.mat(0x74bd65, { flat: true, rough: 0.92 });
    }
    if (kind === 'pine') {
      var hs = [1.35, 1.1, 0.82];
      for (var i = 0; i < 3; i++) {
        var m = new T.Mesh(MV.coneGeo(hs[i], 1.15, 7), i === 1 ? leafB : leafA);
        m.position.y = 1.5 + i * 0.68;
        m.castShadow = true; m.receiveShadow = true;
        g.add(m);
      }
      // 남은 눈·열매 같은 포인트
      var pn = new T.Mesh(MV.coneGeo(0.5, 0.9, 6), leafC);
      pn.position.y = 3.35;
      g.add(pn);
    } else {
      var big = new T.Mesh(new T.IcosahedronGeometry(0.96, 0), leafA);
      big.position.set(0, 2.2, 0);
      big.castShadow = true; big.receiveShadow = true;
      g.add(big);
      [[0.66, 1.86, 0.3, 0.68, leafB], [-0.62, 1.9, -0.26, 0.64, leafC],
        [0.26, 1.66, -0.64, 0.56, leafB], [-0.28, 2.44, 0.54, 0.52, leafC],
        [0.56, 2.5, -0.34, 0.48, leafA]].forEach(function (p, i2) {
        var m = new T.Mesh(new T.IcosahedronGeometry(p[3], 0), p[4]);
        m.position.set(p[0], p[1], p[2]);
        m.castShadow = true; m.receiveShadow = true;
        g.add(m);
      });
      if (kind === 'blossom') {
        // 떨어진 꽃잎
        var petals = [];
        for (var k = 0; k < 7; k++) {
          var a = k * 2.4;
          petals.push({ x: Math.cos(a) * (0.5 + (k % 3) * 0.4), y: 0.03, z: Math.sin(a) * (0.5 + (k % 2) * 0.5), s: 0.8 });
        }
        MV.inst(g, MV.sphGeo(0.08, 4, 3), MV.mat(0xfbd0dd, { rough: 0.9 }), petals, { shadow: false });
      }
    }
    MV.flatten(g);
    MV.root.add(g);
    return g;
  };

  // ---------------------------------------------------------------- 나무 20종 (v4.2.0)
  // 산림욕장·마을에 심는 **수형·색감·수피가 서로 다른** 20종. 기존 MV.tree(둥근·뾰족·꽃나무·가을색)
  // 4종은 그대로 두고, 여기서는 종마다 실루엣(원뿔·기둥·우산·수양·대나무·야자…)을 다르게 짓는다.
  // 나무 한 그루는 짓자마자 MV.flatten 으로 한 메시로 구워 두고(그리기 호출 1), 마을 전체는
  // 다시 MV.bakeStatic 이 통째로 합치므로 수백 그루를 심어도 그리기 호출은 늘지 않는다.
  MV.TREE_NAMES = ['소나무', '잣나무', '전나무', '참나무', '느티나무', '은행나무', '단풍나무', '자작나무',
    '벚나무', '버드나무', '포플러', '플라타너스', '밤나무', '대나무', '야자수', '매화나무',
    '이팝나무', '향나무', '동백나무', '오동나무'];

  MV.treeSp = function (parent, x, z, s, sp, o) {
    o = o || {};
    if (!o.force && MV.inWater && MV.inWater(x, z, 0.8)) return null;
    sp = ((sp | 0) % MV.TREE_NAMES.length + MV.TREE_NAMES.length) % MV.TREE_NAMES.length;
    s = s || 1;
    MV.logProp('tree', x, z, 0.6 * s);
    var g = new T.Group();
    g.position.set(x, 0, z);
    g.scale.setScalar(s);
    g.rotation.y = (x * 1.31 + z * 0.77) % 3.14;
    // 수피 색 — 종마다 다르다(자작나무 흰색, 소나무 붉은 갈색, 벚나무 회갈색 …)
    var BARK = [0xa9653f, 0x8a5c34, 0x6f4a30, 0x7a5334, 0x8d6a45, 0x9a7a4e, 0x7a4a34, 0xe4e0d4,
      0x8a6a5a, 0x7f6a4a, 0x9a8a68, 0xb0a48a, 0x6f5234, 0x8fb24a, 0xa8946a, 0x533f31,
      0x7f6a52, 0x6b4f38, 0x5a4433, 0x6f5a40];
    var bark = MV.mat(o.trunk || BARK[sp], { rough: 0.95 });
    function trunk(h, r0, r1, tx, tz, tilt) {
      MV.cyl(g, r1, r0, h, null, tx || 0, h / 2, tz || 0, { seg: 7, rz: tilt || 0, material: bark });
    }
    function ball(r, y, sx, sy, sz, tx, tz, mat) {
      MV.sph(g, r, null, tx || 0, y, tz || 0, { sx: sx || 1, sy: sy || 1, sz: sz || 1, material: mat, wseg: 7, hseg: 5 });
    }
    function cone(r, h, y, mat, seg) {
      MV.cone(g, r, h, null, 0, y, 0, { seg: seg || 7, material: mat });
    }
    var G1 = MV.mat(0x3f7f45, { flat: true, rough: 0.95 });
    var G2 = MV.mat(0x356f3c, { flat: true, rough: 0.95 });
    var G3 = MV.mat(0x4d9350, { flat: true, rough: 0.95 });
    var G4 = MV.mat(0x6ab05a, { flat: true, rough: 0.92 });
    var G5 = MV.mat(0x84c46a, { flat: true, rough: 0.92 });
    var G6 = MV.mat(0x9ad07a, { flat: true, rough: 0.92 });
    var BG = MV.mat(0x5f9a78, { flat: true, rough: 0.95 });
    var BLU = MV.mat(0x6d9a8c, { flat: true, rough: 0.95 });
    var YEL = MV.mat(0xe8bf3c, { flat: true, rough: 0.9 });
    var YEL2 = MV.mat(0xd6a62c, { flat: true, rough: 0.9 });
    var ORG = MV.mat(0xd8722e, { flat: true, rough: 0.9 });
    var RED = MV.mat(0xc2452e, { flat: true, rough: 0.9 });
    var RED2 = MV.mat(0xa8342a, { flat: true, rough: 0.9 });
    var PINK = MV.mat(0xf2aac4, { flat: true, rough: 0.9 });
    var PINK2 = MV.mat(0xe08aa8, { flat: true, rough: 0.9 });
    var WHT = MV.mat(0xf4f2e2, { flat: true, rough: 0.9 });
    var PUR = MV.mat(0x9a6fb8, { flat: true, rough: 0.9 });
    g.userData.species = sp;
    g.userData.speciesName = MV.TREE_NAMES[sp];
    switch (sp) {
      case 0:  // 소나무 — 붉은 기둥 + 위로 솟은 3단 원뿔
        trunk(2.6, 0.19, 0.13, 0, 0, 0.03);
        cone(1.5, 1.9, 3.0, G1); cone(1.2, 1.7, 3.9, G2); cone(0.85, 1.5, 4.7, G3);
        break;
      case 1:  // 잣나무 — 더 가늘고 높은 4단
        trunk(3.2, 0.2, 0.11, 0, 0, 0);
        for (var i1 = 0; i1 < 4; i1++) cone(1.35 - i1 * 0.26, 1.9, 2.4 + i1 * 1.05, [G1, G2, G1, G3][i1]);
        break;
      case 2:  // 전나무 — 청록빛 처진 층
        trunk(2.2, 0.2, 0.12, 0, 0, 0);
        for (var i2 = 0; i2 < 5; i2++) {
          MV.cone(g, 1.6 - i2 * 0.28, 1.5, null, 0, 2.0 + i2 * 0.7, 0, { seg: 8, material: i2 % 2 ? BLU : G2 });
        }
        break;
      case 3:  // 참나무 — 굵은 줄기 + 넓은 둥근 덩어리
        trunk(2.0, 0.26, 0.18, 0, 0, 0);
        ball(1.3, 2.9, 1.15, 0.9, 1.1, 0, 0, G4);
        ball(0.9, 2.4, 1, 0.9, 1, 0.9, 0.4, G3);
        ball(0.85, 2.5, 1, 0.9, 1, -0.85, -0.5, G5);
        break;
      case 4:  // 느티나무 — 우산처럼 넓게 퍼진 수관
        trunk(2.4, 0.24, 0.16, 0, 0, 0);
        ball(1.5, 3.1, 1.5, 0.55, 1.4, 0, 0, G5);
        ball(1.0, 2.8, 1, 0.7, 1, 1.2, 0.3, G4);
        ball(0.95, 2.9, 1, 0.7, 1, -1.1, -0.4, G6);
        break;
      case 5:  // 은행나무 — 노란 단풍, 둥근 원뿔
        trunk(2.5, 0.2, 0.13, 0, 0, 0);
        cone(1.45, 2.6, 3.0, YEL); cone(1.0, 2.0, 4.2, YEL2);
        break;
      case 6:  // 단풍나무 — 붉은 단풍
        trunk(1.9, 0.2, 0.13, 0, 0, 0.02);
        ball(1.15, 2.5, 1.15, 0.9, 1.1, 0, 0, RED);
        ball(0.85, 2.2, 1, 0.85, 1, 0.8, 0.5, RED2);
        ball(0.8, 2.4, 1, 0.85, 1, -0.75, -0.45, ORG);
        break;
      case 7:  // 자작나무 — 흰 수피, 가는 기둥, 성긴 잎
        trunk(3.4, 0.12, 0.09, 0, 0, 0.02);
        MV.box(g, 0.19, 0.06, 0.19, null, 0, 1.1, 0, { material: MV.mat(0x6b6b63, { rough: 0.9 }), shadow: false });
        ball(0.85, 3.4, 1, 0.8, 1, 0.15, 0, G6);
        ball(0.7, 2.7, 1, 0.75, 1, -0.35, 0.25, G5);
        ball(0.55, 4.0, 1, 0.7, 1, -0.1, -0.2, G6);
        break;
      case 8:  // 벚나무 — 옆으로 퍼진 분홍 꽃
        trunk(1.9, 0.22, 0.15, 0, 0, 0.04);
        ball(1.15, 2.7, 1.3, 0.72, 1.15, 0, 0, PINK);
        ball(0.85, 2.4, 1, 0.75, 1, 1.0, 0.35, PINK2);
        ball(0.8, 2.5, 1, 0.75, 1, -0.95, -0.3, PINK);
        break;
      case 9:  // 버드나무 — 늘어지는 가지
        trunk(2.6, 0.22, 0.14, 0, 0, 0.02);
        ball(1.0, 3.1, 1.15, 0.7, 1.1, 0, 0, G5);
        for (var i9 = 0; i9 < 7; i9++) {
          var a9 = i9 * 0.9;
          MV.cone(g, 0.16, 1.9, null, Math.cos(a9) * 0.9, 2.5, Math.sin(a9) * 0.9,
            { seg: 5, rz: Math.cos(a9) * 0.12, material: i9 % 2 ? G4 : G6 });
        }
        break;
      case 10:  // 포플러 — 기둥처럼 곧은 수형
        trunk(2.0, 0.16, 0.11, 0, 0, 0);
        ball(1.0, 3.4, 0.72, 2.0, 0.72, 0, 0, G5);
        ball(0.8, 5.0, 0.6, 1.2, 0.6, 0, 0, G6);
        break;
      case 11:  // 플라타너스 — 넓고 평평한 수관, 얼룩 수피
        trunk(2.5, 0.28, 0.18, 0, 0, 0);
        MV.cyl(g, 0.3, 0.31, 0.5, null, 0, 1.4, 0, { seg: 7, material: MV.mat(0xc9c2a6, { rough: 0.92 }) });
        ball(1.7, 3.4, 1.4, 0.5, 1.3, 0, 0, G3);
        ball(1.0, 3.9, 1, 0.55, 1, 1.3, 0.4, G4);
        ball(0.95, 3.8, 1, 0.55, 1, -1.2, -0.5, G2);
        break;
      case 12:  // 밤나무 — 가시 밤송이
        trunk(2.2, 0.24, 0.16, 0, 0, 0);
        ball(1.25, 2.9, 1.1, 0.95, 1.1, 0, 0, G3);
        [[0.75, 2.5, 0.4], [-0.7, 2.4, -0.3], [0.1, 3.4, -0.5]].forEach(function (p) {
          MV.sph(g, 0.22, null, p[0] + 0.3, p[1] + 0.6, p[2], { material: MV.mat(0x8a6a3a, { flat: true, rough: 0.95 }), wseg: 5, hseg: 4 });
        });
        break;
      case 13:  // 대나무 — 가는 대 여럿 + 잎 덩어리
        for (var i13 = 0; i13 < 6; i13++) {
          var dx13 = Math.cos(i13 * 2.1) * 0.32, dz13 = Math.sin(i13 * 2.1) * 0.32;
          MV.cyl(g, 0.045, 0.06, 4.2 + (i13 % 3) * 0.5, null, dx13, (4.2 + (i13 % 3) * 0.5) / 2, dz13,
            { seg: 5, material: MV.mat(0x8fb24a, { rough: 0.85 }) });
        }
        ball(0.85, 4.2, 1.1, 0.6, 1.1, 0, 0, G6);
        ball(0.7, 4.9, 1, 0.5, 1, 0.25, 0.2, G5);
        break;
      case 14:  // 야자수 — 휜 줄기 + 부채 잎
        MV.cyl(g, 0.16, 0.22, 4.0, null, 0, 2.0, 0, { seg: 7, rz: 0.12, material: MV.mat(0xa88f66, { rough: 0.92 }) });
        for (var i14 = 0; i14 < 7; i14++) {
          var a14 = i14 * (Math.PI * 2 / 7);
          MV.cone(g, 0.42, 2.4, null, Math.cos(a14) * 0.9, 4.0 + Math.sin(i14) * 0.1, Math.sin(a14) * 0.9,
            { seg: 4, rx: Math.sin(a14) * 1.15, rz: -Math.cos(a14) * 1.15, material: i14 % 2 ? G4 : G5 });
        }
        MV.sph(g, 0.3, 0x8a6a3a, 0.3, 3.9, 0, { wseg: 6, hseg: 4, material: MV.mat(0x8a6a3a, { rough: 0.9 }) });
        break;
      case 15:  // 매화나무 — 비틀린 검은 줄기, 성긴 분홍 꽃
        trunk(2.4, 0.2, 0.12, 0, 0, 0.12);
        trunk(1.2, 0.09, 0.06, 0.35, 0, 0.9);
        MV.cyl(g, 0.09, 0.06, 1.2, null, -0.4, 2.4, 0, { seg: 6, rz: -0.7, material: MV.mat(0x533f31, { rough: 0.95 }) });
        [[0.55, 3.1, 0.1, 0.34], [-0.5, 3.0, -0.15, 0.3], [0.1, 3.5, 0.2, 0.26], [-0.1, 2.6, 0.35, 0.24]].forEach(function (p, i15) {
          ball(p[3], p[1], 1.2, 0.8, 1.2, p[0], p[2], i15 % 2 ? PINK : PINK2);
        });
        break;
      case 16:  // 이팝나무 — 흰 꽃송이
        trunk(2.3, 0.22, 0.15, 0, 0, 0);
        ball(1.2, 2.9, 1.2, 0.85, 1.15, 0, 0, WHT);
        ball(0.85, 3.4, 1, 0.6, 1, 0.6, 0.4, WHT);
        ball(0.8, 3.3, 1, 0.6, 1, -0.6, -0.4, MV.mat(0xe8e6d2, { flat: true, rough: 0.9 }));
        break;
      case 17:  // 향나무 — 나선으로 감긴 기둥
        trunk(0.9, 0.14, 0.12, 0, 0, 0);
        for (var i17 = 0; i17 < 6; i17++) {
          var a17 = i17 * 1.05;
          MV.sph(g, 0.55 - i17 * 0.04, null, Math.cos(a17) * 0.3, 1.1 + i17 * 0.5, Math.sin(a17) * 0.3,
            { sy: 0.75, material: i17 % 2 ? BG : BLU, wseg: 6, hseg: 5 });
        }
        break;
      case 18:  // 동백나무 — 짙은 윤기 잎 + 붉은 꽃
        trunk(1.5, 0.18, 0.13, 0, 0, 0);
        ball(1.15, 2.0, 1.15, 0.9, 1.15, 0, 0, G2);
        [[0.6, 1.9, 0.5], [-0.55, 1.8, -0.4], [0.15, 2.5, -0.5], [-0.3, 2.4, 0.45]].forEach(function (p) {
          MV.sph(g, 0.16, null, p[0], p[1], p[2], { material: RED, wseg: 5, hseg: 4 });
        });
        break;
      default:  // 오동나무 — 큰 잎 + 보라 꽃송이
        trunk(2.4, 0.26, 0.18, 0, 0, 0);
        ball(1.5, 3.0, 1.35, 0.6, 1.3, 0, 0, G4);
        ball(0.9, 3.6, 1, 0.6, 1, 0.4, 0.3, G5);
        [[0.9, 3.9, 0.3], [-0.8, 3.8, -0.3], [0.1, 4.2, -0.6]].forEach(function (p) {
          MV.sph(g, 0.24, null, p[0], p[1], p[2], { sy: 1.3, material: PUR, wseg: 5, hseg: 4 });
        });
        break;
    }
    MV.flatten(g);
    (parent || MV.root).add(g);
    return g;
  };

  // ---------------------------------------------------------------- 꽃 5종 (v4.2.0)
  // 산림욕장·마을 화단에 심는 꽃 — 형태와 색이 뚜렷이 다른 5가지.
  MV.FLOWER_NAMES = ['해바라기', '튤립', '라벤더', '코스모스', '수국'];
  MV.flowerSp = function (parent, x, z, sp, n, o) {
    o = o || {};
    sp = ((sp | 0) % 5 + 5) % 5;
    n = n || 9;
    MV.logProp('flower', x, z, o.r || 1.1);
    var g = MV.group(parent || MV.root, x, 0, z, (x * 0.7 + z) % 3);
    var seed = o.seed || Math.round(Math.abs(x * 3 + z * 7)) % 97 + 1;
    var rr = o.r || 1.1;
    var i, a, r2;
    function place(i2, n2, rad) {
      a = (i2 * 2.399 + seed) % (Math.PI * 2);
      r2 = rad * Math.sqrt((i2 + 0.5) / n2);
      return [Math.cos(a) * r2, Math.sin(a) * r2];
    }
    var stem = MV.mat(0x4f8f42, { rough: 0.9 });
    if (sp === 0) {                     // 해바라기 — 굵은 줄기, 노란 꽃잎 원판
      var petal = MV.mat(0xf2c23c, { rough: 0.85 });
      var disc = MV.mat(0xb07a2a, { rough: 0.85 });
      for (i = 0; i < n; i++) {
        var p0 = place(i, n, rr);
        var hh = 1.15 + (i % 3) * 0.22;
        MV.cyl(g, 0.035, 0.05, hh, null, p0[0], hh / 2, p0[1], { seg: 5, material: stem });
        MV.sph(g, 0.075, null, p0[0], hh + 0.06, p0[1], { material: disc, wseg: 5, hseg: 4 });
        for (var k0 = 0; k0 < 8; k0++) {
          var aa = k0 * (Math.PI / 4);
          MV.cone(g, 0.045, 0.16, null, p0[0] + Math.cos(aa) * 0.1, hh + 0.06, p0[1] + Math.sin(aa) * 0.1,
            { seg: 3, rx: Math.sin(aa) * 1.5, rz: -Math.cos(aa) * 1.5, material: petal, shadow: false });
        }
      }
    } else if (sp === 1) {             // 튤립 — 잔 모양 꽃
      var cols = [0xe2483c, 0xf2a03c, 0xf07aa8, 0xd24a7a];
      for (i = 0; i < n; i++) {
        var p1 = place(i, n, rr * 0.8);
        MV.cyl(g, 0.022, 0.028, 0.42, null, p1[0], 0.21, p1[1], { seg: 5, material: stem });
        MV.sph(g, 0.09, null, p1[0], 0.47, p1[1], { sy: 1.35, material: MV.mat(cols[i % 4], { rough: 0.8 }), wseg: 6, hseg: 5 });
        MV.box(g, 0.19, 0.03, 0.19, null, p1[0], 0.3, p1[1], { material: stem, shadow: false });
      }
    } else if (sp === 2) {             // 라벤더 — 회록색 잎 + 보라 이삭
      for (i = 0; i < n * 2; i++) {
        var p2 = place(i, n * 2, rr);
        MV.cyl(g, 0.018, 0.03, 0.5 + (i % 3) * 0.12, null, p2[0], (0.5 + (i % 3) * 0.12) / 2, p2[1], { seg: 4, material: MV.mat(0x8aa87a, { rough: 0.9 }) });
        MV.sph(g, 0.06, null, p2[0], 0.62 + (i % 3) * 0.12, p2[1], { sy: 2.6, material: MV.mat(i % 2 ? 0x8a6ab8 : 0x9a7ac8, { rough: 0.85 }), wseg: 5, hseg: 4 });
      }
      MV.sph(g, rr * 0.9, null, 0, 0.12, 0, { sy: 0.35, material: MV.mat(0x7f9a6a, { rough: 0.95 }), wseg: 7, hseg: 4 });
    } else if (sp === 3) {             // 코스모스 — 가는 줄기, 바람에 흔들리는 작은 꽃
      for (i = 0; i < n; i++) {
        var p3 = place(i, n * 1.4, rr);
        var h3 = 0.75 + (i % 4) * 0.13;
        MV.cyl(g, 0.014, 0.02, h3, null, p3[0], h3 / 2, p3[1], { seg: 4, material: stem });
        MV.sph(g, 0.07, null, p3[0], h3 + 0.03, p3[1], { sy: 0.45, material: MV.mat([0xf28ab8, 0xf6f2e8, 0xe05a8a][i % 3], { rough: 0.85 }), wseg: 6, hseg: 4 });
      }
    } else {                            // 수국 — 낮은 덤불에 큰 꽃송이
      MV.sph(g, rr * 0.75, null, 0, 0.3, 0, { sy: 0.55, material: MV.mat(0x4f8a4a, { rough: 0.92 }), wseg: 8, hseg: 5 });
      for (i = 0; i < Math.max(4, n / 2); i++) {
        var p4 = place(i, Math.max(4, n / 2), rr * 0.8);
        MV.sph(g, 0.2, null, p4[0], 0.5 + (i % 2) * 0.08, p4[1],
          { material: MV.mat([0x7a9ad8, 0x9a8ad0, 0xd88ab8][i % 3], { rough: 0.85 }), wseg: 6, hseg: 5 });
      }
    }
    MV.flatten(g);
    return g;
  };

  MV.bench = function (x, z, ry) {
    MV.logProp('bench', x, z, 0.75);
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
    MV.logProp('lamp', x, z, 0.22);
    var g = MV.group(MV.root, x, 0, z, 0);
    var pole = MV.mat(0x4d4238, { metal: 0.55, rough: 0.5 });
    // 화강석 기단 → 홈 파인 기둥 → 팔 → 등롱 → 꼭지
    MV.cyl(g, 0.17, 0.21, 0.16, null, 0, 0.08, 0, { material: MV.mat(0xbdb6a8, { rough: 0.9 }), seg: 10 });
    MV.cyl(g, 0.055, 0.085, h - 0.1, null, 0, h / 2 + 0.06, 0, { material: pole, seg: 10 });
    MV.cyl(g, 0.085, 0.075, 0.1, null, 0, 0.36, 0, { material: pole, seg: 10 });
    MV.cyl(g, 0.075, 0.085, 0.1, null, 0, h - 0.42, 0, { material: pole, seg: 10 });
    // 등 아래 빛 웅덩이 — 밤에만 보이게 applyTime 이 켠다.
    var pool = new T.Mesh(new T.CircleGeometry(1.55, 24),
      new T.MeshBasicMaterial({ color: 0xffd88a, transparent: true, opacity: 0, depthWrite: false }));
    pool.rotation.x = -Math.PI / 2;
    pool.position.y = 0.035;
    pool.renderOrder = 1;
    g.add(pool);
    MV.pools = MV.pools || [];
    MV.pools.push(pool);
    // 등롱 — 유리 4면 + 쇠 틀
    var lantern = MV.group(g, 0, h + 0.02, 0, 0);
    MV.cyl(lantern, 0.19, 0.19, 0.03, null, 0, -0.16, 0, { material: pole, seg: 6 });
    var bulb = new T.Mesh(MV.sphGeo(0.17, 12, 10),
      new T.MeshStandardMaterial({ color: 0xfff8e0, emissive: 0xffca6e, emissiveIntensity: 1.3, roughness: 0.3 }));
    bulb.position.y = 0.03;
    lantern.add(bulb);
    var cage = new T.Mesh(MV.cylGeo(0.2, 0.2, 0.36, 4), MV.mat(0x6b5a49, { metal: 0.6, rough: 0.4, transparent: true, opacity: 0.16 }));
    cage.position.y = 0.03;
    lantern.add(cage);
    MV.cone(lantern, 0.27, 0.18, null, 0, 0.27, 0, { material: pole, seg: 4, ry: Math.PI / 4 });
    MV.sph(lantern, 0.045, null, 0, 0.39, 0, { material: MV.mat(0xffd166, { metal: 0.6, rough: 0.4 }) });
    MV.lampGlass = MV.lampGlass || [];
    MV.lampGlass.push(bulb);
    return g;
  };

  // ---------------------------------------------------------------- 반복 소품(인스턴싱)
  // 같은 지오메트리·재질의 작은 소품을 InstancedMesh 하나로 묶는다 — 그리기 호출을 아낀다.
  // items: [{x,y,z,rx,ry,rz,sx,sy,sz}] (부모 그룹의 지역 좌표)
  var _im = new T.Matrix4(), _iq = new T.Quaternion(), _ie = new T.Euler(), _iv = new T.Vector3(), _is = new T.Vector3();
  // 점 (px,pz) 에서 선분 (ax,az)-(bx,bz) 까지의 거리 — 소품을 길 위에 놓지 않을 때 쓴다.
  MV.distToSeg = function (px, pz, ax, az, bx, bz) {
    var dx = bx - ax, dz = bz - az;
    var L2 = dx * dx + dz * dz || 1e-9;
    var t = ((px - ax) * dx + (pz - az) * dz) / L2;
    t = t < 0 ? 0 : (t > 1 ? 1 : t);
    return Math.hypot(px - (ax + dx * t), pz - (az + dz * t));
  };

  MV.inst = function (parent, geo, mat, items, o) {    o = o || {};
    if (!items || !items.length) return null;
    var m = new T.InstancedMesh(geo, mat, items.length);
    for (var i = 0; i < items.length; i++) {
      var it = items[i];
      _ie.set(it.rx || 0, it.ry || 0, it.rz || 0);
      _iq.setFromEuler(_ie);
      _iv.set(it.x || 0, it.y || 0, it.z || 0);
      var s = it.s === undefined ? 1 : it.s;
      _is.set(it.sx === undefined ? s : it.sx, it.sy === undefined ? s : it.sy, it.sz === undefined ? s : it.sz);
      _im.compose(_iv, _iq, _is);
      m.setMatrixAt(i, _im);
    }
    m.instanceMatrix.needsUpdate = true;
    m.castShadow = o.shadow !== false;
    m.receiveShadow = o.receive !== false;
    parent.add(m);
    return m;
  };

  // 덤불 — 낮은 잎 덩어리 몇 개(서로 다른 초록).
  //  좌표가 **집 템플릿의 로컬 값**이라 검사용 소품 목록에는 넣지 않는다(월드 좌표가 아니다).
  MV.bush = function (parent, x, z, s, col) {
    s = s || 1;
    var g = MV.group(parent, x, 0, z, (x + z) % 3);
    var cA = MV.mat(col || 0x63a858, { flat: true, rough: 0.95 });
    var cB = MV.mat(0x54994c, { flat: true, rough: 0.95 });
    [[0, 0.26, 0, 1], [0.3, 0.2, 0.16, 0.72], [-0.26, 0.2, -0.1, 0.66], [0.05, 0.22, -0.28, 0.6]].forEach(function (p, i) {
      var m = new T.Mesh(new T.IcosahedronGeometry(0.34, 0), i % 2 ? cB : cA);
      m.position.set(p[0] * s, p[1] * s, p[2] * s);
      m.scale.setScalar(p[3] * s);
      m.castShadow = true; m.receiveShadow = true;
      g.add(m);
    });
    return g;
  };

  // 꽃밭 — 작은 꽃 송이를 인스턴싱 하나로.
  MV.flowers = function (parent, x, z, r, n, cols, seed) {
    MV.logProp('flower', x, z, r);
    var items = [], stems = [];
    seed = seed || 1;
    for (var i = 0; i < n; i++) {
      var a = (i * 2.399 + seed) % (Math.PI * 2);
      var rr = r * Math.sqrt((i + 0.5) / n);
      items.push({ x: Math.cos(a) * rr, y: 0.11 + (i % 3) * 0.02, z: Math.sin(a) * rr });
      stems.push({ x: Math.cos(a) * rr, y: 0.05, z: Math.sin(a) * rr, sx: 1, sy: 1, sz: 1 });
    }
    var g = MV.group(parent, x, 0, z, 0);
    MV.inst(g, MV.sphGeo(0.055, 5, 4), MV.mat(cols[0], { rough: 0.85 }), items, { shadow: false });
    // 색을 섞기 위해 두세 색은 따로 묶는다.
    for (var c = 1; c < cols.length; c++) {
      var pick = items.filter(function (it, k) { return k % cols.length === c; });
      if (pick.length) MV.inst(g, MV.sphGeo(0.055, 6, 5), MV.mat(cols[c], { rough: 0.85 }), pick, { shadow: false });
    }
    return g;
  };

  // 낮은 울타리(울타리 안 집 마당) — 기둥·가로대·넬판.
  MV.fence = function (parent, x, z, w, d, col, o) {
    o = o || {};
    var g = MV.group(parent, x, 0, z, o.ry || 0);
    var wood = MV.mat(col || 0xf6ecd8, { rough: 0.85 });
    var n = Math.max(2, Math.round(w / 0.34));
    var items = [];
    for (var i = 0; i <= n; i++) {
      items.push({ x: -w / 2 + i * (w / n), y: 0.26, z: 0 });
      items.push({ x: -w / 2 + i * (w / n), y: 0.26, z: d });
    }
    MV.inst(g, MV.boxGeo(0.07, 0.52, 0.07), wood, items, { shadow: false });
    [0, d].forEach(function (zz) {
      MV.box(g, w + 0.08, 0.055, 0.05, null, 0, 0.4, zz, { material: wood, shadow: false });
      MV.box(g, w + 0.08, 0.05, 0.045, null, 0, 0.14, zz, { material: wood, shadow: false });
    });
    [-w / 2, w / 2].forEach(function (xx) {
      MV.box(g, 0.05, 0.055, d, null, xx, 0.4, d / 2, { material: wood, shadow: false });
    });
    return g;
  };

  // 길가 연석 — 띠를 따라 돌을 일정 간격으로.
  MV.curbs = function (points, halfW, y, col, step) {
    step = step || 0.42;
    var geo = MV.boxGeo(0.34, 0.11, 0.16);
    var mat = MV.mat(col || 0xd8c8a8, { rough: 0.92 });
    var sides = [1, -1], made = 0;
    for (var s = 0; s < 2; s++) {
      var items = [];
      for (var i = 0; i < points.length - 1; i++) {
        var p = points[i], q = points[i + 1];
        var dx = q[0] - p[0], dz = q[1] - p[1];
        var L = Math.hypot(dx, dz);
        if (L < 0.01) continue;
        var nx = -dz / L, nz = dx / L;
        var n = Math.max(1, Math.round(L / step));
        var ry = -Math.atan2(dz, dx);
        for (var k = 0; k < n; k++) {
          var t = (k + 0.5) / n;
          items.push({ x: p[0] + dx * t + nx * halfW * sides[s], y: y, z: p[1] + dz * t + nz * halfW * sides[s], ry: ry });
        }
      }
      if (items.length) { MV.inst(MV.root, geo, mat, items, { shadow: false }); made++; }
    }
    return made;
  };

  MV.manhole = function (x, z) {
    MV.logProp('manhole', x, z, 0.36);
    var m = new T.Mesh(new T.CircleGeometry(0.36, 18), MV.mat(0x6a6b66, { metal: 0.5, rough: 0.7 }));
    m.rotation.x = -Math.PI / 2;
    m.position.set(x, 0.03, z);
    m.receiveShadow = true;
    MV.root.add(m);
    var ring = new T.Mesh(new T.TorusGeometry(0.36, 0.035, 5, 18), MV.mat(0x55564f, { metal: 0.5, rough: 0.7 }));
    ring.rotation.x = Math.PI / 2;
    ring.position.set(x, 0.035, z);
    MV.root.add(ring);
    return m;
  };

  MV.puddle = function (x, z, r) {
    var m = new T.Mesh(new T.CircleGeometry(r, 20),
      new T.MeshStandardMaterial({ color: 0xa8d8e0, roughness: 0.08, metalness: 0.45, transparent: true, opacity: 0.55 }));
    m.rotation.x = -Math.PI / 2;
    m.scale.set(1, 0.62, 1);
    m.position.set(x, 0.028, z);
    MV.root.add(m);
    return m;
  };

  // 밤이 되면 가로등 아래 빛 웅덩이를 켠다(applyTime 이 부른다).
  MV.setNight = function (night, k) {
    k = k === undefined ? (night ? 1 : 0) : k;
    if (MV.pools) MV.pools.forEach(function (p) { p.material.opacity = 0.30 * k; p.visible = k > 0.02; });
  };
})();
