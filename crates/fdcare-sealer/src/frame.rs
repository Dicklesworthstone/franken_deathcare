//! Section-12.4 `Frame` wire codec for `FMT-SEALER-1` (plan §12.4, §26.4).
//!
//! Wire layout (little-endian, strictly bounded):
//! - `len: u32` LE (`6 <= len <= 1_048_576`, i.e. 1 MiB max body size)
//! - `body: [u8; len]` where:
//!   - `body[0..4] == b"FDCR"` (magic)
//!   - `body[4..6] == 1_u16.to_le_bytes()` (protocol version 1)
//!   - `body[6..len]` == hand-written canonical payload (never serde)
//! - `crc32c: u32` LE = Castagnoli CRC-32C computed over `body[0..len]`
//!
//! Every framing failure (oversize, truncated, trailing bytes, CRC mismatch, bad magic,
//! unsupported version) refuses with `FDCARE-REF-618` (`Sealer separation absent`, exit 7)
//! before performing any unbounded allocation.

#![forbid(unsafe_code)]

use std::io::{self, Read, Write};

use crate::crc32c::crc32c;
use crate::protocol::SealerRefusal;

/// Frozen maximum `FMT-SEALER-1` frame body size: exactly 1 MiB (`1_048_576` bytes).
pub const MAX_FRAME_LEN: usize = 1024 * 1024;

/// Frozen four-byte magic prefix inside every `FMT-SEALER-1` body.
pub const FRAME_MAGIC: [u8; 4] = *b"FDCR";

/// Frozen protocol version for `FMT-SEALER-1`.
pub const PROTOCOL_VERSION: u16 = 1;

/// Minimum valid body length: 4-byte magic + 2-byte LE version.
pub const FRAME_HEADER_LEN: usize = 6;

/// Maximum canonical payload length inside a 1 MiB body (`1 MiB - 6`).
pub const MAX_PAYLOAD_LEN: usize = MAX_FRAME_LEN - FRAME_HEADER_LEN;

/// Decoded, CRC-verified `FMT-SEALER-1` frame.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RawFrame {
    pub version: u16,
    pub payload: Vec<u8>,
}

/// Encode `payload` as a canonical `FMT-SEALER-1` v1 frame (`len || FDCR || ver || payload || crc32c`).
///
/// Refuses `618` if `6 + payload.len() > MAX_FRAME_LEN`.
pub fn encode_frame(payload: &[u8]) -> Result<Vec<u8>, SealerRefusal> {
    encode_frame_with_header(FRAME_MAGIC, PROTOCOL_VERSION, payload)
}

/// Encode a frame with explicit magic and version (primarily for protocol boundary tests).
///
/// Still enforces the 1 MiB frame body ceiling (`618` on oversize).
pub fn encode_frame_with_header(
    magic: [u8; 4],
    version: u16,
    payload: &[u8],
) -> Result<Vec<u8>, SealerRefusal> {
    let body_len = payload
        .len()
        .checked_add(FRAME_HEADER_LEN)
        .ok_or_else(|| SealerRefusal::separation_absent("frame length arithmetic overflow"))?;
    if body_len > MAX_FRAME_LEN {
        return Err(SealerRefusal::separation_absent(format!(
            "frame body length {body_len} exceeds 1 MiB limit ({MAX_FRAME_LEN})"
        )));
    }
    let body_len_u32 = u32::try_from(body_len)
        .map_err(|_| SealerRefusal::separation_absent("frame body length exceeds u32"))?;

    let mut out = Vec::with_capacity(4 + body_len + 4);
    out.extend_from_slice(&body_len_u32.to_le_bytes());
    let body_start = out.len();
    out.extend_from_slice(&magic);
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(payload);
    let checksum = crc32c(&out[body_start..]);
    out.extend_from_slice(&checksum.to_le_bytes());
    Ok(out)
}

/// Decode and validate one complete `FMT-SEALER-1` frame from an in-memory byte slice.
///
/// Guarantees bounded allocation (`<= 1 MiB`) and never panics on arbitrary input.
/// Any violation (truncated, trailing bytes, `len > 1 MiB`, bad CRC, bad magic,
/// version != 1) refuses `618`.
pub fn decode_frame(bytes: &[u8]) -> Result<RawFrame, SealerRefusal> {
    if bytes.len() < 4 {
        return Err(SealerRefusal::separation_absent(format!(
            "truncated frame length header: got {} bytes, need 4",
            bytes.len()
        )));
    }
    let declared_len = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    if declared_len > MAX_FRAME_LEN {
        return Err(SealerRefusal::separation_absent(format!(
            "oversize frame body length {declared_len} exceeds 1 MiB ({MAX_FRAME_LEN})"
        )));
    }
    if declared_len < FRAME_HEADER_LEN {
        return Err(SealerRefusal::separation_absent(format!(
            "short frame body length {declared_len} below header minimum ({FRAME_HEADER_LEN})"
        )));
    }
    let expected_total = 4 + declared_len + 4;
    if bytes.len() < expected_total {
        return Err(SealerRefusal::separation_absent(format!(
            "truncated frame: got {} bytes, expected {expected_total}",
            bytes.len()
        )));
    }
    if bytes.len() > expected_total {
        return Err(SealerRefusal::separation_absent(format!(
            "trailing bytes after frame: got {} bytes, expected {expected_total}",
            bytes.len()
        )));
    }

    let body = &bytes[4..4 + declared_len];
    let trailer = &bytes[4 + declared_len..expected_total];
    let expected_crc = u32::from_le_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]);
    validate_body_and_crc(body, expected_crc)
}

/// Read one `FMT-SEALER-1` frame from a synchronous reader with strictly bounded allocation.
///
/// Reads the 4-byte length prefix first and checks `len <= MAX_FRAME_LEN` **before**
/// allocating the body buffer, preventing oversized allocation on hostile peers.
pub fn read_frame<R: Read>(reader: &mut R) -> Result<RawFrame, SealerRefusal> {
    let mut len_buf = [0_u8; 4];
    read_exact_or_refuse(reader, &mut len_buf, "frame length header")?;

    let declared_len = u32::from_le_bytes(len_buf) as usize;
    if declared_len > MAX_FRAME_LEN {
        return Err(SealerRefusal::separation_absent(format!(
            "oversize frame body length {declared_len} exceeds 1 MiB ({MAX_FRAME_LEN})"
        )));
    }
    if declared_len < FRAME_HEADER_LEN {
        return Err(SealerRefusal::separation_absent(format!(
            "short frame body length {declared_len} below header minimum ({FRAME_HEADER_LEN})"
        )));
    }

    let mut body = vec![0_u8; declared_len];
    read_exact_or_refuse(reader, &mut body, "frame body")?;

    let mut crc_buf = [0_u8; 4];
    read_exact_or_refuse(reader, &mut crc_buf, "frame crc32c trailer")?;
    let expected_crc = u32::from_le_bytes(crc_buf);

    validate_body_and_crc(&body, expected_crc)
}

/// Encode and write one `FMT-SEALER-1` v1 frame to a synchronous writer, flushing immediately.
pub fn write_frame<W: Write>(writer: &mut W, payload: &[u8]) -> Result<(), SealerRefusal> {
    let encoded = encode_frame(payload)?;
    writer.write_all(&encoded).map_err(|err| {
        SealerRefusal::separation_absent(format!("failed writing sealer frame: {err}"))
    })?;
    writer.flush().map_err(|err| {
        SealerRefusal::separation_absent(format!("failed flushing sealer frame: {err}"))
    })
}

fn read_exact_or_refuse<R: Read>(
    reader: &mut R,
    buf: &mut [u8],
    what: &str,
) -> Result<(), SealerRefusal> {
    reader.read_exact(buf).map_err(|err| match err.kind() {
        io::ErrorKind::UnexpectedEof => {
            SealerRefusal::separation_absent(format!("truncated {what}: unexpected EOF"))
        }
        _ => SealerRefusal::separation_absent(format!("I/O error reading {what}: {err}")),
    })
}

fn validate_body_and_crc(body: &[u8], expected_crc: u32) -> Result<RawFrame, SealerRefusal> {
    let actual_crc = crc32c(body);
    if actual_crc != expected_crc {
        return Err(SealerRefusal::separation_absent(format!(
            "CRC-32C mismatch: expected 0x{expected_crc:08x}, computed 0x{actual_crc:08x}"
        )));
    }
    if body.len() < FRAME_HEADER_LEN {
        return Err(SealerRefusal::separation_absent(
            "frame body shorter than 6-byte magic+version header",
        ));
    }
    if body[0..4] != FRAME_MAGIC {
        return Err(SealerRefusal::separation_absent(format!(
            "bad frame magic: {:02x?} (expected FDCR)",
            &body[0..4]
        )));
    }
    let version = u16::from_le_bytes([body[4], body[5]]);
    if version != PROTOCOL_VERSION {
        return Err(SealerRefusal::separation_absent(format!(
            "unsupported FMT-SEALER-1 version {version} (expected {PROTOCOL_VERSION})"
        )));
    }
    Ok(RawFrame {
        version,
        payload: body[FRAME_HEADER_LEN..].to_vec(),
    })
}

/// Summary returned by the deterministic bounded `fuzz:fmt-sealer-1` decoder fuzzer (`ADR-LEDGER-03`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SealerFuzzReport {
    pub iterations: usize,
    pub decoded_ok: usize,
    pub refused_618: usize,
    pub max_input_bytes: usize,
}

/// Deterministic zero-panic bounded-allocation fuzzer for `FMT-SEALER-1` (`fuzz:fmt-sealer-1`).
///
/// Exercises [`decode_frame`], [`read_frame`], and
/// [`crate::protocol::WireMessage::decode_framed`] over adversarial inputs generated via
/// `Philox4x32-10` (length bombs `u32::MAX` / `MAX_FRAME_LEN + 1`, truncated headers, CRC flips,
/// bad magic, unsupported versions `0` / `2`, trailing garbage, and random mutations of real
/// `FMT-SEALER-1` wire frames).
#[must_use]
pub fn fuzz_fmt_sealer_1(iterations: usize, seed: u64) -> SealerFuzzReport {
    use fdcare_core::lift::philox::philox4x32_10;
    use std::io::Cursor;

    let seed_msg = crate::protocol::WireMessage::ClientCall(Box::new(
        crate::protocol::SealerClientCall::Episode(crate::protocol::EpisodeCtl::Open {
            task: "KA-DC-08".to_owned(),
            world: "sim-sealer-fuzz".to_owned(),
        }),
    ));
    let base_frame = seed_msg.encode_framed().unwrap_or_default();

    let mut decoded_ok = 0usize;
    let mut refused_618 = 0usize;
    let mut max_input_bytes = 0usize;

    for iter in 0..iterations {
        let [r0, r1, r2, r3] = philox4x32_10(
            [seed as u32, (seed >> 32) as u32, iter as u32, 0x5EA1],
            [0xFD01, 0x0034],
        );
        let mut buf: Vec<u8> = match r0 % 7 {
            // Length bomb: `u32::MAX` or `MAX_FRAME_LEN + 1` with tiny backing slice.
            0 => {
                let bad_len = if r1 % 2 == 0 {
                    u32::MAX
                } else {
                    (MAX_FRAME_LEN as u32).saturating_add(1)
                };
                let mut v = Vec::with_capacity(14);
                v.extend_from_slice(&bad_len.to_le_bytes());
                v.extend_from_slice(&FRAME_MAGIC);
                v.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                v.extend_from_slice(&r2.to_le_bytes());
                v
            }
            // Bit-flip on a valid frame.
            1 => {
                let mut v = base_frame.clone();
                if !v.is_empty() {
                    let pos = (r1 as usize) % v.len();
                    v[pos] ^= (r2 as u8) | 1;
                }
                v
            }
            // Truncation of a valid frame.
            2 => {
                let cut = if base_frame.is_empty() {
                    0
                } else {
                    (r1 as usize) % base_frame.len()
                };
                base_frame[..cut].to_vec()
            }
            // Version mutation (0, 2, 99, u16::MAX) with recomputed valid CRC.
            3 => {
                let bad_ver: u16 = match r1 % 4 {
                    0 => 0,
                    1 => 2,
                    2 => 99,
                    _ => u16::MAX,
                };
                encode_frame_with_header(FRAME_MAGIC, bad_ver, &[0x01, 0x05, 0x01])
                    .unwrap_or_default()
            }
            // Trailing byte appended to a valid frame.
            4 => {
                let mut v = base_frame.clone();
                v.push((r1 & 0xFF) as u8);
                v
            }
            // Valid frame with mutated payload bytes (recomputed valid CRC).
            5 => {
                let plen = ((r1 as usize) % 64).saturating_add(1);
                let mut p = Vec::with_capacity(plen);
                for b in 0..plen {
                    let [w, _, _, _] = philox4x32_10(
                        [iter as u32, b as u32, r2, r3],
                        [0xFD02, 0x0034],
                    );
                    p.push((w & 0xFF) as u8);
                }
                encode_frame(&p).unwrap_or_default()
            }
            // Pure random bytes (0..=96 B).
            _ => {
                let blen = (r1 as usize) % 97;
                let mut v = Vec::with_capacity(blen);
                for b in 0..blen {
                    let [w, _, _, _] = philox4x32_10(
                        [iter as u32, b as u32, r2, r3],
                        [0xFD03, 0x0034],
                    );
                    v.push((w & 0xFF) as u8);
                }
                v
            }
        };

        if iter == 0 {
            buf = base_frame.clone();
        }
        max_input_bytes = max_input_bytes.max(buf.len());

        match decode_frame(&buf) {
            Ok(_) => decoded_ok += 1,
            Err(err) => {
                debug_assert_eq!(err.code, 618);
                refused_618 += 1;
            }
        }
        let mut cursor = Cursor::new(&buf);
        let _ = read_frame(&mut cursor);
        let _ = crate::protocol::WireMessage::decode_framed(&buf);
    }

    SealerFuzzReport {
        iterations,
        decoded_ok,
        refused_618,
        max_input_bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{EpisodeCtl, SealerClientCall, WireMessage};
    use fdcare_core::ids::Digest32;
    use std::path::Path;

    #[test]
    fn fuzz_fmt_sealer_1_bounded_zero_panic() {
        let rep = fuzz_fmt_sealer_1(500, 0x5EA1_0034);
        assert_eq!(rep.iterations, 500);
        assert!(rep.decoded_ok >= 1);
        assert!(rep.refused_618 >= 200);
    }

    #[test]
    fn fmt_sealer_1_frozen_golden_vectors_match_real_encoder() {
        let minimal = encode_frame(&[]).expect("encode empty frame");
        assert_eq!(decode_frame(&minimal).expect("decode empty").payload, Vec::<u8>::new());

        let open_msg = WireMessage::ClientCall(Box::new(SealerClientCall::Episode(
            EpisodeCtl::Open {
                task: "KA-DC-08".to_owned(),
                world: "sim-tx-m0".to_owned(),
            },
        )));
        let typical = open_msg.encode_framed().expect("encode typical");
        assert_eq!(
            WireMessage::decode_framed(&typical).expect("decode typical"),
            open_msg
        );

        let boundary_payload = vec![0x5Au8; 1024];
        let boundary = encode_frame(&boundary_payload).expect("encode boundary");
        assert_eq!(
            decode_frame(&boundary).expect("decode boundary").payload,
            boundary_payload
        );

        // If `goldens/formats/FMT-SEALER-1.golden.toml` is present, verify exact BLAKE3 match.
        let golden_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("goldens")
            .join("formats")
            .join("FMT-SEALER-1.golden.toml");
        if golden_path.is_file() {
            let raw = std::fs::read_to_string(&golden_path).expect("read FMT-SEALER-1 golden");
            for (name, bytes) in [
                ("minimal", minimal.as_slice()),
                ("typical", typical.as_slice()),
                ("boundary", boundary.as_slice()),
            ] {
                let hex = Digest32::blake3(bytes).to_hex();
                assert!(
                    raw.contains(&hex),
                    "FMT-SEALER-1 golden {} drifted (path: {}): real encoder blake3={hex}",
                    name,
                    golden_path.display()
                );
            }
        }
    }
}
