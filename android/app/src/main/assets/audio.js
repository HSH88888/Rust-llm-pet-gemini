/*!
 * 러스트 펫 효과음 — v4.2.1
 *
 *  · **외부 음원 파일 0개.** MP3/WAV 를 넣지 않고 WebAudio 의 오실레이터·노이즈·MIDI 음계만으로
 *    소리를 만든다(앱 용량 그대로).
 *  · 거리 감쇠 — 카메라와 소리 발생원(레이싱 카트·범퍼카·롤러코스터·유람선·바이킹·가까운 로봇)의
 *    거리를 매 프레임 재서, 가까이 확대할수록 그 소리가 커지고 멀어지면 자연스럽게 잦아든다.
 *  · 모바일 WebView 정책 — AudioContext 는 **첫 사용자 터치**에서 만든다(resume). 그 전에는
 *    아무 것도 만들지 않아 "AudioContext was not allowed to start" 경고도 남지 않는다.
 *  · 화면이 꺼지거나 앱이 뒤로 가면(pause) `suspend()`, 돌아오면 `wake()` 로 이어서 낸다.
 *
 *  쓰는 법(pet3d.js):
 *      var AUDIO = new PetAudio();
 *      canvas.addEventListener('pointerdown', function () { AUDIO.unlock(); });
 *      // 매 프레임
 *      AUDIO.tick(dt, camera.position, [
 *        { id: 'kart0', kind: 'kart', x: , y: , z: , speed: 0..1 },
 *        { id: 'bumper', kind: 'bumper', x: , z: , speed: 0..1 },
 *        { id: 'coaster', kind: 'coaster', x: , y: , z: , speed: 0..1 },
 *        { id: 'cruise', kind: 'cruise', x: , z: , moving: 0|1 },
 *        { id: 'viking', kind: 'viking', x: , z: , swing: 0..1 }
 *      ], { x: , z: });
 *      AUDIO.hit(x, y, z, 0.8);        // 범퍼카 충돌 '탁'
 *      AUDIO.bell(x, y, z);            // 로봇 감정 '띠링'
 *      AUDIO.fanfare(x, y, z);         // 시상식 '팡파르'
 *
 *  검사용(앱 동작에는 안 쓴다):
 *      PetAudio.spatialGain(거리)      — 거리 감쇠 값(순수 함수)
 *      AUDIO.debugPlan(cam, sources)   — 각 소리의 거리·감쇠·좌우를 돌려준다
 */
(function () {
  'use strict';

  var R2D = 180 / Math.PI;

  /** 거리 감쇠 — 기준 16m 에서 1/4, 50m 에서 1/25, 170m 밖은 0(완전히 조용). */
  function spatialGain(d, ref, maxD) {
    if (!(d >= 0) || !isFinite(d)) return 0;
    ref = ref || 16;
    maxD = maxD || 170;
    if (d >= maxD) return 0;
    var g = ref / (ref + d);
    g = g * g;                                   // 1/d² 꼴 — 조금 더 급격히 멀어진다
    var fade = (maxD - d) / (maxD * 0.35);       // 끝자락에서 뚝 끊기지 않게
    if (fade > 1) fade = 1;
    return g * fade;
  }

  /** 좌우 위치 — 카메라 오른쪽 벡터에 소리가 놓인 방향을 투영한다(-1 왼쪽 … +1 오른쪽). */
  function panFor(cam, src, right) {
    var dx = (src.x || 0) - cam.x, dz = (src.z || 0) - cam.z;
    var len = Math.hypot(dx, dz) || 1;
    var ux = dx / len, uz = dz / len;
    if (!right || (!right.x && !right.z)) return 0;
    var rl = Math.hypot(right.x, right.z) || 1;
    var p = (ux * right.x + uz * right.z) / rl;
    return p < -1 ? -1 : (p > 1 ? 1 : p);
  }

  /** MIDI 음 번호 → Hz */
  function hz(note) { return 440 * Math.pow(2, (note - 69) / 12); }

  function PetAudio(opts) {
    opts = opts || {};
    this.ctx = opts.context || null;
    this.own = !opts.context;          // 우리가 만든 컨텍스트인가(검사용 컨텍스트는 남의 것)
    this.enabled = opts.enabled !== false;
    this.ready = false;
    this.suspended = false;
    this.voices = {};
    this.oneshots = 0;
    this.now = 0;
    this.nextHorn = 3.0;               // 유람선 뱃고동 — 처음엔 조금 일찍
    this.railAcc = 0;
    this.railPhase = 0;
    this.lastPlan = [];
    this.noiseBuf = null;
    this.master = null;
    this.comp = null;
    if (this.ctx) this._build();
  }

  // ---------------------------------------------------------------- 준비

  PetAudio.prototype._mk = function () {
    if (!this.ctx) {
      var C = window.AudioContext || window.webkitAudioContext;
      if (!C) return false;
      try { this.ctx = new C(); } catch (e) { return false; }
      this.own = true;
    }
    return true;
  };

  PetAudio.prototype._build = function () {
    var c = this.ctx;
    if (!c) return false;
    // 마스터 — 살짝 눌러 담아 여러 소리가 겹쳐도 찢어지지 않게.
    var comp = null;
    try {
      comp = c.createDynamicsCompressor ? c.createDynamicsCompressor() : null;
    } catch (e) { comp = null; }
    var master = c.createGain();
    master.gain.value = this.enabled ? 0.85 : 0;
    if (comp) { master.connect(comp); comp.connect(c.destination); }
    else master.connect(c.destination);
    this.master = master;
    this.comp = comp;

    // 노이즈 원판 — 쉭/바람/타격에 두루 쓴다(2초 루프).
    try {
      var len = Math.floor(c.sampleRate * 2);
      var buf = c.createBuffer(1, len, c.sampleRate);
      var d = buf.getChannelData(0);
      var s = 12345;
      for (var i = 0; i < len; i++) {
        s = (s * 1103515245 + 12345) & 0x7fffffff;
        d[i] = (s / 0x3fffffff) - 1;                 // -1 … +1
      }
      this.noiseBuf = buf;
    } catch (e) { this.noiseBuf = null; }

    this.ready = true;
    return true;
  };

  /** 첫 사용자 터치 — 여기서 AudioContext 를 만들고 잠금을 푼다. */
  PetAudio.prototype.unlock = function () {
    if (!this._mk()) return false;
    if (!this.ready && !this._build()) return false;
    this._resume();
    return true;
  };

  PetAudio.prototype._resume = function () {
    var c = this.ctx;
    if (!c) return;
    try {
      if (c.state === 'suspended' && c.resume) c.resume();
    } catch (e) {}
    this.suspended = false;
  };

  /** 소리 켜기/끄기 — 끄면 마스터를 0 으로 내리고 새 소리도 만들지 않는다. */
  PetAudio.prototype.setEnabled = function (on) {
    this.enabled = !!on;
    if (!this.ready) return this.enabled;
    var t = this.ctx.currentTime;
    try {
      this.master.gain.cancelScheduledValues(t);
      this.master.gain.setTargetAtTime(this.enabled ? 0.85 : 0, t, 0.05);
    } catch (e) {}
    if (!this.enabled) this._shutVoices();
    return this.enabled;
  };

  /** 화면 꺼짐·앱 뒤로 — 소리를 멈춘다(onPause). */
  PetAudio.prototype.suspend = function () {
    this.suspended = true;
    var c = this.ctx;
    if (!c) return;
    try { if (c.suspend) c.suspend(); } catch (e) {}
  };

  /** 다시 앞으로 — 이어서 낸다(onResume). */
  PetAudio.prototype.wake = function () {
    this.suspended = false;
    if (!this.ctx) return;
    this._resume();
  };

  // ---------------------------------------------------------------- 소리 만들기

  PetAudio.prototype._panner = function (pan) {
    var c = this.ctx;
    if (pan === 0 || !c.createStereoPanner) return null;   // 옛 WebView 대비
    var p = c.createStereoPanner();
    p.pan.value = pan;
    p.connect(this.master);
    return p;
  };

  /** 엔진 — 톱니 2겹(저음) + 낮은 컷오프. 범퍼카는 더 낮고 둔탁하게. */
  PetAudio.prototype._engine = function (kind) {
    var c = this.ctx;
    var out = c.createGain();
    out.gain.value = 0;
    var lp = c.createBiquadFilter();
    lp.type = 'lowpass';
    lp.Q.value = 0.9;
    var o1 = c.createOscillator();
    o1.type = 'sawtooth';
    var o2 = c.createOscillator();
    o2.type = kind === 'bumper' ? 'square' : 'triangle';
    var g2 = c.createGain();
    g2.gain.value = kind === 'bumper' ? 0.22 : 0.42;
    var f0 = kind === 'bumper' ? 46 : 62;
    lp.frequency.value = kind === 'bumper' ? 240 : 520;
    o1.frequency.value = f0;
    o2.frequency.value = f0 * 1.5;
    o1.connect(lp);
    o2.connect(g2);
    g2.connect(lp);
    lp.connect(out);
    out.connect(this.master);
    try { o1.start(); o2.start(); } catch (e) {}
    return { kind: 'engine', gain: out, o1: o1, o2: o2, lp: lp, f0: f0, pan: null };
  };

  /** 바람·레일 소리 — 노이즈를 대역 통과시켜 '쉬익' */
  PetAudio.prototype._wind = function (cut) {
    var c = this.ctx;
    var out = c.createGain();
    out.gain.value = 0;
    var bp = c.createBiquadFilter();
    bp.type = 'bandpass';
    bp.frequency.value = cut || 900;
    bp.Q.value = 0.7;
    var src = null;
    if (this.noiseBuf) {
      src = c.createBufferSource();
      src.buffer = this.noiseBuf;
      src.loop = true;
      src.connect(bp);
      bp.connect(out);
      out.connect(this.master);
      try { src.start(); } catch (e) {}
    }
    return { kind: 'wind', gain: out, bp: bp, src: src, pan: null };
  };

  /** 바이킹 — 낮은 '끼익' 과 바람을 겹친 소리(진자 속도에 따라 세진다). */
  PetAudio.prototype._swing = function () {
    var c = this.ctx;
    var out = c.createGain();
    out.gain.value = 0;
    var lp = c.createBiquadFilter();
    lp.type = 'lowpass';
    lp.frequency.value = 420;
    var o = c.createOscillator();
    o.type = 'triangle';
    o.frequency.value = 78;
    o.connect(lp);
    lp.connect(out);
    out.connect(this.master);
    try { o.start(); } catch (e) {}
    return { kind: 'swing', gain: out, o: o, lp: lp, pan: null };
  };

  PetAudio.prototype._voice = function (key, kind, cut) {
    if (this.voices[key]) return this.voices[key];
    if (kind === 'kart' || kind === 'bumper') this.voices[key] = this._engine(kind);
    else if (kind === 'coaster') this.voices[key] = this._wind(1100);
    else if (kind === 'cruise') this.voices[key] = this._wind(320);
    else if (kind === 'viking') this.voices[key] = this._swing();
    else this.voices[key] = this._wind(cut || 900);
    this.voices[key].kind = kind;
    return this.voices[key];
  };

  /** 멀어진 소리는 끈다(오실레이터는 살려 두고 게인만 0 — 다시 켜도 끊김이 없다). */
  PetAudio.prototype._shutVoices = function () {
    var t = this.ctx ? this.ctx.currentTime : 0;
    for (var k in this.voices) {
      if (!this.voices.hasOwnProperty(k)) continue;
      var v = this.voices[k];
      try { v.gain.gain.setTargetAtTime(0, t, 0.05); } catch (e) {}
    }
  };

  /** 한 번짜리 소리 — 연결부(팬)까지 붙여 준다. 6초 뒤 연결을 끊어 노드가 쌓이지 않게. */
  PetAudio.prototype._once = function (pan, build) {
    if (!this.ready || !this.enabled) return null;
    var c = this.ctx;
    var p = this._panner(pan);
    var dest = p || this.master;
    var g = c.createGain();
    g.connect(dest);
    this.oneshots++;
    try { build(g); } catch (e) {}
    // 24시간 켜 두는 앱이다 — 끝난 소리의 노드를 붙들고 있지 않는다.
    var self = this;
    setTimeout(function () {
      try { g.disconnect(); } catch (e) {}
      if (p) { try { p.disconnect(); } catch (e) {} }
      if (self && self.oneshots > 0) self.oneshots--;
    }, 6000);
    return g;
  };

  /** 범퍼카 충돌 — 짧은 금속 '탁' + 고무 '퍽' */
  PetAudio.prototype.hit = function (x, y, z, force) {
    if (!this.ready || !this.enabled || this.suspended) return;
    var cam = this.cam || { x: 0, y: 0, z: 0 };
    var d = Math.hypot((x || 0) - cam.x, (z || 0) - cam.z);
    var gain = spatialGain(d, 14, 120) * (force === undefined ? 0.9 : force);
    if (gain < 0.004) return;
    var pan = panFor(cam, { x: x, z: z }, this.right);
    var c = this.ctx, t = c.currentTime;
    this._once(pan, function (out) {
      out.gain.setValueAtTime(0, t);
      out.gain.linearRampToValueAtTime(0.5 * gain, t + 0.008);
      out.gain.exponentialRampToValueAtTime(0.0008, t + 0.16);
      if (this.noiseBuf) {
        var n = c.createBufferSource();
        n.buffer = this.noiseBuf;
        var bp = c.createBiquadFilter();
        bp.type = 'bandpass';
        bp.frequency.value = 1400;
        bp.Q.value = 1.1;
        n.connect(bp); bp.connect(out);
        n.start(t); n.stop(t + 0.2);
      }
      var o = c.createOscillator();
      o.type = 'square';
      o.frequency.setValueAtTime(220, t);
      o.frequency.exponentialRampToValueAtTime(90, t + 0.12);
      var og = c.createGain();
      og.gain.setValueAtTime(0.28, t);
      og.gain.exponentialRampToValueAtTime(0.001, t + 0.14);
      o.connect(og); og.connect(out);
      o.start(t); o.stop(t + 0.16);
    }.bind(this));
    return gain;
  };

  /** 로봇 감정 — 짧은 MIDI 음계 '띠링' (E6·G6·C7) */
  PetAudio.prototype.bell = function (x, y, z, root) {
    if (!this.ready || !this.enabled || this.suspended) return;
    var cam = this.cam || { x: 0, y: 0, z: 0 };
    var d = Math.hypot((x || 0) - cam.x, (z || 0) - cam.z);
    var gain = spatialGain(d, 12, 110) * 0.3;
    if (gain < 0.004) return;
    var pan = panFor(cam, { x: x, z: z }, this.right);
    var c = this.ctx, t = c.currentTime;
    var notes = root === 'low' ? [72, 76, 79] : [88, 91, 96];
    this._once(pan, function (out) {
      out.gain.value = gain;
      for (var i = 0; i < notes.length; i++) {
        var o = c.createOscillator();
        o.type = 'sine';
        o.frequency.value = hz(notes[i]);
        var g = c.createGain();
        var t0 = t + i * 0.09;
        g.gain.setValueAtTime(0, t0);
        g.gain.linearRampToValueAtTime(0.5, t0 + 0.012);
        g.gain.exponentialRampToValueAtTime(0.0008, t0 + 0.5);
        o.connect(g); g.connect(out);
        o.start(t0); o.stop(t0 + 0.55);
      }
    }.bind(this));
    return gain;
  };

  /** 시상식 — 팡파르(C5 E5 G5 C6, 두 마디) */
  PetAudio.prototype.fanfare = function (x, y, z) {
    if (!this.ready || !this.enabled || this.suspended) return;
    var cam = this.cam || { x: 0, y: 0, z: 0 };
    var d = Math.hypot((x || 0) - cam.x, (z || 0) - cam.z);
    var gain = spatialGain(d, 20, 200) * 0.55;
    if (gain < 0.004) return;
    var pan = panFor(cam, { x: x, z: z }, this.right);
    var c = this.ctx, t = c.currentTime;
    var seq = [[72, 0.00, 0.16], [76, 0.16, 0.16], [79, 0.32, 0.16], [84, 0.48, 0.42],
      [79, 0.95, 0.14], [84, 1.09, 0.55]];
    this._once(pan, function (out) {
      out.gain.value = gain;
      for (var i = 0; i < seq.length; i++) {
        var n = seq[i];
        var t0 = t + n[1], dur = n[2];
        var o = c.createOscillator();
        o.type = 'triangle';
        o.frequency.value = hz(n[0]);
        var o2 = c.createOscillator();
        o2.type = 'sine';
        o2.frequency.value = hz(n[0] + 12);
        var g = c.createGain();
        g.gain.setValueAtTime(0, t0);
        g.gain.linearRampToValueAtTime(0.42, t0 + 0.02);
        g.gain.exponentialRampToValueAtTime(0.0008, t0 + dur + 0.25);
        var g2 = c.createGain();
        g2.gain.value = 0.3;
        o.connect(g); o2.connect(g2); g2.connect(g); g.connect(out);
        o.start(t0); o.stop(t0 + dur + 0.3);
        o2.start(t0); o2.stop(t0 + dur + 0.3);
      }
    }.bind(this));
    return gain;
  };

  /** 유람선 뱃고동 — 낮은 세 음 화음(110·138.6·164.8Hz). */
  PetAudio.prototype.horn = function (x, z, gain) {
    if (!this.ready || !this.enabled || this.suspended) return;
    var c = this.ctx, t = c.currentTime;
    var pan = panFor(this.cam || { x: 0, z: 0 }, { x: x, z: z }, this.right);
    var notes = [45, 49, 52];
    this._once(pan, function (out) {
      out.gain.value = Math.min(1, gain);
      for (var i = 0; i < notes.length; i++) {
        var o = c.createOscillator();
        o.type = 'sine';
        o.frequency.value = hz(notes[i]);
        var o2 = c.createOscillator();
        o2.type = 'triangle';
        o2.frequency.value = hz(notes[i]) * 2.002;
        var g = c.createGain();
        g.gain.setValueAtTime(0, t);
        g.gain.linearRampToValueAtTime(0.34, t + 0.55);
        g.gain.setValueAtTime(0.34, t + 2.0);
        g.gain.exponentialRampToValueAtTime(0.0008, t + 3.4);
        var g2 = c.createGain();
        g2.gain.value = 0.25;
        o.connect(g); o2.connect(g2); g2.connect(g); g.connect(out);
        o.start(t); o.stop(t + 3.5);
        o2.start(t); o2.stop(t + 3.5);
      }
    }.bind(this));
  };

  /** 레일 이음매 — 짧은 '따각' */
  PetAudio.prototype.rail = function (gain, pan) {
    if (!this.ready || !this.enabled || this.suspended || gain < 0.004) return;
    var c = this.ctx, t = c.currentTime;
    this._once(pan, function (out) {
      out.gain.value = gain * 0.5;
      var o = c.createOscillator();
      o.type = 'square';
      o.frequency.setValueAtTime(1500, t);
      o.frequency.exponentialRampToValueAtTime(700, t + 0.05);
      var g = c.createGain();
      g.gain.setValueAtTime(0.5, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.07);
      o.connect(g); g.connect(out);
      o.start(t); o.stop(t + 0.09);
    }.bind(this));
  };

  // ---------------------------------------------------------------- 매 프레임

  /**
   * 카메라 위치와 소리 발생원 목록으로 모든 소리의 크기·좌우를 다시 잡는다.
   * sources[i] = { id, kind: kart|bumper|coaster|cruise|viking, x, y, z, speed, moving, swing }
   * right      = 카메라 오른쪽 벡터 { x, z } (pan 계산용)
   */
  PetAudio.prototype.tick = function (dt, cam, sources, right) {
    this.cam = cam || this.cam || { x: 0, y: 0, z: 0 };
    this.right = right || this.right || { x: 1, z: 0 };
    if (!this.ready) return null;
    if (!this.enabled || this.suspended) { this.lastPlan = []; return this.lastPlan; }
    var c = this.ctx;
    var t = c.currentTime;
    var plan = [];
    var used = {};

    // 가까운 소리부터 — 엔진 소리는 최대 8개만(그 이상은 겹쳐도 들리지 않는다).
    var list = (sources || []).map(function (s) {
      var d = Math.hypot((s.x || 0) - this.cam.x, (s.z || 0) - this.cam.z);
      return { s: s, d: d };
    }.bind(this)).sort(function (a, b) { return a.d - b.d; });

    var engines = 0;
    for (var i = 0; i < list.length; i++) {
      var s = list[i].s, d = list[i].d;
      var kind = s.kind || 'wind';
      var isEngine = (kind === 'kart' || kind === 'bumper');
      if (isEngine && engines >= 8) continue;
      if (d > 190) continue;
      if (isEngine) engines++;
      var key = (s.id || kind) + ':' + kind;
      used[key] = 1;
      var v = this._voice(key, kind);
      var base = kind === 'kart' ? 0.34 : kind === 'bumper' ? 0.46 : kind === 'coaster' ? 0.42
        : kind === 'cruise' ? 0.30 : 0.22;
      var g = spatialGain(d, kind === 'coaster' || kind === 'cruise' ? 26 : 18,
        kind === 'coaster' || kind === 'cruise' ? 240 : 170) * base;
      var speed = s.speed === undefined ? 0.6 : s.speed;
      if (kind === 'kart') g *= 0.35 + 0.9 * speed;
      else if (kind === 'bumper') g *= 0.5 + 0.7 * speed;
      else if (kind === 'coaster') g *= 0.25 + 1.0 * speed;
      else if (kind === 'cruise') g *= 0.8 + 0.2 * (s.moving ? 1 : 0);
      else if (kind === 'viking') g *= 0.3 + 0.9 * (s.swing === undefined ? 0 : s.swing);
      if (g < 0.0025) g = 0;
      var pan = panFor(this.cam, s, this.right);

      try {
        var au = v.gain.gain;
        au.setTargetAtTime(g, t, 0.09);
        if (v.o1) {
          var f = v.f0 * (kind === 'bumper' ? 0.75 : 0.8) + v.f0 * 1.15 * speed;
          v.o1.frequency.setTargetAtTime(f, t, 0.12);
          v.o2.frequency.setTargetAtTime(f * 1.5, t, 0.12);
          v.lp.frequency.setTargetAtTime((kind === 'bumper' ? 200 : 430) + 520 * speed, t, 0.15);
        }
        if (v.bp && kind === 'coaster') v.bp.frequency.setTargetAtTime(700 + 900 * speed, t, 0.15);
        if (v.o) v.o.frequency.setTargetAtTime(70 + 26 * (s.swing || 0), t, 0.12);
        // 좌우 — 팬 노드가 있으면 연결을 옮긴다(없으면 그대로).
        if (v.panNode === undefined) {
          if (c.createStereoPanner) {
            v.panNode = c.createStereoPanner();
            try { v.gain.disconnect(); } catch (e) {}
            v.gain.connect(v.panNode);
            v.panNode.connect(this.master);
          } else {
            v.panNode = null;
          }
        }
        if (v.panNode) v.panNode.pan.setTargetAtTime(pan * 0.85, t, 0.1);
      } catch (e) {}

      plan.push({ id: s.id || kind, kind: kind, d: +d.toFixed(2), gain: +g.toFixed(4), pan: +pan.toFixed(2) });
    }

    // 안 쓰는 소리는 게인만 내린다.
    for (var k in this.voices) {
      if (!this.voices.hasOwnProperty(k) || used[k]) continue;
      try { this.voices[k].gain.gain.setTargetAtTime(0, t, 0.12); } catch (e) {}
    }

    // 롤러코스터 레일 리듬 — 속도에 맞춰 '따각'
    for (var j = 0; j < plan.length; j++) {
      if (plan[j].kind !== 'coaster') continue;
      var sp = plan[j].gain / 0.42;
      if (sp < 0.02) break;
      this.railPhase += dt * (1.6 + 7.0 * Math.min(1, sp));
      if (this.railPhase >= 1) {
        this.railPhase = 0;
        this.rail(plan[j].gain * 1.4, plan[j].pan);
      }
    }

    // 유람선 뱃고동 — 18초에 한 번, 가까이 있을 때만.
    for (var m = 0; m < plan.length; m++) {
      if (plan[m].kind !== 'cruise') continue;
      this.nextHorn -= dt;
      if (this.nextHorn <= 0) {
        this.nextHorn = 18 + Math.random() * 6;
        if (plan[m].gain > 0.012) {
          var src = null;
          for (var q = 0; q < sources.length; q++) if ((sources[q].kind || '') === 'cruise') src = sources[q];
          if (src) this.horn(src.x, src.z, Math.min(1, plan[m].gain * 3.2));
        }
      }
    }

    this.now += dt;
    this.lastPlan = plan;
    return plan;
  };

  /** 검사용 — 소리를 내지 않고 계획만 계산한다. */
  PetAudio.prototype.debugPlan = function (cam, sources, right) {
    var self = this;
    return (sources || []).map(function (s) {
      var d = Math.hypot((s.x || 0) - cam.x, (s.z || 0) - cam.z);
      return {
        id: s.id || s.kind, kind: s.kind, d: +d.toFixed(2),
        gain: +spatialGain(d, 18, 170).toFixed(4),
        pan: +panFor(cam, s, right || { x: 1, z: 0 }).toFixed(2)
      };
    });
  };

  PetAudio.prototype.state = function () {
    return {
      ready: this.ready, enabled: this.enabled, suspended: this.suspended,
      ctxState: this.ctx ? this.ctx.state : 'none',
      voices: Object.keys(this.voices).length, oneshots: this.oneshots,
      sources: this.lastPlan.length
    };
  };

  PetAudio.spatialGain = spatialGain;
  PetAudio.panFor = panFor;
  PetAudio.hz = hz;
  window.PetAudio = PetAudio;
})();
