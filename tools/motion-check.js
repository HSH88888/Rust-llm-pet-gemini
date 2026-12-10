//! 움직임·조작·차 방향을 헤드리스 Chrome 으로 재는 검사 스크립트(앱에는 들어가지 않는다).
//!
//! 준비:
//!   cd rust-pet && cargo run --release --bin snap_seq -- 40 /tmp/seq.json /tmp/scene.json
//! 실행(node + puppeteer 필요):
//!   node tools/motion-check.js /tmp/seq.json /tmp/scene.json
//!
//! 재는 것:
//!   1) 로봇 15마리의 프레임 간 이동 — 걷는 구간의 peak/mean, 50mm 넘는 순간이동 프레임, 최대 이동
//!   2) **서킷 자동차 2대의 60fps 보간** — 프레임 간 이동량 peak/mean, 20mm 넘는 점프, 각도 변화
//!      (v3.4.0 은 표본을 floor 로 골라 0.15초마다 0.9m 씩 툭툭 튀었다 — 사용자 제보 "특히 차")
//!   3) 두 손가락 팬(1:1 픽셀) · 비틀기(라디안) · 핀치(배율)
//!   4) 서킷 위 차체(+x 정면)와 진행 방향의 각도 오차
//! 결과는 JSON 한 덩어리로 찍는다.

const fs = require('fs');
const puppeteer = require(process.env.PUPPETEER || '/workspace/scratch/threecheck/node_modules/puppeteer');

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
    executablePath: process.env.CHROME || '/workspace/.cache/puppeteer/chrome/linux-131.0.6778.204/chrome-linux64/chrome',
    headless: 'shell',
    args: ['--no-sandbox', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader',
      '--disable-dev-shm-usage', '--allow-file-access-from-files'],
  });
  const out = {};

  // ---- 1) 로봇 프레임 이동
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
    for (let r = 0; r < frames[k].length; r++) {
      const frameIdx = Math.floor(k / 30);
      const snap = seq.frames[frameIdx];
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
  out.frames = {
    walkFrames, peakOverMean: +(peakSum / Math.max(1, peakN)).toFixed(2),
    jumpsOver50mm: jump, maxJump: +maxJump.toFixed(3), carSamples: cars
  };

  // ---- 2) 서킷 자동차 60fps 보간
  //   1,200프레임(20초) 동안 차 두 대의 위치·각도를 한 프레임씩 잰다.
  const carFrames = await page.evaluate(() => {
    var out = [];
    for (var i = 0; i < 1200; i++) {
      window.__step(1000 / 60);
      out.push(window.__debug.parked());
    }
    return out;
  });
  const carStats = [];
  for (let c = 0; c < carFrames[0].length; c++) {
    let sum = 0, peak = 0, n = 0, jumps = 0, maxd = 0, ySum = 0, yPeak = 0, yJumps = 0;
    for (let i = 1; i < carFrames.length; i++) {
      const a = carFrames[i - 1][c], b = carFrames[i][c];
      const d = Math.hypot(b.x - a.x, b.z - a.z);
      // 각도는 최단 회전량
      let dy = b.ry - a.ry;
      while (dy > Math.PI) dy -= Math.PI * 2;
      while (dy < -Math.PI) dy += Math.PI * 2;
      sum += d; n++;
      if (d > peak) peak = d;
      if (d > maxd) maxd = d;
      if (d > 0.12) jumps++;           // 0.12m/프레임(7.2m/s) 넘게 뛰면 끊김
      ySum += Math.abs(dy);
      if (Math.abs(dy) > yPeak) yPeak = Math.abs(dy);
      if (Math.abs(dy) > 0.35) yJumps++; // 20도/프레임 넘게 돌면 끊김
    }
    const mean = sum / Math.max(1, n);
    carStats.push({
      car: c, frames: n,
      meanStep: +mean.toFixed(4), peakStep: +peak.toFixed(4),
      peakOverMean: +(peak / Math.max(1e-9, mean)).toFixed(3),
      jumps: jumps, maxStep: +maxd.toFixed(3),
      meanYaw: +(ySum / Math.max(1, n)).toFixed(4), peakYaw: +yPeak.toFixed(4), yawJumps: yJumps
    });
  }
  out.cars = carStats;
  await page.close();

  // ---- 3) 두 손가락
  const gp = await boot(browser, 900, 600, true);
  await gp.evaluate((j) => window.PetApp.push(j), JSON.stringify(seq.frames[0]));
  const cdp = await gp.target().createCDPSession();
  const touch = (type, pts) => cdp.send('Input.dispatchTouchEvent', {
    type, touchPoints: pts.map((p, i) => ({ x: p[0], y: p[1], id: i, radiusX: 4, radiusY: 4, force: 1 })),
  });
  async function pan(px, py) {
    await gp.evaluate(() => window.PetApp.home());
    await new Promise((r) => setTimeout(r, 300));
    const before = await gp.evaluate(() => window.__debug.project(22, 0, 2));
    await touch('touchStart', [[380, 300], [520, 360]]);
    for (let i = 1; i <= 6; i++) await touch('touchMove', [[380 + px / 6 * i, 300 + py / 6 * i], [520 + px / 6 * i, 360 + py / 6 * i]]);
    await touch('touchEnd', []);
    const after = await gp.evaluate(() => window.__debug.project(22, 0, 2));
    return { dx: +(after[0] - before[0]).toFixed(1), dy: +(after[1] - before[1]).toFixed(1) };
  }
  const gesture = { pan40: await pan(40, 30), pan120: await pan(120, 80) };
  await gp.evaluate(() => window.PetApp.home());
  await new Promise((r) => setTimeout(r, 300));
  const c0 = [450, 340], R = 90, rot = 0.45;
  const ring = (a) => [[c0[0] - Math.cos(a) * R, c0[1] - Math.sin(a) * R], [c0[0] + Math.cos(a) * R, c0[1] + Math.sin(a) * R]];
  const az0 = await gp.evaluate(() => window.__debug.cam().az);
  await touch('touchStart', ring(0));
  for (let i = 1; i <= 6; i++) await touch('touchMove', ring(rot / 6 * i));
  await touch('touchEnd', ring(rot));
  gesture.twist = { fingerRad: rot, azDelta: +((await gp.evaluate(() => window.__debug.cam().az)) - az0).toFixed(3) };
  await gp.evaluate(() => window.PetApp.home());
  await new Promise((r) => setTimeout(r, 300));
  const d0 = await gp.evaluate(() => window.__debug.cam().dist);
  await touch('touchStart', [[380, 300], [520, 300]]);
  for (let i = 1; i <= 6; i++) await touch('touchMove', [[380 - 10 * i, 300], [520 + 10 * i, 300]]);
  await touch('touchEnd', []);
  gesture.pinch = { fingerRatio: +(260 / 140).toFixed(3), distRatio: +(d0 / (await gp.evaluate(() => window.__debug.cam().dist))).toFixed(3) };

  // ---- 3b) 한 손가락 드래그 — v1.4.2(3e6b605) 의 회전식과 같은 방향·같은 크기인지
  //   v1.4.2 원본(pet3d.js onMove): 손가락 이동 누적이 12px 를 넘은 뒤부터
  //     yaw   -= dx * 0.008   (오른쪽으로 끌면 시계방향)
  //     pitch += dy * 0.006   (아래로 끌면 카메라가 올라간다) · 0.12~1.45
  //   좌우뿐 아니라 위아래도 이 식과 맞아야 한다(v4.0.0 은 dy 부호가 반대였다).
  async function drag1(dx, dy) {
    await gp.evaluate(() => window.__debug.setCam({ az: -0.35, el: 0.60, dist: 70, tx: 22, tz: 2 }));
    await new Promise((r) => setTimeout(r, 120));
    const b = await gp.evaluate(() => Object.assign(window.__debug.cam(), { pos: window.MV.camera.position.toArray() }));
    await touch('touchStart', [[206, 420]]);
    for (let i = 1; i <= 6; i++) await touch('touchMove', [[206 + dx / 6 * i, 420 + dy / 6 * i]]);
    await touch('touchEnd', []);
    await new Promise((r) => setTimeout(r, 120));
    const a = await gp.evaluate(() => Object.assign(window.__debug.cam(), { pos: window.MV.camera.position.toArray() }));
    // v1.4.2 식으로 기대값 — 6번의 움직임, 누적 12px 데드존
    let acc = 0, az = b.az, el = b.el;
    for (let i = 1; i <= 6; i++) {
      const sx = dx / 6, sy = dy / 6;
      acc += Math.abs(sx) + Math.abs(sy);
      if (acc > 12) { az -= sx * 0.008; el = Math.min(1.45, Math.max(0.12, el + sy * 0.006)); }
    }
    // v1.4.2 placeCamera 와 같은 궤도식으로 기대 카메라 자리
    const cp = Math.cos(el);
    const exp = [b.tx + Math.sin(az) * cp * b.dist, 0.6 + Math.sin(el) * b.dist, b.tz + Math.cos(az) * cp * b.dist];
    const posErr = Math.hypot(a.pos[0] - exp[0], a.pos[1] - exp[1], a.pos[2] - exp[2]);
    const dAz = +(a.az - b.az).toFixed(3), dEl = +(a.el - b.el).toFixed(3);
    return {
      dragPx: [dx, dy], dAz, dEl,
      v142: { dAz: +(az - b.az).toFixed(3), dEl: +(el - b.el).toFixed(3) },
      posErr: +posErr.toFixed(3),
      same: Math.abs(a.az - az) < 0.004 && Math.abs(a.el - el) < 0.004 && posErr < 0.05
    };
  }
  const oneFinger = {
    right: await drag1(60, 0), left: await drag1(-60, 0),
    down: await drag1(0, 60), up: await drag1(0, -60)
  };
  oneFinger.verdict = Object.keys(oneFinger).every((k) => k === 'verdict' || oneFinger[k].same) ? 'v1.4.2 와 같음' : '불일치';
  out.oneFinger = oneFinger;
  out.gesture = gesture;
  await gp.close();

  // ---- 4) 차 방향
  const cp = await boot(browser, 800, 500, false);
  await cp.evaluate((j) => window.PetApp.push(j), JSON.stringify(seq.frames[0]));
  const errs = await cp.evaluate(() => {
    var out = [];
    for (var k = 0; k < 16; k++) window.__debug.carCheck(k * 3.1 + 1.7).forEach((r) => out.push(r.errDeg));
    return out;
  });
  out.car = {
    checks: errs.length,
    avgErrDeg: +(errs.reduce((a, b) => a + b, 0) / errs.length).toFixed(2),
    maxErrDeg: +Math.max.apply(null, errs).toFixed(2)
  };
  await cp.close();

  await browser.close();
  console.log(JSON.stringify(out, null, 1));
})().catch((e) => { console.error('FAIL', e); process.exit(1); });
