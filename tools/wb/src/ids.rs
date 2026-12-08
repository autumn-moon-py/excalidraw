//! 稳定且可复现的 id、随机数与分数索引工具。

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

static RNG_STATE: AtomicU64 = AtomicU64::new(0);

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn next_rand() -> u64 {
    let mut cur = RNG_STATE.load(Ordering::Relaxed);
    loop {
        let base = if cur == 0 {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0);
            nanos ^ ((std::process::id() as u64) << 32) ^ 0x9E37_79B9_7F4A_7C15
        } else {
            cur
        };
        let mut x = base;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        if RNG_STATE
            .compare_exchange(cur, x, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        {
            return x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        }
        cur = RNG_STATE.load(Ordering::Relaxed);
    }
}

/// Excalidraw 的 seed / versionNonce 都是 31 位整数
pub fn random_int31() -> u64 {
    next_rand() % 2_147_483_647 + 1
}

pub fn random_id(prefix: &str) -> String {
    let mut s = String::from(prefix);
    for _ in 0..12 {
        let idx = (next_rand() % DIGITS.len() as u64) as usize;
        s.push(DIGITS[idx] as char);
    }
    s
}

/// 与 fractional-indexing 完全兼容的递增索引：
/// a0..az, b00..bzz, c000..czzz ...
/// 纯整数形式没有小数部分，因此不会触发 "trailing zero" 校验。
pub fn seq_index(mut i: usize) -> String {
    let mut head = 0usize;
    let mut capacity = DIGITS.len();
    while i >= capacity && head < 25 {
        i -= capacity;
        head += 1;
        capacity = capacity.saturating_mul(DIGITS.len());
    }
    let mut buf = vec![b'0'; head + 1];
    for slot in (0..=head).rev() {
        buf[slot] = DIGITS[i % DIGITS.len()];
        i /= DIGITS.len();
    }
    let mut out = String::with_capacity(head + 2);
    out.push((b'a' + head as u8) as char);
    out.push_str(std::str::from_utf8(&buf).expect("digit buffer is ascii"));
    out
}

/// 把人类可读名称转成适合做 id 的稳定字符串：
/// 保留字母、数字、下划线与中文，空白和其它标点折叠为连字符。
pub fn slug(input: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in input.trim().chars() {
        if ch.is_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

/// 在已占用集合中申请一个唯一 id。
pub fn unique_id(
    base: Option<&str>,
    prefix: &str,
    used: &mut std::collections::HashSet<String>,
) -> String {
    let base = base.map(slug).unwrap_or_default();
    let mut candidate = if base.is_empty() {
        random_id(prefix)
    } else {
        base
    };
    if used.contains(&candidate) {
        let stem = candidate.clone();
        let mut n = 2;
        loop {
            candidate = format!("{}-{}", stem, n);
            if !used.contains(&candidate) {
                break;
            }
            n += 1;
        }
    }
    used.insert(candidate.clone());
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequential_indices_are_increasing() {
        let mut prev = String::new();
        for i in 0..5000 {
            let cur = seq_index(i);
            assert!(cur > prev, "{} should be > {}", cur, prev);
            prev = cur;
        }
    }

    #[test]
    fn unique_ids_get_suffix() {
        let mut used = std::collections::HashSet::new();
        assert_eq!(unique_id(Some("大厅"), "el", &mut used), "大厅");
        assert_eq!(unique_id(Some("大厅"), "el", &mut used), "大厅-2");
    }
}
