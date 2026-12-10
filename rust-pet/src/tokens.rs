//! 어절 토큰과 n-gram 열쇠.
//!
//! 문장을 띄어쓰기 단위(어절)로 자르고, 어절마다 "표에서 꺼낼 열쇠" 6개를 만든다.
//!
//! * 어절 하나(1-gram) · **직전 2개 묶음**(2-gram) · **직전 3개 묶음**(3-gram)
//! * 앞 두 글자(어간 비슷한 것) · 끝 글자 · 끝 두 글자(어미 비슷한 것)
//!
//! 열쇠는 64비트 해시라 사전이 필요 없다. 처음 보는 어절도 어간·어미 열쇠는
//! 이미 본 말과 겹치므로, 표에 담긴 뜻을 일부 물려받는다.

use crate::encoder::normalize;

/// 어절 하나가 표에서 꺼내는 열쇠 수
pub const KEYS_PER_TOKEN: usize = 6;
/// 한 번에 읽는 최대 어절 수(그 뒤는 버린다)
pub const MAX_TOKENS: usize = 96;
/// "끝에서 몇 번째 어절" 위치 칸 수 — 한국어는 문장 끝(서술어)에 감정이 몰린다.
pub const POS_BUCKETS: usize = 8;

#[derive(Clone, Debug)]
pub struct Token {
    pub text: String,
    pub keys: [u64; KEYS_PER_TOKEN],
    /// 끝에서부터 센 위치(0 = 마지막 어절), POS_BUCKETS-1 에서 잘린다.
    pub pos: usize,
}

fn fnv(tag: u8, s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ (tag as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    // 마지막 섞기(낮은 비트가 고르게 퍼지게)
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^ (h >> 29)
}

fn clean(word: &str) -> String {
    word.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// 문장 → 어절 토큰 목록
pub fn tokenize(text: &str) -> Vec<Token> {
    let norm = normalize(text);
    let words: Vec<String> = norm
        .split_whitespace()
        .map(clean)
        .filter(|w| !w.is_empty())
        .take(MAX_TOKENS)
        .collect();
    let n = words.len();
    let mut out = Vec::with_capacity(n);
    for (i, w) in words.iter().enumerate() {
        let prev = if i >= 1 { words[i - 1].as_str() } else { "<s>" };
        let prev2 = if i >= 2 { words[i - 2].as_str() } else { "<s>" };
        let chars: Vec<char> = w.chars().collect();
        let len = chars.len();
        let stem_len = if len >= 3 { 2 } else { 1 };
        let stem: String = chars[..stem_len].iter().collect();
        let end1: String = chars[len - 1..].iter().collect();
        let end2: String = chars[len.saturating_sub(2)..].iter().collect();
        let keys = [
            fnv(1, w),
            fnv(2, &format!("{prev} {w}")),
            fnv(3, &format!("{prev2} {prev} {w}")),
            fnv(4, &stem),
            fnv(5, &end1),
            fnv(6, &end2),
        ];
        out.push(Token {
            text: w.clone(),
            keys,
            pos: (n - 1 - i).min(POS_BUCKETS - 1),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_into_eojeol() {
        let t = tokenize("포기하지 말고 힘내자!");
        let words: Vec<&str> = t.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(words, vec!["포기하지", "말고", "힘내자"]);
        assert_eq!(t[2].pos, 0);
        assert_eq!(t[0].pos, 2);
    }

    #[test]
    fn shared_stem_shares_a_key() {
        let a = tokenize("만나러");
        let b = tokenize("만나서");
        assert_eq!(a[0].keys[3], b[0].keys[3], "어간 열쇠가 같아야 한다");
        assert_ne!(a[0].keys[0], b[0].keys[0]);
    }

    #[test]
    fn bigram_depends_on_previous_word() {
        let a = tokenize("안 좋아");
        let b = tokenize("너무 좋아");
        assert_eq!(a[1].keys[0], b[1].keys[0]);
        assert_ne!(a[1].keys[1], b[1].keys[1]);
    }

    #[test]
    fn empty_and_punctuation_only() {
        assert!(tokenize("").is_empty());
        assert!(tokenize("!!! ...").is_empty());
    }
}
