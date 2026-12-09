//! 움직임·조작·차 방향을 헤드리스 Chrome 으로 재는 검사 스크립트(앱에는 들어가지 않는다).
//!
//! 준비:
//!   cd rust-pet && cargo run --release --bin snap_seq -- 40 /tmp/seq.json /tmp/scene.json
//! 실행(node + puppeteer 필요):
//!   node tools/motion-check.js /tmp/seq.json /tmp/scene.json
//!
//! 재는 것:
//!   1) 로봇 15마리의 프레임 간 이동 — 걷는 구간의 peak/mean, 50mm 넘는 순간이동 프레임, 최대 이동
//!   2) 두 손가락 팬(1:1 픽셀) · 비틀기(라디안) · 핀치(배율)
//!   3) 서킷 위 차체(+x 정면)와 진행 방향의 각도 오차
//! 결과는 JSON 한 덩어리로 찍는다 — v3.1.0 기준: peak/mean 1.03 · 50mm 점프 0 · 차 오차 ≤1.4°.

const fs = require('fs');
const puppeteer = require(process.env.PUPPETEER || 'puppeteer');

const seqPath = process.argv[2] || '/tmp/seq.json';
const scenePath = process.argv[3] || '/tmp/scene.json';
const SRC = __dirname + '/../android/app/src/main/assets';
const WWW = '/tmp/pet-motion-www';
const seq = JSON.parse(fs.readFileSync(seqPath, 'utf8'));
const scene = fs.readFileSync(scenePath, 'utf8');

function copyAssets() {
  fs.rmSync(WWW, { recursive: true, force: true });
  fs.mkdirSync(WWW, { recursive: true });
  for (const f of fs.readdirSync(SRC)) {
    if (f.endsWith('.js') || f.endsWith('.html')) fs.copyFileSync(SRC + '/' + f, WWW + '/' + f);
  }
}

async function boot(browser, w, h, touch) {
  const page = await browser.newPage();
  await page.setViewport({ width: w, height: h, hasTouch: !!touch, isMobile: !!touch, deviceScaleFactor: 1 });
  await page.evaluateOnNewDocument((sc) => { window.__CHEST__ = JSON.parse(sc).chest; }, scene);
  await page.goto('file://' + WWW + '/pet3d.html', { waitUntil: 'load' });
  await new Promise((r) => setTimeout(r, 1300));
  return page;
}

(async () => {
  copyAssets();
  const browser = await puppeteer.launch({
    executablePath: process.env.CHROME || undefined,
    headless: 'shell',
    args: ['--no-sandbox', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader',
      '--disable-dev-shm-usage', '--allow-file-access-from-files'],
  });
  const out = {};

  // ---- 1) 프레임 이동
  const page = await boot(browser, 800, 500, false);
  const frames = await page.evaluate((fs) => {
    var out = [];
    window.PetApp.push(JSON.stringify(fs[0]));
    for (var k = 1; k < fs.length; k++) {
      for (var s = 0; s < 30; s++) out.push(window.__step(1000 / 60));
      window.PetApp.push(JSON.stringify(fs[k]));
    }
    return out;
  }, seq.frames);
  let walkFrames = 0, peakSum = 0, peakN = 0, jump = 0, maxJump = 0, cars = 0;
  for (let k = 0; k + 30 < frames.length; k += 30) {
    // 차를 몰고 가는 로봇은 '걷는 구간'이 아니다 — 시속 8m/s 라 프레임 이동이 크다.
    const frameIdx = Math.floor(k / 30);
    const snap = seq.frames[frameIdx];
    for (let r = 0; r < frames[k].length; r++) {
      // 차를 몰거나 놀이기구를 탄 로봇은 '걷는 구간'이 아니다 — 프레임 이동이 설계상 크다.
      const p0 = snap && snap.pets && snap.pets[r];
      if (p0 && (p0.driving || p0.ride)) { cars++; continue; }
      const a = frames[k][r], b = frames[k + 29][r];
      if (!a || !b || !a.vis || !b.vis) continue;
      const move = Math.hypot(b.x - a.x, b.z - a.z);
      if (move < 0.25 || move > 6) continue;
      let mx = 0;
      for (let f = k + 1; f <= k + 29; f++) {
        const p = frames[f - 1][r], q = frames[f][r];
        if (!p || !q) continue;
        const d = Math.hypot(q.x - p.x, q.z - p.z);
        walkFrames++;
        if (d > mx) mx = d;
        if (d > maxJump) maxJump = d;
      }
      peakSum += mx / Math.max(1e-6, move / 29);
      peakN++;
      if (mx > 0.05) jump++;
    }
  }
  out.frames = { walkFrames, peakOverMean: +(peakSum / Math.max(1, peakN)).toFixed(2), jumpsOver50mm: jump, maxJump: +maxJump.toFixed(3), carSamples: cars };
  await page.close();

  // ---- 2) 손가락
  const gp = await boot(browser, 900, 600, true);
  await gp.evaluate((j) => window.PetApp.push(j), JSON.stringify(seq.frames[0]));
  const cdp = await gp.target().createCDPSession();
  const touch = (type, pts) => cdp.send('Input.dispatchTouchEvent', {
    type, touchPoints: pts.map((p, i) => ({ x: p[0], y: p[1], id: i, radiusX: 4, radiusY: 4, force: 1 })),
  });
  async function pan(px, py) {
    await gp.evaluate(() => window.PetApp.home());
    await new Promise((r) => setTimeout(r, 300));
    const before = await gp.evaluate(() => window.__debug.project(-10, 0, 6));
    await touch('touchStart', [[380, 300], [520, 360]]);
    for (let i = 1; i <= 6; i++) await touch('touchMove', [[380 + px / 6 * i, 300 + py / 6 * i], [520 + px / 6 * i, 360 + py / 6 * i]]);
    await touch('touchEnd', []);
    const after = await gp.evaluate(() => window.__debug.project(-10, 0, 6));
    return { dx: +(after[0] - before[0]).toFixed(1), dy: +(after[1] - before[1]).toFixed(1) };
  }
  const gesture = { pan40: await pan(40, 30), pan120: await pan(120, 80) };
  // 비틀기
  await gp.evaluate(() => window.PetApp.home());
  await new Promise((r) => setTimeout(r, 300));
  const c = [450, 340], R = 90, rot = 0.45;
  const ring = (a) => [[c[0] - Math.cos(a) * R, c[1] - Math.sin(a) * R], [c[0] + Math.cos(a) * R, c[1] + Math.sin(a) * R]];
  const az0 = await gp.evaluate(() => window.__debug.cam().az);
  await touch('touchStart', ring(0));
  for (let i = 1; i <= 6; i++) await touch('touchMove', ring(rot / 6 * i));
  await touch('touchEnd', ring(rot));
  gesture.twist = { fingerRad: rot, azDelta: +((await gp.evaluate(() => window.__debug.cam().az)) - az0).toFixed(3) };
  // 핀치
  await gp.evaluate(() => window.PetApp.home());
  await new Promise((r) => setTimeout(r, 300));
  const d0 = await gp.evaluate(() => window.__debug.cam().dist);
  await touch('touchStart', [[380, 300], [520, 300]]);
  for (let i = 1; i <= 6; i++) await touch('touchMove', [[380 - 10 * i, 300], [520 + 10 * i, 300]]);
  await touch('touchEnd', []);
  gesture.pinch = { fingerRatio: +(260 / 140).toFixed(3), distRatio: +(d0 / (await gp.evaluate(() => window.__debug.cam().dist))).toFixed(3) };
  out.gesture = gesture;
  await gp.close();

  // ---- 3) 차 방향
  const cp = await boot(browser, 800, 500, false);
  await cp.evaluate((j) => window.PetApp.push(j), JSON.stringify(seq.frames[0]));
  const errs = await cp.evaluate(() => {
    var out = [];
    for (var k = 0; k < 16; k++) window.__debug.carCheck(k * 3.1 + 1.7).forEach((r) => out.push(r.errDeg));
    return out;
  });
  out.car = { checks: errs.length, avgErrDeg: +(errs.reduce((a, b) => a + b, 0) / errs.length).toFixed(2), maxErrDeg: +Math.max(...errs).toFixed(2) };
  await cp.close();

  await browser.close();
  console.log(JSON.stringify(out, null, 1));
})();
