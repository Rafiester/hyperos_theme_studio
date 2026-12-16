use super::integrity_error;
use crate::error::AppResult;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde_json::{Deserializer, Value};
use std::ops::Range;

/// Validate that the two top-level fields describe the original MRC and
/// replace only their JSON value spans. Keep the source JSON spelling.
pub(super) fn replace_integrity(
    bytes: &[u8],
    old_size: usize,
    old_hash: &str,
    new_size: usize,
    new_hash: &str,
) -> AppResult<Vec<u8>> {
    let valid: Value = serde_json::from_slice(bytes).map_err(|_| integrity_error())?;
    if !valid.is_object() {
        return Err(integrity_error());
    }

    let mut cursor = 0;
    skip_space(bytes, &mut cursor);
    cursor += 1;
    let mut size = None;
    let mut hash = None;
    loop {
        skip_space(bytes, &mut cursor);
        if bytes.get(cursor) == Some(&b'}') {
            break;
        }
        let (key, _) = read_value::<String>(bytes, &mut cursor)?;
        skip_space(bytes, &mut cursor);
        if bytes.get(cursor) != Some(&b':') {
            return Err(integrity_error());
        }
        cursor += 1;
        skip_space(bytes, &mut cursor);
        match key.as_str() {
            "size" if size.is_none() => {
                let (value, range) = read_value::<u64>(bytes, &mut cursor)?;
                if value != old_size as u64 {
                    return Err(integrity_error());
                }
                size = Some(range);
            }
            "hash" if hash.is_none() => {
                let (value, range) = read_value::<String>(bytes, &mut cursor)?;
                if !value.eq_ignore_ascii_case(old_hash) {
                    return Err(integrity_error());
                }
                hash = Some(range);
            }
            "size" | "hash" => return Err(integrity_error()),
            _ => {
                read_value::<IgnoredAny>(bytes, &mut cursor)?;
            }
        }
        skip_space(bytes, &mut cursor);
        if bytes.get(cursor) == Some(&b',') {
            cursor += 1;
        }
    }

    let (Some(size), Some(hash)) = (size, hash) else {
        return Err(integrity_error());
    };
    let mut patches = [(size, new_size.to_string()), (hash, format!("\"{new_hash}\""))];
    patches.sort_by_key(|(range, _)| range.start);
    let mut updated = Vec::with_capacity(bytes.len());
    let mut offset = 0;
    for (range, replacement) in patches {
        updated.extend_from_slice(&bytes[offset..range.start]);
        updated.extend_from_slice(replacement.as_bytes());
        offset = range.end;
    }
    updated.extend_from_slice(&bytes[offset..]);
    Ok(updated)
}

fn read_value<T: DeserializeOwned>(bytes: &[u8], cursor: &mut usize) -> AppResult<(T, Range<usize>)> {
    let start = *cursor;
    let rest = bytes.get(start..).ok_or_else(integrity_error)?;
    let mut stream = Deserializer::from_slice(rest).into_iter::<T>();
    let value = stream.next().and_then(Result::ok).ok_or_else(integrity_error)?;
    *cursor += stream.byte_offset();
    Ok((value, start..*cursor))
}

fn skip_space(bytes: &[u8], cursor: &mut usize) {
    while bytes.get(*cursor).is_some_and(u8::is_ascii_whitespace) {
        *cursor += 1;
    }
}
