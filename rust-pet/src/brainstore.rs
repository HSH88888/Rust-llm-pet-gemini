//! 저장 형식 — 외부 크레이트 없이 직접 쓰는 작은 바이너리.
//!
//! ```text
//! "RLLMBRN1" | 판 u32 | 구성 u8 | f32 배열 14개(길이 u32 + 값) | n-gram 표(i8 양자화)
//!            | 로봇 성격 기울기 | 가르친 문장 목록 | 친밀도 행렬(판 2부터)
//! ```
//!
//! 판 1 파일(친밀도 행렬이 없던 것)도 그대로 연다 — 없는 행렬은 0(서로 모르는 사이)으로 읽는다.

use crate::engram::Engram;
use crate::model::{Config, Model, EXPERTS};

pub const MAGIC: &[u8; 8] = b"RLLMBRN1";
/// 지금 쓰는 판. 2 = 친밀도 행렬(`Classroom.affinity`)을 함께 저장.
pub const VERSION: u32 = 2;
/// 읽을 수 있는 가장 오래된 판.
pub const VERSION_MIN: u32 = 1;

/// 가르친 문장 하나: 누구에게(None = 모두), 무슨 상태로
#[derive(Clone, Debug, PartialEq)]
pub struct Taught {
    pub text: String,
    pub state: u16,
    pub robot: Option<u8>,
}

pub struct Saved {
    pub model: Model,
    pub learned: Vec<[f32; EXPERTS]>,
    pub taught: Vec<Taught>,
    /// 로봇 간 친밀도 행렬[i][j] — 판 1 에는 없다(빈 벡터).
    pub affinity: Vec<Vec<f32>>,
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_f32s(out: &mut Vec<u8>, v: &[f32]) {
    put_u32(out, v.len() as u32);
    for x in v {
        out.extend_from_slice(&x.to_le_bytes());
    }
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.at.checked_add(n)? > self.b.len() {
            return None;
        }
        let s = &self.b[self.at..self.at + n];
        self.at += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn f32s(&mut self, want: usize) -> Option<Vec<f32>> {
        let n = self.u32()? as usize;
        if n != want {
            return None;
        }
        self.read_f32s(n)
    }
    fn read_f32s(&mut self, n: usize) -> Option<Vec<f32>> {
        let raw = self.take(n.checked_mul(4)?)?;
        let v: Vec<f32> = raw.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        if v.iter().all(|x| x.is_finite()) {
            Some(v)
        } else {
            None
        }
    }
    /// 정사각 행렬(행마다 길이 u32 + 값). 모든 행의 길이가 n 과 같아야 한다.
    fn square(&mut self, n: usize) -> Option<Vec<Vec<f32>>> {
        let mut rows = Vec::with_capacity(n);
        for _ in 0..n {
            if self.u32()? as usize != n {
                return None;
            }
            rows.push(self.read_f32s(n)?);
        }
        Some(rows)
    }
}

pub fn encode(s: &Saved) -> Vec<u8> {
    let m = &s.model;
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    put_u32(&mut out, VERSION);
    out.push(m.cfg.bits());
    for v in [&m.w1, &m.b1, &m.w2, &m.b2, &m.u, &m.wc, &m.idx_a, &m.idx_pos, &m.att_k, &m.att_q, &m.att_pos, &m.wr] {
        put_f32s(&mut out, v);
    }
    if m.cfg.moe {
        put_f32s(&mut out, &m.ev);
        put_f32s(&mut out, &m.ec);
    }
    if m.cfg.engram {
        let q = m.engram.quantize();
        put_u32(&mut out, q.len() as u32);
        out.extend_from_slice(&q);
    }
    put_u32(&mut out, s.learned.len() as u32);
    for l in &s.learned {
        for x in l {
            out.extend_from_slice(&x.to_le_bytes());
        }
    }
    put_u32(&mut out, s.taught.len() as u32);
    for t in &s.taught {
        out.push(t.robot.unwrap_or(255));
        out.extend_from_slice(&t.state.to_le_bytes());
        put_u32(&mut out, t.text.len() as u32);
        out.extend_from_slice(t.text.as_bytes());
    }
    // 판 2: 친밀도 행렬(행 수 u32 + 행마다 길이 u32 + 값)
    put_u32(&mut out, s.affinity.len() as u32);
    for row in &s.affinity {
        put_f32s(&mut out, row);
    }
    out
}

pub fn decode(bytes: &[u8]) -> Option<Saved> {
    let mut r = Reader { b: bytes, at: 0 };
    if r.take(8)? != MAGIC {
        return None;
    }
    let version = r.u32()?;
    if !(VERSION_MIN..=VERSION).contains(&version) {
        return None;
    }
    let cfg = Config::from_bits(r.u8()?);
    let mut m = Model::seeded(Config::BASE, 0);
    m.cfg = cfg;
    m.w1 = r.f32s(m.w1.len())?;
    m.b1 = r.f32s(m.b1.len())?;
    m.w2 = r.f32s(m.w2.len())?;
    m.b2 = r.f32s(m.b2.len())?;
    m.u = r.f32s(m.u.len())?;
    m.wc = r.f32s(m.wc.len())?;
    m.idx_a = r.f32s(m.idx_a.len())?;
    m.idx_pos = r.f32s(m.idx_pos.len())?;
    m.att_k = r.f32s(m.att_k.len())?;
    m.att_q = r.f32s(m.att_q.len())?;
    m.att_pos = r.f32s(m.att_pos.len())?;
    m.wr = r.f32s(m.wr.len())?;
    if cfg.moe {
        m.ev = r.f32s(m.ev.len())?;
        m.ec = r.f32s(m.ec.len())?;
    }
    if cfg.engram {
        let n = r.u32()? as usize;
        m.engram = Engram::dequantize(r.take(n)?)?;
    }
    let np = r.u32()? as usize;
    if np > 256 {
        return None;
    }
    let mut learned = Vec::with_capacity(np);
    for _ in 0..np {
        let mut l = [0.0f32; EXPERTS];
        for x in l.iter_mut() {
            *x = f32::from_le_bytes(r.take(4)?.try_into().ok()?);
        }
        learned.push(l);
    }
    let nt = r.u32()? as usize;
    if nt > 10_000 {
        return None;
    }
    let mut taught = Vec::with_capacity(nt);
    for _ in 0..nt {
        let robot = r.u8()?;
        let state = r.u16()?;
        let len = r.u32()? as usize;
        let text = String::from_utf8(r.take(len)?.to_vec()).ok()?;
        taught.push(Taught { text, state, robot: if robot == 255 { None } else { Some(robot) } });
    }
    let affinity = if version >= 2 {
        let n = r.u32()? as usize;
        if n > 256 {
            return None;
        }
        r.square(n)?
    } else {
        Vec::new()
    };
    Some(Saved { model: m, learned, taught, affinity })
}

/// 쓰다 꺼져도 파일이 깨지지 않게: 임시 파일에 쓰고 이름을 바꾼다.
pub fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encoder::encode as ear;
    use crate::tokens::tokenize;

    #[test]
    fn round_trip_keeps_predictions() {
        let m = Model::seeded(Config::FULL, 7);
        let mut aff = vec![vec![0.0f32; 4]; 4];
        aff[1][2] = 3.5;
        aff[2][1] = 3.5;
        let s = Saved {
            model: m.clone(),
            learned: vec![[0.5; EXPERTS]; 3],
            taught: vec![Taught { text: "안녕".into(), state: 3, robot: Some(2) }, Taught { text: "잘 자".into(), state: 52, robot: None }],
            affinity: aff,
        };
        let back = decode(&encode(&s)).expect("다시 읽기");
        assert_eq!(back.model.cfg, Config::FULL);
        assert_eq!(back.taught, s.taught);
        assert_eq!(back.learned.len(), 3);
        assert_eq!(back.affinity.len(), 4);
        assert_eq!(back.affinity[1][2], 3.5);
        let text = "오늘 정말 즐거웠어";
        let pb = [0.0; EXPERTS];
        let a = m.probs(&ear(text), &tokenize(text), Some(&pb));
        let b = back.model.probs(&ear(text), &tokenize(text), Some(&pb));
        let diff = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max);
        assert!(diff < 0.01, "양자화 뒤 확률 차이 {diff}");
    }

    #[test]
    fn base_round_trip_and_garbage() {
        let s = Saved { model: Model::seeded(Config::BASE, 1), learned: vec![], taught: vec![], affinity: vec![] };
        assert!(decode(&encode(&s)).is_some());
        assert!(decode(b"nope").is_none());
        let mut bad = encode(&s);
        bad.truncate(bad.len() / 2);
        assert!(decode(&bad).is_none());
    }

    /// 판 1(친밀도 행렬 없음) 파일도 안전하게 열려야 한다. 판 1 은 이 파일의 친밀도 부분만 없다.
    #[test]
    fn version_1_file_still_opens() {
        let s = Saved {
            model: Model::seeded(Config::FULL, 3),
            learned: vec![[0.25; EXPERTS]; 2],
            taught: vec![Taught { text: "잘 자".into(), state: 52, robot: None }],
            affinity: vec![vec![1.0f32; 16]; 16],
        };
        let mut bytes = encode(&s);
        // 판 2 의 친밀도 부분 = 행 수 u32 + 16행 × (길이 u32 + 16값 × 4바이트)
        let aff_len = 4 + 16 * (4 + 16 * 4);
        bytes.truncate(bytes.len() - aff_len);
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes()); // 판 번호를 1 로
        let back = decode(&bytes).expect("판 1 파일을 읽어야 한다");
        assert_eq!(back.model.cfg, Config::FULL);
        assert_eq!(back.learned.len(), 2);
        assert_eq!(back.taught.len(), 1);
        assert!(back.affinity.is_empty(), "판 1 엔 친밀도가 없다");
    }

    #[test]
    fn broken_affinity_is_rejected() {
        let s = Saved { model: Model::seeded(Config::BASE, 2), learned: vec![], taught: vec![], affinity: vec![vec![0.0; 3], vec![0.0; 3]] };
        let mut bytes = encode(&s);
        // 마지막 행의 첫 값을 NaN 으로
        let at = bytes.len() - 3 * 4;
        bytes[at..at + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(decode(&bytes).is_none());
    }
}
