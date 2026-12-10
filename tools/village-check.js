// 검사용(앱에 안 들어간다) — 헤드리스 크롬으로 마을을 그려 보고 고정 검사를 한다.
//
//   cd rust-pet && cargo run --release --bin snap_seq -- 4 /tmp/seq.json /tmp/scene.json hour=13
//   cargo run --release --bin layout_dump -- /tmp/layout.json
//   node tools/village-check.js /tmp/seq.json /tmp/scene.json /tmp/layout.json [출력폴더]
//
// 재는 것:
//   1) JS 예외 0
//   2) 그리기 호출(renderer.info.render.calls) · 삼각형 · 굽기 결과
//   3) 소품(MV.propLog)이 건물 안 · 길 한복판에 있는지
//   4) 상점 진열장 패널(클릭) 이 열리고 품목 수가 맞는지
//   5) 스크린샷 — 마을 전체 · 주거/공원 · 상가 · 클로드판 같은 각도 · 집 템플릿 10종

const fs = require('fs');
const path = require('path');
const puppeteer = require(process.env.PUPPETEER || '/workspace/scratch/threecheck/node_modules/puppeteer');

const seqPath = process.argv[2] || '/tmp/seq.json';
const scenePath = process.argv[3] || '/tmp/scene.json';
const layoutPath = process.argv[4] || '/tmp/layout.json';
const outDir = process.argv[5] || '/workspace/downloads';
const TAG = process.env.TAG || 'v4.0.0';
const SRC = path.join(__dirname, '..', 'android', 'app', 'src', 'main', 'assets');
const WWW = '/tmp/pet-check-www';
const CHROME = process.env.CHROME || '/workspace/.cache/puppeteer/chrome/linux-131.0.6778.204/chrome-linux64/chrome';

const seq = JSON.parse(fs.readFileSync(seqPath, 'utf8'));
const scene = fs.readFileSync(scenePath, 'utf8');
const L = JSON.parse(fs.readFileSync(layoutPath, 'utf8'));

function copyAssets() {
  fs.rmSync(WWW, { recursive: true, force: true });
  fs.mkdirSync(WWW, { recursive: true });
  for (const f of fs.readdirSync(SRC)) {
    if (f.endsWith('.js') || f.endsWith('.html') || f.endsWith('.txt')) fs.copyFileSync(path.join(SRC, f), path.join(WWW, f));
  }
}

function insideRect(x, z, r, grow) {
  const sa = Math.sin(r.a), ca = Math.cos(r.a);
  const dx = x - r.cx, dz = z - r.cz;
  const d = dx * -sa + dz * -ca;
  const l = dx * ca + dz * -sa;
  return Math.abs(d) < r.hd + (grow || 0) && Math.abs(l) < r.hw + (grow || 0);
}

function distToSeg(px, pz, a, b) {
  const dx = b[0] - a[0], dz = b[1] - a[1];
  const L2 = dx * dx + dz * dz || 1;
  let t = ((px - a[0]) * dx + (pz - a[1]) * dz) / L2;
  t = Math.max(0, Math.min(1, t));
  const qx = a[0] + dx * t, qz = a[1] + dz * t;
  return Math.hypot(px - qx, pz - qz);
}

(async () => {
  copyAssets();
  const browser = await puppeteer.launch({
    executablePath: CHROME,
    headless: 'shell',
    args: ['--no-sandbox', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader',
      '--disable-dev-shm-usage', '--allow-file-access-from-files'],
  });
  const page = await browser.newPage();
  await page.setViewport({ width: 1440, height: 900, deviceScaleFactor: 1 });
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e && e.message || e)));
  page.on('console', (m) => { if (m.type() === 'error') errors.push('console: ' + m.text()); });
  await page.evaluateOnNewDocument((sc) => { window.__CHEST__ = JSON.parse(sc).chest; }, scene);
  await page.goto('file://' + WWW + '/pet3d.html', { waitUntil: 'load' });
  await page.waitForFunction('!!window.PetApp', { timeout: 20000 });
  await new Promise((r) => setTimeout(r, 900));
  const frame = seq.frames[seq.frames.length - 1];
  await page.evaluate((j) => { window.PetApp.push(JSON.stringify(j)); }, frame);
  await new Promise((r) => setTimeout(r, 1200));

  const out = { ok: true, errors: [], shots: [] };
  out.errors = errors.slice();

  // ---- 그리기 호출·삼각형 (마을 전체 시점)
  await page.evaluate(() => { window.__cam(-0.35, 0.62, 175, 18, -2); });
  await new Promise((r) => setTimeout(r, 700));
  const info = await page.evaluate(() => {
    window.MV.renderer.render(window.MV.scene, window.MV.camera);
    const r = window.MV.renderer.info.render;
    return {
      calls: r.calls, triangles: r.triangles, props: (window.MV.propLog || []).length,
      houses: (window.MV.houses || []).length,
      bake: window.__bake ? { result: window.__bake.result || null, far: window.__bake.far || null, error: window.__bake.error || null } : null
    };
  });
  out.draw = info;

  // 서킷 시점도 같은 수치로
  await page.evaluate(() => { window.__cam(0.0, 0.55, 150, 0, 60); });
  await new Promise((r) => setTimeout(r, 600));
  out.drawCircuit = await page.evaluate(() => {
    window.MV.renderer.render(window.MV.scene, window.MV.camera);
    const r = window.MV.renderer.info.render;
    return { calls: r.calls, triangles: r.triangles };
  });

  // ---- 소품 검사 (건물 안 0 · 길 한복판 0)
  const props = await page.evaluate(() => (window.MV.propLog || []).map((p) => p.slice(0, 4)));
  const bad = [];
  const inRoad = [];
  for (const [kind, x, z, r] of props) {
    for (const rect of L.rects) {
      if (insideRect(x, z, rect, Math.min(0.35, (r || 0.3) * 0.5))) { bad.push([kind, x, z]); break; }
    }
    for (const road of L.roads) {
      let near = 1e9;
      for (let i = 1; i < road.length; i++) near = Math.min(near, distToSeg(x, z, road[i - 1], road[i]));
      if (near < 0.7) { inRoad.push([kind, x, z, +near.toFixed(2)]); break; }
    }
  }
  out.propCheck = {
    total: props.length, insideBuilding: bad.length, onRoad: inRoad.length,
    badSample: bad.slice(0, 8), roadSample: inRoad.slice(0, 8)
  };

  // ---- 상점 진열장 패널
  const shopN = await page.evaluate(() => window.__showGoods(3));
  await new Promise((r) => setTimeout(r, 400));
  const panel = await page.evaluate(() => {
    const el = document.getElementById('goods');
    if (!el || el.hidden) return null;
    return { title: (el.querySelector('b') || {}).textContent || '', rows: el.querySelectorAll('li').length,
      text: (el.innerText || '').slice(0, 180) };
  });
  out.shopPanel = { items: shopN, open: !!panel, title: panel && panel.title, rows: panel && panel.rows };
  await page.screenshot({ path: path.join(outDir, `rust-pet-${TAG}-상점패널.png`) });
  out.shots.push(path.join(outDir, `rust-pet-${TAG}-상점패널.png`));
  await page.evaluate(() => { const e = document.getElementById('goods'); if (e) e.hidden = true; });

  // ---- 스크린샷: 마을 전체 (넓게)
  await page.evaluate(() => { window.__cam(-0.30, 0.80, 200, 20, 0); });
  await new Promise((r) => setTimeout(r, 700));
  await page.screenshot({ path: path.join(outDir, `rust-pet-${TAG}-전체.png`) });
  out.shots.push(path.join(outDir, `rust-pet-${TAG}-전체.png`));

  // 주거 + 공원 — 마을을 조금 더 가까이, 위에서
  await page.evaluate(() => { window.__cam(-0.10, 0.66, 108, 22, 1.5); });
  await new Promise((r) => setTimeout(r, 600));
  await page.screenshot({ path: path.join(outDir, `rust-pet-${TAG}-주거공원.png`) });
  out.shots.push(path.join(outDir, `rust-pet-${TAG}-주거공원.png`));

  // 상가 거리
  await page.evaluate(() => { window.__cam(-1.05, 0.42, 30, 69, 0); });
  await new Promise((r) => setTimeout(r, 600));
  await page.screenshot({ path: path.join(outDir, `rust-pet-${TAG}-상가.png`) });
  out.shots.push(path.join(outDir, `rust-pet-${TAG}-상가.png`));

  // ---- 로봇 클로즈업 — 가슴 도트 LED 상태창과 머리 위 감정 기호가 보이는지
  const closeRobot = await page.evaluate(() => {
    var rigs = window.__debug.rigs();
    // 지면에 서 있는 로봇 중 가슴 LED 가 가장 밝게 켜진 로봇을 고른다(상태 표시창이 잘 보이도록).
    function chestOf(i) {
      var g = null;
      window.MV.scene.traverse((o) => { if (!g && o.userData && o.userData.petIndex === i) g = o; });
      var mean = 0, lit = 0, z = 0;
      if (!g) return { g: null, mean: 0, lit: 0, z: 0 };
      g.traverse(function (o) {
        if (o.isMesh && o.material && o.material.map && o.material.map.image && o.material.map.image.width === 72) {
          var im = o.material.map.image;
          var d = im.getContext('2d').getImageData(0, 0, im.width, im.height).data;
          var s = 0;
          for (var q = 0; q < d.length; q += 4) { var v = (d[q] + d[q + 1] + d[q + 2]) / 3; s += v; if (v > 120) lit++; }
          mean = s / (d.length / 4);
          z = o.position.z;
        }
      });
      return { g: g, mean: mean, lit: lit, z: z };
    }
    var best = null, bestMean = -1;
    for (var i = 0; i < rigs.length; i++) {
      if (!rigs[i] || !rigs[i].vis || Math.abs(rigs[i].y) > 0.4) continue;
      var c = chestOf(i);
      if (c.g && c.mean > bestMean) { bestMean = c.mean; best = { i: i, g: c.g, chest: c }; }
    }
    if (!best) return { ok: false };
    var idx = best.i, g = best.g;
    // 먼저 몇 초 굴려 감정 기호를 띄운 뒤에, 그때 로봇 자리로 카메라를 세운다(로봇은 계속 걸어간다).
    for (var k = 0; k < 150; k++) window.__step(1000 / 60);
    var p = g.position;
    window.__cam(g.rotation.y, 0.18, 5.0, p.x, p.z);
    for (var k2 = 0; k2 < 18; k2++) window.__step(1000 / 60);
    p = g.position;
    window.__cam(g.rotation.y, 0.18, 5.0, p.x, p.z);
    var chest = { w: 72, h: 56, litPixels: best.chest.lit, zFront: +best.chest.z.toFixed(3) };
    return { ok: true, index: idx, name: rigs[idx].name, face: +g.rotation.y.toFixed(2), chest: chest, fx: window.__fx().live };
  });
  await new Promise((r) => setTimeout(r, 120));
  await page.screenshot({ path: path.join(outDir, `rust-pet-${TAG}-로봇확인.png`) });
  out.closeRobot = closeRobot;
  out.shots.push(path.join(outDir, `rust-pet-${TAG}-로봇확인.png`));

  // 클로드판(g07)과 같은 각도 — 남서쪽에서 비스듬히
  await page.evaluate(() => { window.__cam(-0.92, 0.62, 112, 14, -2); });
  await new Promise((r) => setTimeout(r, 600));
  await page.screenshot({ path: path.join(outDir, `rust-pet-${TAG}-비교.png`) });
  out.shots.push(path.join(outDir, `rust-pet-${TAG}-비교.png`));

  // 놀이공원
  await page.evaluate(() => { window.__cam(0.15, 0.55, 90, 22, -54); });
  await new Promise((r) => setTimeout(r, 600));
  await page.screenshot({ path: path.join(outDir, `rust-pet-${TAG}-놀이공원.png`) });
  out.shots.push(path.join(outDir, `rust-pet-${TAG}-놀이공원.png`));

  // 집 템플릿 10종 — 대지 빈 곳에 나란히 세워 격자로 본다
  const rowInfo = await page.evaluate(() => {
    const T = window.MV.T;
    const g = new T.Group();
    window.MV.scene.add(g);
    const made = [];
    for (let i = 0; i < 10; i++) {
      const tpl = window.MV.houseTemplates[i];
      const c = tpl.clone(true);
      const col = i % 5, row = Math.floor(i / 5);
      c.position.set(2 + col * 5.4, 0, 34.5 + row * 7.4);
      c.rotation.y = 0;
      c.visible = true;
      g.add(c);
      made.push([2 + col * 5.4, 34.5 + row * 7.4]);
    }
    window.__tplRow = g;
    return made;
  });
  await page.evaluate(() => {
    window.__cam(0.0, 0.30, 26, 13.5, 39.0);
    window.MV.camera.fov = 50;
    window.MV.camera.updateProjectionMatrix();
  });
  await new Promise((r) => setTimeout(r, 700));
  out.camTpl = await page.evaluate(() => window.MV.camera.position.toArray().map((v) => +v.toFixed(1)));
  await page.screenshot({ path: path.join(outDir, `rust-pet-${TAG}-집템플릿10종.png`) });
  await page.evaluate(() => { window.MV.camera.fov = 42; window.MV.camera.updateProjectionMatrix(); });
  out.shots.push(path.join(outDir, `rust-pet-${TAG}-집템플릿10종.png`));
  out.templates = rowInfo.length;

  out.errorsFinal = errors.slice();
  fs.writeFileSync(path.join(outDir, `rust-pet-${TAG}-검사.json`), JSON.stringify(out, null, 1));
  console.log(JSON.stringify(out, null, 1));
  await browser.close();
})().catch((e) => {
  console.error('FAIL', e && e.stack || e);
  process.exit(1);
});
