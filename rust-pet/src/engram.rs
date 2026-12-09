//! n-gram 표(Engram 방식) — 계산 없이 찾기만 하는 기억.
//!
//! 어절마다 열쇠 6개 × 해시 머리 2개 = 12칸을 큰 표에서 꺼내 더한다.
//! 곱셈 없이 "찾아서 더하기"뿐이라, 표가 커져도 추론 시간은 거의 늘지 않는다.
//! 해시 머리를 둘 쓰는 까닭: 한 머리에서 다른 말과 칸이 겹쳐도 다른 머리에서는
//! 거의 겹치지 않아 뜻이 뭉개지지 않는다.
//!
//! **본 적 있는 열쇠만 꺼낸다.** 표의 칸은 여러 말이 나눠 쓰므로(해시 충돌), 처음 보는 말을
//! 그냥 찾으면 같은 칸을 쓰는 *다른 말의 뜻*이 딸려 나온다. 그래서 학습·가르침 때 본 열쇠를
//! 작은 비트 필터(16KB)에 적어 두고, 필터에 없는 열쇠는 "기억 없음"(0)으로 둔다.
//!
//! 저장할 때는 줄마다 f32 눈금 하나 + i8 16개로 줄인다(f32 대비 약 1/4 크기).

use crate::rng::Rng;
use crate::tokens::{Token, KEYS_PER_TOKEN};

/// 표의 줄 수(2의 거듭제곱)
pub const ROWS: usize = 16_384;
/// 한 줄(뜻 벡터)의 길이
pub const EDIM: usize = 16;
/// 해시 머리 수
pub const HEADS: usize = 2;
/// 어절 하나가 꺼내는 칸 수
pub const SLOTS: usize = KEYS_PER_TOKEN * HEADS;
/// 학습 중 일부러 지운 열쇠(처음 보는 말 흉내) — 절대 "본 적 있음"이 되지 않는다.
pub const DROPPED: u64 = u64::MAX;
/// "본 적 있는 열쇠" 필터 비트 수(2^17 = 16KB)
pub const SEEN_BITS: usize = 1 << 17;
const MIX: [u64; HEADS] = [0x9E37_79B9_7F4A_7C15, 0xD6E8_FEB8_6659_FD93];

#[derive(Clone)]
pub struct Engram {
    /// [ROWS][EDIM]
    pub table: Vec<f32>,
    /// 본 적 있는 열쇠 비트 필터 [SEEN_BITS / 64]
    pub seen: Vec<u64>,
}

#[inline]
fn seen_bits(key: u64) -> [usize; 2] {
    let a = key.wrapping_mul(0xA24B_AED4_963E_E407);
    let b = key.wrapping_mul(0x9FB2_1C65_1E98_DF25).rotate_left(29);
    [(a >> 47) as usize & (SEEN_BITS - 1), (b >> 47) as usize & (SEEN_BITS - 1)]
}

/// 열쇠 하나 → 머리별 줄 번호
#[inline]
fn row_of(key: u64, head: usize) -> usize {
    let h = (key ^ MIX[head]).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((h >> 40) as usize) & (ROWS - 1)
}

/// 어절이 꺼내는 줄 번호 12개
pub fn rows(tok: &Token) -> [usize; SLOTS] {
    let mut r = [0usize; SLOTS];
    for (k, key) in tok.keys.iter().enumerate() {
        for h in 0..HEADS {
            r[k * HEADS + h] = row_of(*key, h);
        }
    }
    r
}

const SCALE: f32 = 0.288_675_13; // 1/sqrt(12)

impl Engram {
    pub fn zeros() -> Self {
        Engram { table: vec![0.0; ROWS * EDIM], seen: vec![0; SEEN_BITS / 64] }
    }

    pub fn knows(&self, key: u64) -> bool {
        key != DROPPED && seen_bits(key).iter().all(|b| self.seen[b / 64] >> (b % 64) & 1 == 1)
    }

    /// 이 어절의 열쇠들을 "본 적 있음"으로 적는다.
    pub fn mark(&mut self, tok: &Token) {
        for key in tok.keys.iter().copied().filter(|k| *k != DROPPED) {
            for b in seen_bits(key) {
                self.seen[b / 64] |= 1 << (b % 64);
            }
        }
    }

    /// 아는 열쇠의 줄 번호만
    pub fn known_rows(&self, tok: &Token) -> Vec<usize> {
        let mut v = Vec::with_capacity(SLOTS);
        for key in tok.keys {
            if self.knows(key) {
                for h in 0..HEADS {
                    v.push(row_of(key, h));
                }
            }
        }
        v
    }

    /// 어절 열쇠 중 아는 것의 비율(0~1)
    pub fn familiarity(&self, tok: &Token) -> f32 {
        tok.keys.iter().filter(|k| self.knows(**k)).count() as f32 / tok.keys.len() as f32
    }

    pub fn seeded(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut table = vec![0.0f32; ROWS * EDIM];
        for v in &mut table {
            *v = rng.range(-0.05, 0.05);
        }
        Engram { table, seen: vec![0; SEEN_BITS / 64] }
    }

    pub fn param_count(&self) -> usize {
        self.table.len()
    }

    /// 어절 하나의 뜻 벡터 = 꺼낸 12칸의 합 / √12
    pub fn lookup(&self, tok: &Token) -> [f32; EDIM] {
        let mut e = [0.0f32; EDIM];
        for r in self.known_rows(tok) {
            let row = &self.table[r * EDIM..(r + 1) * EDIM];
            for (a, b) in e.iter_mut().zip(row) {
                *a += b;
            }
        }
        for a in e.iter_mut() {
            *a *= SCALE;
        }
        e
    }

    /// 뜻 벡터의 경사를 꺼낸 칸들에 되돌려 준다(그 칸들만 바뀐다).
    pub fn update(&mut self, tok: &Token, de: &[f32; EDIM], lr: f32) {
        for r in self.known_rows(tok) {
            let row = &mut self.table[r * EDIM..(r + 1) * EDIM];
            for (w, g) in row.iter_mut().zip(de) {
                *w -= lr * (g * SCALE + 1e-5 * *w);
            }
        }
    }

    /// 줄마다 눈금 1개 + i8 16개로 줄인 바이트
    pub fn quantize(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(ROWS * (4 + EDIM) + SEEN_BITS / 8);
        for r in 0..ROWS {
            let row = &self.table[r * EDIM..(r + 1) * EDIM];
            let max = row.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            let scale = if max > 0.0 { max / 127.0 } else { 0.0 };
            out.extend_from_slice(&scale.to_le_bytes());
            for v in row {
                let q = if scale > 0.0 { (v / scale).round().clamp(-127.0, 127.0) } else { 0.0 };
                out.push(q as i8 as u8);
            }
        }
        for w in &self.seen {
            out.extend_from_slice(&w.to_le_bytes());
        }
        out
    }

    pub fn dequantize(bytes: &[u8]) -> Option<Self> {
        let table_len = ROWS * (4 + EDIM);
        if bytes.len() != table_len + SEEN_BITS / 8 {
            return None;
        }
        let mut table = vec![0.0f32; ROWS * EDIM];
        for r in 0..ROWS {
            let at = r * (4 + EDIM);
            let scale = f32::from_le_bytes(bytes[at..at + 4].try_into().ok()?);
            if !scale.is_finite() {
                return None;
            }
            for k in 0..EDIM {
                table[r * EDIM + k] = (bytes[at + 4 + k] as i8) as f32 * scale;
            }
        }
        let seen = bytes[table_len..].chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect();
        Some(Engram { table, seen })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::tokenize;

    #[test]
    fn unseen_words_bring_back_nothing() {
        let mut g = Engram::seeded(9);
        let t = tokenize("처음보는말");
        assert_eq!(g.lookup(&t[0]), [0.0; EDIM], "모르는 열쇠는 0");
        g.mark(&t[0]);
        assert_ne!(g.lookup(&t[0]), [0.0; EDIM]);
        assert_eq!(g.familiarity(&t[0]), 1.0);
    }

    #[test]
    fn lookup_is_deterministic_and_local() {
        let mut g = Engram::seeded(1);
        let a = tokenize("오늘 좋아");
        let b = tokenize("어제 좋아");
        for t in a.iter().chain(&b) {
            g.mark(t);
        }
        assert_eq!(g.lookup(&a[0]), g.lookup(&a[0]));
        assert_ne!(g.lookup(&a[1]), g.lookup(&b[1]), "2-gram 열쇠가 달라 뜻도 조금 달라야 한다");
    }

    #[test]
    fn update_moves_only_touched_rows() {
        let mut g = Engram::seeded(2);
        let before = g.table.clone();
        let t = tokenize("힘내자");
        g.mark(&t[0]);
        g.update(&t[0], &[1.0; EDIM], 0.1);
        let changed = g.table.iter().zip(&before).filter(|(a, b)| a != b).count();
        assert!(changed > 0 && changed <= SLOTS * EDIM, "{changed}");
    }

    #[test]
    fn quantization_round_trip_is_close() {
        let mut g = Engram::seeded(3);
        g.mark(&tokenize("고마워")[0]);
        let back = Engram::dequantize(&g.quantize()).unwrap();
        assert_eq!(back.seen, g.seen);
        let err = g.table.iter().zip(&back.table).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        assert!(err < 0.05 / 127.0 + 1e-6, "{err}");
    }
}
