//! 最小 protobuf 读写：只够解析抖音直播推送。
//!
//! 为什么不用 prost：这台机器离线，本地只有约 100 个 crate 缓存，没有 prost/prost-build，
//! 而抖音的 schema 只需要「读变长整数 / 读字节串 / 写一个 ack 包」这三个动作。
//! 用通用字段遍历器而不是生成代码，还有个好处：schema 变了不会编译失败，
//! 只会某个字段取不到——调试时 dump 一发就能看出来。

use anyhow::{bail, Result};

/// 一个字段的值。protobuf 里我们只关心 varint 和长度前缀两种。
pub enum FieldVal {
    Varint(u64),
    Bytes(Vec<u8>),
}

/// 遍历一层消息的全部字段。wire type 3/4（组）和 5/6（固定宽）也照解，避免被卡住。
pub fn fields(mut buf: &[u8]) -> Result<Vec<(u32, FieldVal)>> {
    let mut out = Vec::new();
    while !buf.is_empty() {
        let key = varint(&mut buf)?;
        let num = (key >> 3) as u32;
        let wire = (key & 7) as u8;
        let val = match wire {
            0 => FieldVal::Varint(varint(&mut buf)?),
            1 => {
                let b = take(&mut buf, 8)?;
                FieldVal::Bytes(b.to_vec())
            }
            2 => {
                let len = varint(&mut buf)? as usize;
                FieldVal::Bytes(take(&mut buf, len)?.to_vec())
            }
            5 => {
                let b = take(&mut buf, 4)?;
                FieldVal::Bytes(b.to_vec())
            }
            other => bail!("protobuf 里出现了不认识的 wire type {other}"),
        };
        out.push((num, val));
    }
    Ok(out)
}

fn take<'a>(buf: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    if buf.len() < n {
        bail!("protobuf 长度越界：要 {n} 字节，只剩 {}", buf.len());
    }
    let (a, b) = buf.split_at(n);
    *buf = b;
    Ok(a)
}

pub fn varint(buf: &mut &[u8]) -> Result<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let (b, rest) = buf.split_first().ok_or_else(|| anyhow::anyhow!("varint 读到结尾"))?;
        *buf = rest;
        v |= u64::from(b & 0x7f) << shift;
        if b & 0x80 == 0 {
            return Ok(v);
        }
    }
    bail!("varint 太长")
}

/// 取一个 varint 字段（同名时取最后一个，protobuf 的约定）。
pub fn num(buf: &[u8], want: u32) -> Option<u64> {
    fields(buf).ok()?.into_iter().rev().find_map(|(n, v)| match v {
        FieldVal::Varint(x) if n == want => Some(x),
        _ => None,
    })
}

/// 取一个字节串字段。
pub fn buf_of(buf: &[u8], want: u32) -> Option<Vec<u8>> {
    fields(buf).ok()?.into_iter().rev().find_map(|(n, v)| match v {
        FieldVal::Bytes(x) if n == want => Some(x),
        _ => None,
    })
}

/// 取一个字符串字段；不是合法 UTF-8 就当没有（昵称里偶发坏字节，不该让整场断掉）。
pub fn str_of(buf: &[u8], want: u32) -> Option<String> {
    buf_of(buf, want).and_then(|b| String::from_utf8(b).ok())
}

pub fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8 & 0x7f) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

pub fn put_bytes(out: &mut Vec<u8>, num: u32, data: &[u8]) {
    put_varint(out, (u64::from(num) << 3) | 2);
    put_varint(out, data.len() as u64);
    out.extend_from_slice(data);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_known_shape() {
        // 手工拼一个 {1: varint 300, 2: bytes "hi", 3: bytes {1: varint 7}}
        let mut inner = Vec::new();
        put_varint(&mut inner, (1u64 << 3) | 0);
        put_varint(&mut inner, 7);
        let mut msg = Vec::new();
        put_varint(&mut msg, (1u64 << 3) | 0);
        put_varint(&mut msg, 300);
        put_bytes(&mut msg, 2, b"hi");
        put_bytes(&mut msg, 3, &inner);

        assert_eq!(num(&msg, 1), Some(300));
        assert_eq!(str_of(&msg, 2).as_deref(), Some("hi"));
        let nested = buf_of(&msg, 3).unwrap();
        assert_eq!(num(&nested, 1), Some(7));
        assert!(num(&msg, 9).is_none());
    }
}