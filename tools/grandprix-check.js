// 검사용(앱에 안 들어간다) — 30마리·카트·그랑프리를 헤드리스로 확인한다.
//
//   cargo run --release --bin snap_seq -- 6 /workspace/tmp-v410/seq.json /workspace/tmp-v410/scene.json hour=13
//   node tools/grandprix-check.js <seq.json> <scene.json> [출력폴더]
//
// 재는 것:
//   1) 카트 정면(+X)과 실제 진행 방향이 맞는가 — 예전엔 90° 옆으로 갔다(`face` 그대로 씀)
//   2) 카트 위에 로봇이 올라타 있는가(발 높이 0.30m) · 앞으로 갈 때 차체가 앞을 보는가
//   3) 30마리 LOD — 먼 로봇은 대체 메시(1조각), 가까운 로봇은 상세 · 그리기 호출 수
//   4) 그랑프리 신호(focus)가 오면 카메라가 출발선으로 부드럽게 이동하고, 터치하면 풀리는가

const fs = require('fs');
const path = require('path');
const puppeteer = require(process.env.PUPPETEER || '/workspace/scratch/threecheck/node_modules/puppeteer');

const seqPath = process.argv[2] || '/workspace/tmp-v410/seq.json';
const scenePath = process.argv[3] || '/workspace/tmp-v410/scene.json';
const outDir = process.argv[4] || '/workspace/downloads';
const TAG = process.env.TAG || 'v4.1.0';
const SRC = path.join(__dirname, '..', 'android', 'app', 'src', 'main', 'assets');
const WWW = '/tmp/pet-gp-www';
const CHROME = process.env.CHROME || '/workspace/.cache/puppeteer/chrome/linux-131.0.6778.204/chrome-linux64/chrome';

const seq = JSON.parse(fs.readFileSync(seqPath, 'utf8'));
const scene = fs.readFileSync(scenePath, 'utf8');

function copyAssets() {
  fs.rmSync(WWW, { recursive: true, force: true });
  fs.mkdirSync(WWW, { recursive: true });
  for (const f of fs.readdirSync(SRC)) {
    if (f.endsWith('.js') || f.endsWith('.html') || f.endsWith('.txt')) fs.copyFileSync(path.join(SRC, f), path.join(WWW, f));
  }
}

const wrap = (a) => { while (a > Math.PI) a -= Math.PI * 2; while (a < -Math.PI) a += Math.PI * 2; return a; };

(async () => {
  copyAssets();
  const browser = await puppeteer.launch({
    executablePath: CHROME,
    headless: 'shell',
    args: ['--no-sandbox', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader',
      '--disable-dev-shm-usage', '--allow-file-access-from-files'],
  });
  const page = await browser.newPage();
  await page.setViewport({ width: 1280, height: 800, deviceScaleFactor: 1 });
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e && e.message || e)));
  page.on('console', (m) => { if (m.type() === 'error') errors.push('console: ' + m.text()); });
  await page.evaluateOnNewDocument((sc) => { window.__CHEST__ = JSON.parse(sc).chest; }, scene);
  await page.goto('file://' + WWW + '/pet3d.html', { waitUntil: 'load' });
  await page.waitForFunction('!!window.PetApp', { timeout: 20000 });
  await new Promise((r) => setTimeout(r, 800));

  const out = { ok: true, errors: [], shots: [] };
  const base = JSON.parse(JSON.stringify(seq.frames[seq.frames.length - 1]));

  // ---- 1·2) 카트 — 한 로봇을 세 방향으로 달리게 하고 차체 정면을 잰다.
  const dirs = [
    { name: '+X', dx: 1, dz: 0 },
    { name: '-Z', dx: 0, dz: -1 },
    { name: '대각', dx: 0.7, dz: 0.7 },
  ];
  const kartRows = [];
  for (let k = 0; k < dirs.length; k++) {
    const d = dirs[k];
    const L = Math.hypot(d.dx, d.dz);
    const ux = d.dx / L, uz = d.dz / L;
    const x0 = 8, z0 = 26;              // 공원 남쪽 잔디(트인 자리)
    const yaw = Math.atan2(ux, -uz);    // 엔진 규약: 진행 방향 → yaw
    const frameA = JSON.parse(JSON.stringify(base));
    const frameB = JSON.parse(JSON.stringify(base));
    for (const f of [frameA, frameB]) {
      f.pets.forEach((p, i) => { p.driving = false; p.ride = ''; p.atHome = false; });
    }
    const p0 = frameA.pets[0], p1 = frameB.pets[0];
    p0.x = x0; p0.z = z0; p0.yaw = yaw; p0.driving = true;
    p1.x = x0 + ux * 2.0; p1.z = z0 + uz * 2.0; p1.yaw = yaw; p1.driving = true;
    await page.evaluate((j) => window.PetApp.push(JSON.stringify(j)), frameA);
    for (let s = 0; s < 20; s++) await page.evaluate(() => window.__step(1000 / 60));
    const startPos = await page.evaluate(() => window.__debug.rigs()[0]);
    await page.evaluate((j) => window.PetApp.push(JSON.stringify(j)), frameB);
    for (let s = 0; s < 90; s++) await page.evaluate(() => window.__step(1000 / 60));
    const info = await page.evaluate(() => {
      const k = window.__debug.karts();
      const r = window.__debug.rigs()[0];
      return { karts: k, rig: r, lod: window.__debug.lod() };
    });
    const kart = info.karts[0];
    const move = { x: info.rig.x - startPos.x, z: info.rig.z - startPos.z };
    const mL = Math.hypot(move.x, move.z) || 1;
    const dot = kart ? (kart.fx * move.x + kart.fz * move.z) / mL : 0;
    const errDeg = Math.acos(Math.max(-1, Math.min(1, dot))) * 180 / Math.PI;
    // 엔진 규약의 진행 방향(결정적) — (sin yaw, −cos yaw)
    const ex = Math.sin(yaw), ez = -Math.cos(yaw);
    const dotY = kart ? kart.fx * ex + kart.fz * ez : 0;
    kartRows.push({
      dir: d.name,
      errVsYaw: +(Math.acos(Math.max(-1, Math.min(1, dotY))) * 180 / Math.PI).toFixed(2),
      errVsMove: +errDeg.toFixed(2),
      kartForward: kart ? [+kart.fx.toFixed(2), +kart.fz.toFixed(2)] : null,
      expected: [+ex.toFixed(2), +ez.toFixed(2)],
      move: [+(move.x / mL).toFixed(2), +(move.z / mL).toFixed(2)],
      riderAboveKart: kart ? +(kart.riderY - kart.kartY).toFixed(3) : null,
      kartAt: kart ? [+kart.x.toFixed(2), +kart.z.toFixed(2)] : null,
      rigAt: info.rig ? [+info.rig.x.toFixed(2), +info.rig.z.toFixed(2)] : null,
      rigVisible: info.rig ? info.rig.vis : null,
    });
    if (k === 0) {
      // 이 로봇(0번)을 화면 가운데 두고 찍는다.
      await page.evaluate(() => {
        const r = window.__debug.rigs()[0];
        window.__cam(0.95, 0.26, 5.2, r ? r.x : 8, r ? r.z : 26);
      });
      await new Promise((r) => setTimeout(r, 700));
      await page.screenshot({ path: path.join(outDir, `rust-pet-${TAG}-카트.png`) });
      out.shots.push(path.join(outDir, `rust-pet-${TAG}-카트.png`));
    }
  }
  out.kart = kartRows;

  // ---- 3) 30마리 LOD — 기본 시점(70m)·가까운 시점(10m)의 그리기 호출
  await page.evaluate((j) => window.PetApp.push(JSON.stringify(j)), base);
  await new Promise((r) => setTimeout(r, 400));
  const drawStats = async () => page.evaluate(() => {
    const s = window.__debug.stats();
    return { calls: s.calls, tris: s.tris, lod: window.__debug.lod() };
  });
  await page.evaluate(() => { window.__cam(-0.35, 0.60, 70, 22, 2); });
  await new Promise((r) => setTimeout(r, 500));
  out.lodHome = await drawStats();
  await page.evaluate(() => { window.__cam(-0.1, 0.5, 12, 22, 6); });
  await new Promise((r) => setTimeout(r, 500));
  out.lodNear = await drawStats();
  await page.screenshot({ path: path.join(outDir, `rust-pet-${TAG}-가까이.png`) });
  out.shots.push(path.join(outDir, `rust-pet-${TAG}-가까이.png`));

  // ---- 4) 그랑프리 focus — 카메라가 출발선으로 이동하고, 터치하면 풀린다
  const focusFrame = JSON.parse(JSON.stringify(base));
  focusFrame.focus = { kind: 'grandprix', seq: 7, x: -26, z: 4, refX: -19.5, refZ: 9.8 };
  await page.evaluate((j) => window.PetApp.push(JSON.stringify(j)), focusFrame);
  const camBefore = await page.evaluate(() => window.__debug.cam());
  await new Promise((r) => setTimeout(r, 900));
  const camAfter = await page.evaluate(() => window.__debug.cam());
  await page.screenshot({ path: path.join(outDir, `rust-pet-${TAG}-그랑프리카메라.png`) });
  out.shots.push(path.join(outDir, `rust-pet-${TAG}-그랑프리카메라.png`));
  const movedTo = Math.hypot(camAfter.tx - (-26), camAfter.tz - 4);
  // 터치하면 자동 카메라가 풀린다.
  const released = await page.evaluate(() => {
    const ev = new Event('touchstart');
    ev.touches = [{ clientX: 400, clientY: 400 }];
    ev.preventDefault = () => {};
    document.getElementById('gl').dispatchEvent(ev);
    return true;
  });
  out.focus = {
    before: [+camBefore.tx.toFixed(1), +camBefore.tz.toFixed(1)],
    after: [+camAfter.tx.toFixed(1), +camAfter.tz.toFixed(1)],
    movedToGoal: +movedTo.toFixed(2),
    touchReleased: released,
  };

  // ---- 5) 프레임 시간 — 폰 세로(768×1664) 기준 SwiftShader 로 한 프레임 그리기(ms)
  await page.setViewport({ width: 768, height: 1664, deviceScaleFactor: 1 });
  await page.evaluate((j) => window.PetApp.push(JSON.stringify(j)), base);
  await page.evaluate(() => { window.__cam(-0.35, 0.60, 70, 22, 2); });
  await new Promise((r) => setTimeout(r, 600));
  out.frameMs = await page.evaluate(() => {
    const T = window.MV.T;
    const renderer = window.MV.renderer, scene = window.MV.scene, camera = window.MV.camera;
    for (let i = 0; i < 10; i++) renderer.render(scene, camera);
    const t0 = performance.now();
    const N = 40;
    for (let i = 0; i < N; i++) renderer.render(scene, camera);
    const ms = (performance.now() - t0) / N;
    return +ms.toFixed(2);
  });
  await page.screenshot({ path: path.join(outDir, `rust-pet-${TAG}-세로.png`) });
  out.shots.push(path.join(outDir, `rust-pet-${TAG}-세로.png`));

  // ---- 6) 실제 그랑프리 장면(엔진 스냅샷) — 트랙에 카트·로봇이 늘어섰는지
  if (process.env.GP_SEQ) {
    const gseq = JSON.parse(fs.readFileSync(process.env.GP_SEQ, 'utf8'));
    const idx = Number(process.env.GP_FRAME || (gseq.frames.length - 1));
    const f = gseq.frames[idx];
    await page.setViewport({ width: 1280, height: 800, deviceScaleFactor: 1 });
    await page.evaluate((j) => window.PetApp.push(JSON.stringify(j)), f);
    await new Promise((r) => setTimeout(r, 500));
    await page.evaluate(() => { window.__cam(0.35, 0.55, 46, -33, 0); });
    await new Promise((r) => setTimeout(r, 700));
    out.grandScene = await page.evaluate(() => {
      const w = window.__debug.world();
      const k = window.__debug.karts();
      return {
        phase: w && w.grand ? w.grand.phase : null,
        count: w && w.grand ? w.grand.count : 0,
        laps: w && w.grand ? w.grand.laps : 0,
        kartsVisible: k.length,
        focus: w ? !!w.focus : false,
        lod: window.__debug.lod(),
      };
    });
    await page.screenshot({ path: path.join(outDir, `rust-pet-${TAG}-그랑프리.png`) });
    out.shots.push(path.join(outDir, `rust-pet-${TAG}-그랑프리.png`));
  }

  out.errorsFinal = errors.slice();
  fs.writeFileSync(path.join(outDir, `rust-pet-${TAG}-그랑프리검사.json`), JSON.stringify(out, null, 1));
  console.log(JSON.stringify(out, null, 1));
  await browser.close();
})().catch((e) => {
  console.error('FAIL', e && e.stack || e);
  process.exit(1);
});
