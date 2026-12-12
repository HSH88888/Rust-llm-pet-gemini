// 검사용(앱에 안 들어간다) — 같은 조건에서 한 프레임 그리기 시간(ms)과 그리기 호출을 잰다.
//
//   node tools/perf-check.js <assets폴더> <seq.json> <scene.json> [가로x세로]
//
// SwiftShader(소프트웨어 렌더)라 절대값은 폰보다 느리지만, **같은 조건의 두 판을 비교**하면
// 30마리·그랑프리가 프레임 비용을 얼마나 늘렸는지 정확히 알 수 있다.

const fs = require('fs');
const path = require('path');
const puppeteer = require(process.env.PUPPETEER || '/workspace/scratch/threecheck/node_modules/puppeteer');

const SRC = process.argv[2];
const seqPath = process.argv[3];
const scenePath = process.argv[4];
const size = (process.argv[5] || '768x1664').split('x').map(Number);
const WWW = '/tmp/pet-perf-www';
const CHROME = process.env.CHROME || '/workspace/.cache/puppeteer/chrome/linux-131.0.6778.204/chrome-linux64/chrome';

const seq = JSON.parse(fs.readFileSync(seqPath, 'utf8'));
const scene = fs.readFileSync(scenePath, 'utf8');

fs.rmSync(WWW, { recursive: true, force: true });
fs.mkdirSync(WWW, { recursive: true });
for (const f of fs.readdirSync(SRC)) {
  if (f.endsWith('.js') || f.endsWith('.html') || f.endsWith('.txt')) fs.copyFileSync(path.join(SRC, f), path.join(WWW, f));
}

(async () => {
  const browser = await puppeteer.launch({
    executablePath: CHROME,
    headless: 'shell',
    args: ['--no-sandbox', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader',
      '--disable-dev-shm-usage', '--allow-file-access-from-files'],
  });
  const page = await browser.newPage();
  await page.setViewport({ width: size[0], height: size[1], deviceScaleFactor: 1 });
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e && e.message || e)));
  await page.evaluateOnNewDocument((sc) => { window.__CHEST__ = JSON.parse(sc).chest; }, scene);
  await page.goto('file://' + WWW + '/pet3d.html', { waitUntil: 'load' });
  await page.waitForFunction('!!window.PetApp', { timeout: 20000 });
  await new Promise((r) => setTimeout(r, 900));
  const frame = JSON.parse(JSON.stringify(seq.frames[seq.frames.length - 1]));
  const keep = Number(process.env.PETS || 0);
  if (keep > 0 && frame.pets) frame.pets = frame.pets.slice(0, keep);
  await page.evaluate((j) => window.PetApp.push(JSON.stringify(j)), frame);
  await page.evaluate(() => { window.__cam(-0.35, 0.60, 70, 22, 2); });
  await new Promise((r) => setTimeout(r, 700));
  const res = await page.evaluate(() => {
    const renderer = window.MV.renderer, scene = window.MV.scene, camera = window.MV.camera;
    for (let i = 0; i < 8; i++) renderer.render(scene, camera);
    const t0 = performance.now();
    const N = 30;
    for (let i = 0; i < N; i++) renderer.render(scene, camera);
    const ms = (performance.now() - t0) / N;
    const info = renderer.info.render;
    const pets = (window.__debug && window.__debug.rigs()) ? window.__debug.rigs().length : 0;
    const lod = window.__debug && window.__debug.lod ? window.__debug.lod() : null;
    return { ms: +ms.toFixed(2), calls: info.calls, tris: info.triangles, pets: pets, lod: lod };
  });
  console.log(JSON.stringify({ src: SRC, size: size.join('x'), errors, ...res }, null, 1));
  await browser.close();
})().catch((e) => { console.error('FAIL', e && e.stack || e); process.exit(1); });
