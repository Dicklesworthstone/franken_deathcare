//! Private S0-backed compatibility bridge allowing the 7 L-05 lifted files from
//! `franken_mining @ 0647adfd258ee9e36b2fdb3eae538a5edd8bbd53` to compile cleanly inside
//! `fdcare-claim` (layer `K` rank 0, std-only, `#![forbid(unsafe_code)]`) without editing
//! any lifted algorithm logic (`INV-SCOPE-3`, `ADR-CLAIM-01`).

#![allow(dead_code)]

use std::fmt;

use crate::lift::bridge::fmine_core::id::ObjectId;

/// Legacy mining `ClaimId` alias used only by lifted `representation.rs` (`repr.rs`).
pub type MiningClaimId = ObjectId;

/// Legacy compact mining `Representation` enum used only by lifted `repr::ClaimRepresentation::try_from_compact`.
#[derive(Debug, Clone, PartialEq)]
pub enum MiningRepresentation {
    Deterministic,
    Gaussian {
        mean: f64,
        std_dev: f64,
    },
    Quantiles {
        p10: f64,
        p50: f64,
        p90: f64,
    },
    EnsembleSummary {
        n_replicates: u32,
        p10: f64,
        p50: f64,
        p90: f64,
    },
    Interval {
        lo: f64,
        hi: f64,
    },
    Placeholder {
        token: String,
    },
}

/// Legacy mining `Claim<T>` adapter shape used only by lifted `cone::TemporalGraph::verify_claim`.
#[derive(Debug, Clone)]
pub struct MiningClaim<T> {
    pub claim_id: ObjectId,
    pub parents: Vec<ObjectId>,
    pub value: T,
    valid_id: bool,
}

impl<T> MiningClaim<T> {
    #[must_use]
    pub fn new(claim_id: ObjectId, parents: Vec<ObjectId>, value: T, valid_id: bool) -> Self {
        Self {
            claim_id,
            parents,
            value,
            valid_id,
        }
    }

    pub fn check_id(&self) -> Result<(), &'static str> {
        if self.valid_id {
            Ok(())
        } else {
            Err("Claim id differs from canonical body")
        }
    }
}

pub(crate) mod fmine_core {
    pub use codec::Encoder;
    pub use hash::blake3_hash;

    pub mod det {
        pub use fdcare_core::lift::det::{exp, hypot, ln, sqrt};

        /// Deterministic error function matching `fmine-core::det::erf` bit-for-bit (`BitwisePortable`).
        #[must_use]
        pub fn erf(x: f64) -> f64 {
            if x.is_nan() {
                return f64::NAN;
            }
            let sign = if x.is_sign_negative() { -1.0 } else { 1.0 };
            let a = x.abs();
            if a >= 6.0 {
                return sign;
            }
            let hi = a * a;
            let lo = a.mul_add(a, -hi);
            let e = exp(-hi) * (1.0 - lo);
            let y = if a < 2.5 {
                let two_a2 = 2.0 * hi;
                let mut term = a;
                let mut sum = a;
                let mut n = 0.0;
                while term > sum * 1e-17 && n < 200.0 {
                    n += 1.0;
                    term *= two_a2 / (2.0 * n + 1.0);
                    sum += term;
                }
                core::f64::consts::FRAC_2_SQRT_PI * e * sum
            } else {
                let mut f = a;
                for k in (1..=60).rev() {
                    f = a + f64::from(k) * 0.5 / f;
                }
                1.0 - e * (0.5 * core::f64::consts::FRAC_2_SQRT_PI) / f
            };
            sign * y
        }

        /// Standard normal CDF built strictly from deterministic `erf` (`BitwisePortable`),
        /// matching `fmine-core::det::norm_cdf` bit-for-bit.
        #[must_use]
        pub fn norm_cdf(z: f64) -> f64 {
            0.5 * (1.0 + erf(z / core::f64::consts::SQRT_2))
        }

        /// Standard normal inverse CDF (Acklam rational approximation using L-02 deterministic
        /// `ln`/`sqrt`; `BitwisePortable`), matching `fmine-core::det::norm_ppf` bit-for-bit.
        #[must_use]
        pub fn norm_ppf(p: f64) -> f64 {
            if !(0.0..=1.0).contains(&p) || p.is_nan() {
                return f64::NAN;
            }
            if p == 0.0 {
                return f64::NEG_INFINITY;
            }
            if p == 1.0 {
                return f64::INFINITY;
            }

            const A: [f64; 6] = [
                -3.969_683_028_665_376e1,
                2.209_460_984_245_205e2,
                -2.759_285_104_469_687e2,
                1.383_577_518_672_69e2,
                -3.066_479_806_614_716e1,
                2.506_628_277_459_239,
            ];
            const B: [f64; 5] = [
                -5.447_609_879_822_406e1,
                1.615_858_368_580_409e2,
                -1.556_989_798_598_866e2,
                6.680_131_188_771_972e1,
                -1.328_068_155_288_572e1,
            ];
            const C: [f64; 6] = [
                -7.784_894_002_430_293e-3,
                -3.223_964_580_411_365e-1,
                -2.400_758_277_161_838,
                -2.549_732_539_343_734,
                4.374_664_141_464_968,
                2.938_163_982_698_783,
            ];
            const D: [f64; 4] = [
                7.784_695_709_041_462e-3,
                3.224_671_290_700_398e-1,
                2.445_134_137_142_996,
                3.754_408_661_907_416,
            ];
            const P_LOW: f64 = 0.02425;
            const P_HIGH: f64 = 1.0 - P_LOW;

            if p < P_LOW {
                let q = sqrt(-2.0 * ln(p));
                (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
                    / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
            } else if p <= P_HIGH {
                let q = p - 0.5;
                let r = q * q;
                (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
                    / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
            } else {
                let q = sqrt(-2.0 * ln(1.0 - p));
                -(((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
                    / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
            }
        }
    }

    pub mod hash {
        use core::fmt;

        /// 32-byte digest matching `fmine_core::hash::Digest32` tuple-struct constructor used by
        /// lifted `repr.rs` (`Digest32(dec.get_fixed::<32>()?)`), backed by S0 L-01 BLAKE3.
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
        pub struct Digest32(pub [u8; 32]);

        impl Digest32 {
            pub const ZERO: Self = Self([0u8; 32]);

            #[must_use]
            pub const fn from_bytes(bytes: [u8; 32]) -> Self {
                Self(bytes)
            }

            #[must_use]
            pub const fn as_bytes(&self) -> &[u8; 32] {
                &self.0
            }

            #[must_use]
            pub fn blake3(bytes: &[u8]) -> Self {
                Self(*fdcare_core::ids::Digest32::blake3(bytes).as_bytes())
            }

            #[must_use]
            #[allow(clippy::wrong_self_convention)]
            pub fn to_hex(&self) -> String {
                fdcare_core::ids::Digest32::from_bytes(self.0).to_hex()
            }
        }

        impl AsRef<[u8]> for Digest32 {
            fn as_ref(&self) -> &[u8] {
                &self.0
            }
        }

        impl From<fdcare_core::ids::Digest32> for Digest32 {
            fn from(d: fdcare_core::ids::Digest32) -> Self {
                Self(*d.as_bytes())
            }
        }

        impl From<Digest32> for fdcare_core::ids::Digest32 {
            fn from(d: Digest32) -> Self {
                Self::from_bytes(d.0)
            }
        }

        impl fmt::Debug for Digest32 {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "Digest32({})", self.to_hex())
            }
        }

        impl fmt::Display for Digest32 {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.to_hex())
            }
        }

        #[must_use]
        pub fn blake3_hash(bytes: &[u8]) -> Digest32 {
            Digest32::blake3(bytes)
        }

        #[must_use]
        pub fn sha256(bytes: &[u8]) -> Digest32 {
            // Compute SHA-256 via S0 Sha256 and return 32-byte digest wrapper.
            let mut h = Sha256State::new();
            h.update(bytes);
            Digest32::from_bytes(h.finalize())
        }

        // Minimal FIPS 180-4 SHA-256 used only in lifted `repr.rs` unit tests.
        struct Sha256State {
            state: [u32; 8],
            buf: [u8; 64],
            buf_len: usize,
            total_bits: u64,
        }

        impl Sha256State {
            const K: [u32; 64] = [
                0x428a_2f98,
                0x7137_4491,
                0xb5c0_fbcf,
                0xe9b5_dba5,
                0x3956_c25b,
                0x59f1_11f1,
                0x923f_82a4,
                0xab1c_5ed5,
                0xd807_aa98,
                0x1283_5b01,
                0x2431_85be,
                0x550c_7dc3,
                0x72be_5d74,
                0x80de_b1fe,
                0x9bdc_06a7,
                0xc19b_f174,
                0xe49b_69c1,
                0xefbe_4786,
                0x0fc1_9dc6,
                0x240c_a1cc,
                0x2de9_2c6f,
                0x4a74_84aa,
                0x5cb0_a9dc,
                0x76f9_88da,
                0x983e_5152,
                0xa831_c66d,
                0xb003_27c8,
                0xbf59_7fc7,
                0xc6e0_0bf3,
                0xd5a7_9147,
                0x06ca_6351,
                0x1429_2967,
                0x27b7_0a85,
                0x2e1b_2138,
                0x4d2c_6dfc,
                0x5338_0d13,
                0x650a_7354,
                0x766a_0abb,
                0x81c2_c92e,
                0x9272_2c85,
                0xa2bf_e8a1,
                0xa81a_664b,
                0xc24b_8b70,
                0xc76c_51a3,
                0xd192_e819,
                0xd699_0624,
                0xf40e_3585,
                0x106a_a070,
                0x19a4_c116,
                0x1e37_6c08,
                0x2748_774c,
                0x34b0_bcb5,
                0x391c_0cb3,
                0x4ed8_aa4a,
                0x5b9c_ca4f,
                0x682e_6ff3,
                0x748f_82ee,
                0x78a5_636f,
                0x84c8_7814,
                0x8cc7_0208,
                0x90be_fffa,
                0xa450_6ceb,
                0xbef9_a3f7,
                0xc671_78f2,
            ];

            fn new() -> Self {
                Self {
                    state: [
                        0x6a09_e667,
                        0xbb67_ae85,
                        0x3c6e_f372,
                        0xa54f_f53a,
                        0x510e_527f,
                        0x9b05_688c,
                        0x1f83_d9ab,
                        0x5be0_cd19,
                    ],
                    buf: [0; 64],
                    buf_len: 0,
                    total_bits: 0,
                }
            }

            fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
                let mut w = [0u32; 64];
                for (i, slot) in w.iter_mut().enumerate().take(16) {
                    let j = i * 4;
                    *slot =
                        u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
                }
                for i in 16..64 {
                    let s0 =
                        w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                    let s1 =
                        w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                    w[i] = w[i - 16]
                        .wrapping_add(s0)
                        .wrapping_add(w[i - 7])
                        .wrapping_add(s1);
                }
                let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
                for (i, &wi) in w.iter().enumerate() {
                    let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                    let ch = (e & f) ^ ((!e) & g);
                    let t1 = h
                        .wrapping_add(s1)
                        .wrapping_add(ch)
                        .wrapping_add(Self::K[i])
                        .wrapping_add(wi);
                    let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                    let maj = (a & b) ^ (a & c) ^ (b & c);
                    let t2 = s0.wrapping_add(maj);
                    h = g;
                    g = f;
                    f = e;
                    e = d.wrapping_add(t1);
                    d = c;
                    c = b;
                    b = a;
                    a = t1.wrapping_add(t2);
                }
                for (st, val) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
                    *st = st.wrapping_add(val);
                }
            }

            fn update(&mut self, data: &[u8]) {
                self.total_bits = self.total_bits.wrapping_add((data.len() as u64) * 8);
                let mut offset = 0;
                if self.buf_len > 0 {
                    let take = (64 - self.buf_len).min(data.len());
                    self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
                    self.buf_len += take;
                    offset += take;
                    if self.buf_len == 64 {
                        let block = self.buf;
                        Self::compress(&mut self.state, &block);
                        self.buf_len = 0;
                    }
                }
                while offset + 64 <= data.len() {
                    let mut block = [0u8; 64];
                    block.copy_from_slice(&data[offset..offset + 64]);
                    Self::compress(&mut self.state, &block);
                    offset += 64;
                }
                if offset < data.len() {
                    let rem = data.len() - offset;
                    self.buf[..rem].copy_from_slice(&data[offset..]);
                    self.buf_len = rem;
                }
            }

            fn finalize(mut self) -> [u8; 32] {
                self.buf[self.buf_len] = 0x80;
                self.buf_len += 1;
                if self.buf_len > 56 {
                    self.buf[self.buf_len..64].fill(0);
                    let block = self.buf;
                    Self::compress(&mut self.state, &block);
                    self.buf_len = 0;
                }
                self.buf[self.buf_len..56].fill(0);
                self.buf[56..64].copy_from_slice(&self.total_bits.to_be_bytes());
                let block = self.buf;
                Self::compress(&mut self.state, &block);
                let mut out = [0u8; 32];
                for (i, w) in self.state.iter().enumerate() {
                    out[i * 4..i * 4 + 4].copy_from_slice(&w.to_be_bytes());
                }
                out
            }
        }
    }

    pub mod codec {
        use core::fmt;

        pub const MAGIC_FMNE: [u8; 4] = *b"FMNE";
        pub const MAX_FRAME_BYTES: usize = 64 * 1024 * 1024;

        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum CodecError {
            InvalidMagic([u8; 4]),
            UnexpectedTag {
                actual: [u8; 4],
                expected: [u8; 4],
            },
            UnsupportedVersion {
                actual: u16,
                min_supported: u16,
                max_supported: u16,
            },
            UnexpectedEof {
                needed: usize,
                remaining: usize,
            },
            LengthOutOfBounds {
                len: usize,
                max: usize,
            },
            InvalidUtf8,
            NonCanonicalOrder,
            TrailingBytes(usize),
            CrcMismatch {
                computed: u32,
                stored: u32,
            },
        }

        impl fmt::Display for CodecError {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    Self::InvalidMagic(m) => write!(f, "invalid FMNE magic: {m:?}"),
                    Self::UnexpectedTag { actual, expected } => {
                        write!(f, "unexpected format tag {actual:?}, expected {expected:?}")
                    }
                    Self::UnsupportedVersion {
                        actual,
                        min_supported,
                        max_supported,
                    } => write!(
                        f,
                        "unsupported format version {actual} (supported {min_supported}..={max_supported})"
                    ),
                    Self::UnexpectedEof { needed, remaining } => {
                        write!(f, "unexpected EOF: needed {needed} bytes, {remaining} left")
                    }
                    Self::LengthOutOfBounds { len, max } => {
                        write!(f, "length {len} exceeds bound {max}")
                    }
                    Self::InvalidUtf8 => write!(f, "invalid UTF-8 string in binary frame"),
                    Self::NonCanonicalOrder => {
                        write!(f, "elements are not in strict canonical order")
                    }
                    Self::TrailingBytes(n) => write!(f, "{n} trailing bytes after frame"),
                    Self::CrcMismatch { computed, stored } => {
                        write!(
                            f,
                            "CRC32C mismatch: computed {computed:#010x} != stored {stored:#010x}"
                        )
                    }
                }
            }
        }

        impl std::error::Error for CodecError {}

        #[must_use]
        pub fn crc32c(bytes: &[u8]) -> u32 {
            let mut crc = 0xFFFF_FFFFu32;
            for &b in bytes {
                crc ^= u32::from(b);
                for _ in 0..8 {
                    let mask = (crc & 1).wrapping_neg();
                    crc = (crc >> 1) ^ (0x82F6_3B78 & mask);
                }
            }
            !crc
        }

        #[derive(Clone, Debug, Default)]
        pub struct Encoder {
            buf: Vec<u8>,
        }

        impl Encoder {
            #[must_use]
            pub fn new_frame(tag: [u8; 4], version: u16) -> Self {
                let mut buf = Vec::with_capacity(64);
                buf.extend_from_slice(&MAGIC_FMNE);
                buf.extend_from_slice(&tag);
                buf.extend_from_slice(&version.to_le_bytes());
                Self { buf }
            }

            pub fn put_u8(&mut self, v: u8) {
                self.buf.push(v);
            }

            pub fn put_u16(&mut self, v: u16) {
                self.buf.extend_from_slice(&v.to_le_bytes());
            }

            pub fn put_u32(&mut self, v: u32) {
                self.buf.extend_from_slice(&v.to_le_bytes());
            }

            pub fn put_u64(&mut self, v: u64) {
                self.buf.extend_from_slice(&v.to_le_bytes());
            }

            pub fn put_i64(&mut self, v: i64) {
                self.buf.extend_from_slice(&v.to_le_bytes());
            }

            pub fn put_i128(&mut self, v: i128) {
                self.buf.extend_from_slice(&v.to_le_bytes());
            }

            pub fn put_fixed(&mut self, bytes: &[u8]) {
                self.buf.extend_from_slice(bytes);
            }

            pub fn put_bytes(&mut self, bytes: &[u8]) {
                self.put_u32(bytes.len() as u32);
                self.buf.extend_from_slice(bytes);
            }

            pub fn put_str(&mut self, s: &str) {
                self.put_bytes(s.as_bytes());
            }

            pub fn put_canonical_seq<T: Ord>(
                &mut self,
                items: &[T],
                mut encode_item: impl FnMut(&mut Self, &T),
            ) -> Result<(), CodecError> {
                for pair in items.windows(2) {
                    if pair[0] >= pair[1] {
                        return Err(CodecError::NonCanonicalOrder);
                    }
                }
                self.put_u32(items.len() as u32);
                for item in items {
                    encode_item(self, item);
                }
                Ok(())
            }

            #[must_use]
            pub fn finish(mut self) -> Vec<u8> {
                let crc = crc32c(&self.buf);
                self.buf.extend_from_slice(&crc.to_le_bytes());
                self.buf
            }
        }

        pub struct Decoder<'a> {
            payload: &'a [u8],
            pos: usize,
            version: u16,
        }

        impl<'a> Decoder<'a> {
            pub fn open_frame(
                bytes: &'a [u8],
                expected_tag: [u8; 4],
                min_version: u16,
                max_version: u16,
            ) -> Result<Self, CodecError> {
                if bytes.len() > MAX_FRAME_BYTES {
                    return Err(CodecError::LengthOutOfBounds {
                        len: bytes.len(),
                        max: MAX_FRAME_BYTES,
                    });
                }
                if bytes.len() < 14 {
                    return Err(CodecError::UnexpectedEof {
                        needed: 14,
                        remaining: bytes.len(),
                    });
                }
                let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
                if magic != MAGIC_FMNE {
                    return Err(CodecError::InvalidMagic(magic));
                }
                let tag = [bytes[4], bytes[5], bytes[6], bytes[7]];
                if tag != expected_tag {
                    return Err(CodecError::UnexpectedTag {
                        actual: tag,
                        expected: expected_tag,
                    });
                }
                let version = u16::from_le_bytes([bytes[8], bytes[9]]);
                if !(min_version..=max_version).contains(&version) {
                    return Err(CodecError::UnsupportedVersion {
                        actual: version,
                        min_supported: min_version,
                        max_supported: max_version,
                    });
                }
                let body_end = bytes.len() - 4;
                let stored_crc = u32::from_le_bytes([
                    bytes[body_end],
                    bytes[body_end + 1],
                    bytes[body_end + 2],
                    bytes[body_end + 3],
                ]);
                let computed_crc = crc32c(&bytes[..body_end]);
                if computed_crc != stored_crc {
                    return Err(CodecError::CrcMismatch {
                        computed: computed_crc,
                        stored: stored_crc,
                    });
                }
                Ok(Self {
                    payload: &bytes[10..body_end],
                    pos: 0,
                    version,
                })
            }

            #[must_use]
            pub const fn version(&self) -> u16 {
                self.version
            }

            pub fn get_fixed<const N: usize>(&mut self) -> Result<[u8; N], CodecError> {
                let rem = self.payload.len().saturating_sub(self.pos);
                if rem < N {
                    return Err(CodecError::UnexpectedEof {
                        needed: N,
                        remaining: rem,
                    });
                }
                let mut arr = [0u8; N];
                arr.copy_from_slice(&self.payload[self.pos..self.pos + N]);
                self.pos += N;
                Ok(arr)
            }

            pub fn get_u8(&mut self) -> Result<u8, CodecError> {
                Ok(self.get_fixed::<1>()?[0])
            }

            pub fn get_u16(&mut self) -> Result<u16, CodecError> {
                Ok(u16::from_le_bytes(self.get_fixed::<2>()?))
            }

            pub fn get_u32(&mut self) -> Result<u32, CodecError> {
                Ok(u32::from_le_bytes(self.get_fixed::<4>()?))
            }

            pub fn get_u64(&mut self) -> Result<u64, CodecError> {
                Ok(u64::from_le_bytes(self.get_fixed::<8>()?))
            }

            pub fn get_i64(&mut self) -> Result<i64, CodecError> {
                Ok(i64::from_le_bytes(self.get_fixed::<8>()?))
            }

            pub fn get_i128(&mut self) -> Result<i128, CodecError> {
                Ok(i128::from_le_bytes(self.get_fixed::<16>()?))
            }

            pub fn get_bytes(&mut self, max_len: usize) -> Result<&'a [u8], CodecError> {
                let len = self.get_u32()? as usize;
                if len > max_len {
                    return Err(CodecError::LengthOutOfBounds { len, max: max_len });
                }
                let rem = self.payload.len().saturating_sub(self.pos);
                if rem < len {
                    return Err(CodecError::UnexpectedEof {
                        needed: len,
                        remaining: rem,
                    });
                }
                let slice = &self.payload[self.pos..self.pos + len];
                self.pos += len;
                Ok(slice)
            }

            pub fn get_str(&mut self, max_len: usize) -> Result<&'a str, CodecError> {
                let bytes = self.get_bytes(max_len)?;
                core::str::from_utf8(bytes).map_err(|_| CodecError::InvalidUtf8)
            }

            pub fn finish(&self) -> Result<(), CodecError> {
                let rem = self.payload.len().saturating_sub(self.pos);
                if rem != 0 {
                    return Err(CodecError::TrailingBytes(rem));
                }
                Ok(())
            }
        }
    }

    pub mod id {
        use core::fmt;
        use core::str::FromStr;

        use super::hash::blake3_hash;

        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum PrefixKind {
            Claim,
            Anchor,
            Evidence,
            Decision,
            Refusal,
            Forecast,
            Calibration,
            Discrepancy,
            Cell,
            Model,
            CorrelationCard,
            Obligation,
            Lot,
            Hole,
            Domain,
            Scenario,
        }

        impl PrefixKind {
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    Self::Claim => "clm_",
                    Self::Anchor => "anc_",
                    Self::Evidence => "evd_",
                    Self::Decision => "dec_",
                    Self::Refusal => "ref_",
                    Self::Forecast => "for_",
                    Self::Calibration => "cal_",
                    Self::Discrepancy => "dis_",
                    Self::Cell => "cell_",
                    Self::Model => "mod_",
                    Self::CorrelationCard => "crd_",
                    Self::Obligation => "ob_",
                    Self::Lot => "lot_",
                    Self::Hole => "hole_",
                    Self::Domain => "dom_",
                    Self::Scenario => "scen_",
                }
            }

            #[must_use]
            pub fn split_prefix(s: &str) -> Option<(Self, &str)> {
                const ALL: [PrefixKind; 16] = [
                    PrefixKind::Claim,
                    PrefixKind::Anchor,
                    PrefixKind::Evidence,
                    PrefixKind::Decision,
                    PrefixKind::Refusal,
                    PrefixKind::Forecast,
                    PrefixKind::Calibration,
                    PrefixKind::Discrepancy,
                    PrefixKind::Cell,
                    PrefixKind::Model,
                    PrefixKind::CorrelationCard,
                    PrefixKind::Obligation,
                    PrefixKind::Lot,
                    PrefixKind::Hole,
                    PrefixKind::Domain,
                    PrefixKind::Scenario,
                ];
                for k in ALL {
                    if let Some(rest) = s.strip_prefix(k.as_str()) {
                        return Some((k, rest));
                    }
                }
                None
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct ObjectId {
            pub kind: PrefixKind,
            pub bytes: [u8; 16],
        }

        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum IdParseError {
            UnknownPrefix,
            InvalidHexLength(usize),
            InvalidHexChar(char),
        }

        impl fmt::Display for IdParseError {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    Self::UnknownPrefix => write!(f, "unknown object ID prefix"),
                    Self::InvalidHexLength(n) => {
                        write!(f, "expected 32 lowercase hex chars after prefix, got {n}")
                    }
                    Self::InvalidHexChar(c) => write!(f, "invalid lowercase hex character: {c:?}"),
                }
            }
        }

        impl std::error::Error for IdParseError {}

        impl ObjectId {
            #[must_use]
            pub fn from_canonical_bytes(kind: PrefixKind, payload: &[u8]) -> Self {
                let mut buf = Vec::with_capacity(kind.as_str().len() + payload.len());
                buf.extend_from_slice(kind.as_str().as_bytes());
                buf.extend_from_slice(payload);
                let digest = blake3_hash(&buf);
                let mut bytes = [0u8; 16];
                bytes.copy_from_slice(&digest.as_bytes()[..16]);
                Self { kind, bytes }
            }

            #[must_use]
            pub const fn from_raw(kind: PrefixKind, bytes: [u8; 16]) -> Self {
                Self { kind, bytes }
            }
        }

        impl fmt::Display for ObjectId {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.kind.as_str())?;
                for b in &self.bytes {
                    write!(f, "{b:02x}")?;
                }
                Ok(())
            }
        }

        impl fmt::Debug for ObjectId {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "ObjectId({self})")
            }
        }

        impl FromStr for ObjectId {
            type Err = IdParseError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                let (kind, hex) = PrefixKind::split_prefix(s).ok_or(IdParseError::UnknownPrefix)?;
                if hex.len() != 32 {
                    return Err(IdParseError::InvalidHexLength(hex.len()));
                }
                let mut bytes = [0u8; 16];
                let hb = hex.as_bytes();
                for i in 0..16 {
                    let hi = hex_nibble(hb[2 * i])?;
                    let lo = hex_nibble(hb[2 * i + 1])?;
                    bytes[i] = (hi << 4) | lo;
                }
                Ok(Self { kind, bytes })
            }
        }

        fn hex_nibble(b: u8) -> Result<u8, IdParseError> {
            match b {
                b'0'..=b'9' => Ok(b - b'0'),
                b'a'..=b'f' => Ok(b - b'a' + 10),
                _ => Err(IdParseError::InvalidHexChar(char::from(b))),
            }
        }
    }

    pub mod rand {
        use fdcare_core::lift::philox::philox4x32_10;

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct RngKey {
            pub seed_root: u64,
            pub partition: u32,
            pub domain: u32,
            pub var_group: u32,
            pub realization: u32,
            pub brick: u32,
        }

        pub struct PhiloxStream {
            key: [u32; 2],
            ctr: [u32; 4],
            buf: [u32; 4],
            idx: usize,
        }

        impl PhiloxStream {
            #[must_use]
            pub fn new(rk: RngKey) -> Self {
                let k0 = (rk.seed_root as u32) ^ rk.partition.rotate_left(7) ^ rk.domain;
                let k1 = ((rk.seed_root >> 32) as u32)
                    ^ rk.var_group.rotate_left(11)
                    ^ rk.realization.rotate_left(19)
                    ^ rk.brick;
                Self {
                    key: [k0, k1],
                    ctr: [0, 0, rk.partition, rk.realization],
                    buf: [0; 4],
                    idx: 4,
                }
            }

            pub fn next_u32(&mut self) -> u32 {
                if self.idx >= 4 {
                    self.buf = philox4x32_10(self.ctr, self.key);
                    self.ctr[0] = self.ctr[0].wrapping_add(1);
                    if self.ctr[0] == 0 {
                        self.ctr[1] = self.ctr[1].wrapping_add(1);
                    }
                    self.idx = 0;
                }
                let out = self.buf[self.idx];
                self.idx += 1;
                out
            }

            pub fn next_u64(&mut self) -> u64 {
                let lo = u64::from(self.next_u32());
                let hi = u64::from(self.next_u32());
                lo | (hi << 32)
            }
        }
    }
}

pub(crate) mod fmine_evidence {
    use core::fmt;

    pub use crate::lift::epistemic::KnowledgeState;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum RefusalCode {
        UndeclaredUnitBasisOrTz107,
        OutsidePhysicalDomain109,
        TemporalConeViolation110,
        NoClaimInDomain201,
        CalibrationRequired205,
        MnpiWall301,
        VentureWall302,
        MissingHumanToken304,
        StaleAnchor502,
        DigestMismatch505,
        FrozenRecordMutation507,
    }

    impl RefusalCode {
        const ALL: [Self; 11] = [
            Self::UndeclaredUnitBasisOrTz107,
            Self::OutsidePhysicalDomain109,
            Self::TemporalConeViolation110,
            Self::NoClaimInDomain201,
            Self::CalibrationRequired205,
            Self::MnpiWall301,
            Self::VentureWall302,
            Self::MissingHumanToken304,
            Self::StaleAnchor502,
            Self::DigestMismatch505,
            Self::FrozenRecordMutation507,
        ];

        #[must_use]
        pub const fn as_str(self) -> &'static str {
            match self {
                Self::UndeclaredUnitBasisOrTz107 => "FMINE-REF-107",
                Self::OutsidePhysicalDomain109 => "FMINE-REF-109",
                Self::TemporalConeViolation110 => "FMINE-REF-110",
                Self::NoClaimInDomain201 => "FMINE-REF-201",
                Self::CalibrationRequired205 => "FMINE-REF-205",
                Self::MnpiWall301 => "FMINE-REF-301",
                Self::VentureWall302 => "FMINE-REF-302",
                Self::MissingHumanToken304 => "FMINE-REF-304",
                Self::StaleAnchor502 => "FMINE-REF-502",
                Self::DigestMismatch505 => "FMINE-REF-505",
                Self::FrozenRecordMutation507 => "FMINE-REF-507",
            }
        }

        #[must_use]
        pub const fn exit_code(self) -> u8 {
            match self {
                Self::UndeclaredUnitBasisOrTz107
                | Self::OutsidePhysicalDomain109
                | Self::TemporalConeViolation110
                | Self::NoClaimInDomain201
                | Self::CalibrationRequired205 => 3,
                Self::MnpiWall301 | Self::VentureWall302 | Self::MissingHumanToken304 => 7,
                Self::StaleAnchor502 | Self::DigestMismatch505 | Self::FrozenRecordMutation507 => 8,
            }
        }

        #[must_use]
        pub const fn summary(self) -> &'static str {
            match self {
                Self::UndeclaredUnitBasisOrTz107 => {
                    "Undeclared unit, basis, timezone, or identifier"
                }
                Self::OutsidePhysicalDomain109 => {
                    "Value outside valid physical/mathematical domain"
                }
                Self::TemporalConeViolation110 => "Temporal cone or causal order violation",
                Self::NoClaimInDomain201 => "No claim in domain",
                Self::CalibrationRequired205 => "Reference class or calibration required",
                Self::MnpiWall301 => "MNPI wall clearance required",
                Self::VentureWall302 => "Venture wall clearance required",
                Self::MissingHumanToken304 => "Human verification or attestation token required",
                Self::StaleAnchor502 => "Stale ledger anchor",
                Self::DigestMismatch505 => "Canonical digest or frame mismatch",
                Self::FrozenRecordMutation507 => {
                    "Attempted mutation of frozen content-addressed record"
                }
            }
        }

        #[must_use]
        pub fn parse(code: &str) -> Option<Self> {
            Self::ALL.into_iter().find(|c| c.as_str() == code)
        }
    }

    impl fmt::Display for RefusalCode {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.as_str())
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Refusal {
        pub code: &'static str,
        pub exit_code: u8,
        pub what: String,
        pub fix: &'static str,
    }

    impl Refusal {
        #[must_use]
        pub fn new(code: RefusalCode, detail: impl Into<String>) -> Self {
            let d = detail.into();
            let what = if d.is_empty() {
                code.summary().to_string()
            } else {
                format!("{}: {d}", code.summary())
            };
            Self {
                code: code.as_str(),
                exit_code: code.exit_code(),
                what,
                fix: "remediate per refusal detail",
            }
        }
    }

    impl fmt::Display for Refusal {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(
                f,
                "[{}] (exit {}): {} | Fix: {}",
                self.code, self.exit_code, self.what, self.fix
            )
        }
    }

    impl std::error::Error for Refusal {}
}

pub(crate) mod fmine_time {
    use std::cmp::Ordering;
    use std::collections::BTreeMap;
    use std::fmt;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum TimeEvidence {
        HostSynced,
        NtpBounded { max_skew_ms: u32 },
        OfflineUncertain,
    }

    #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct RecordTime {
        cell: String,
        seq: u64,
        wall_ns: i64,
        evidence: TimeEvidence,
    }

    impl RecordTime {
        #[must_use]
        pub fn new(
            cell: impl Into<String>,
            seq: u64,
            wall_ns: i64,
            evidence: TimeEvidence,
        ) -> Self {
            Self {
                cell: cell.into(),
                seq,
                wall_ns,
                evidence,
            }
        }

        #[must_use]
        pub fn cell(&self) -> &str {
            &self.cell
        }

        #[must_use]
        pub const fn seq(&self) -> u64 {
            self.seq
        }

        #[must_use]
        pub const fn wall_ns(&self) -> i64 {
            self.wall_ns
        }

        #[must_use]
        pub const fn evidence(&self) -> TimeEvidence {
            self.evidence
        }

        #[must_use]
        pub fn commit_order(&self, other: &Self) -> Option<Ordering> {
            if self.cell == other.cell {
                Some(self.seq.cmp(&other.seq))
            } else {
                None
            }
        }
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct AnchorError(pub String);

    impl fmt::Display for AnchorError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    impl std::error::Error for AnchorError {}

    #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct Anchor {
        marks: BTreeMap<String, u64>,
    }

    impl Anchor {
        pub fn new<C: Into<String>>(
            entries: impl IntoIterator<Item = (C, u64)>,
        ) -> Result<Self, AnchorError> {
            let mut marks = BTreeMap::new();
            for (c, seq) in entries {
                let key = c.into();
                if marks.insert(key.clone(), seq).is_some() {
                    return Err(AnchorError(format!("duplicate anchor cell '{key}'")));
                }
            }
            Ok(Self { marks })
        }

        #[must_use]
        pub fn mark(&self, cell: &str) -> Option<u64> {
            self.marks.get(cell).copied()
        }

        pub fn has_committed(&self, record: &RecordTime) -> Result<bool, AnchorError> {
            let Some(m) = self.mark(record.cell()) else {
                return Err(AnchorError(format!(
                    "anchor missing authority cell '{}'",
                    record.cell()
                )));
            };
            Ok(record.seq() <= m)
        }

        #[must_use]
        pub fn marks(&self) -> &BTreeMap<String, u64> {
            &self.marks
        }
    }
}

impl fmt::Display for MiningRepresentation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
