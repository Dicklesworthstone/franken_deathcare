//! Section-12.4 [`Certificate`] (`FMT-CERT-1`, plan §12.4, §12.5, `INV-DET-1`, `ADR-LEDGER-03`).
//!
//! Hand-written, little-endian, versioned binary codec (`b"FDCT"`, `N = 1`, `N - 1 = 0` reader,
//! zero `serde`, `#![forbid(unsafe_code)]`) with strictly bounded allocation before any `Vec`
//! allocation.
//!
//! # Hard Invariants (`INV-DET-1`)
//! - No certificate may record [`DeterminismClass::ThreadVariant`]: validation and decoding
//!   unconditionally refuse **`FDCARE-REF-241` (`DeterminismClassInsufficient`, exit `3`)**.
//! - `output` is the canonical output digest, comparable across targets; `certificate_digest()`
//!   binds the build (`code_rev`, `toolchain`, `target`, `seed_plan`, `class`, `kernels`, `inputs`,
//!   `output`).
//! - `kernels` are strictly sorted and duplicate-free by `(id, closure_digest)` so any reordered
//!   or duplicated kernel list is refused.

use std::fmt;

use fdcare_core::ids::Digest32;
use fdcare_core::kernelctl::{DeterminismClass, KernelId};

/// Canonical magic bytes for `FMT-CERT-1` (`Certificate`, plan §12.4).
pub const FMT_CERT_MAGIC: [u8; 4] = *b"FDCT";

/// Current canonical `FMT-CERT-1` format version `N = 1` (`ADR-LEDGER-03`).
pub const FMT_CERT_VERSION: u16 = 1;

/// Previous canonical `FMT-CERT-1` format version `N - 1 = 0` accepted by readers (`ADR-LEDGER-03`).
pub const FMT_CERT_VERSION_PREV: u16 = 0;

/// Maximum input digests per [`Certificate`] (allocation bound, `ADR-LEDGER-03`).
pub const MAX_CERT_INPUTS: usize = 4_096;

/// Maximum kernel references per [`Certificate`] (allocation bound, `ADR-LEDGER-03`).
pub const MAX_CERT_KERNELS: usize = 1_024;

/// Maximum length in bytes of certificate string metadata (`code_rev`, `toolchain`, `target`, `seed_plan`).
pub const MAX_CERT_STR_LEN: usize = 256;

/// Domain tag for computing a canonical `FMT-CERT-1` [`Certificate::certificate_digest`].
const CERT_DIGEST_DOMAIN: &[u8] = b"FDCARE-FMT-CERT-1-DIGEST-V1\0";

// ============================================================================
// Refusals (`241 DeterminismClassInsufficient` and wire errors)
// ============================================================================

/// Typed refusal returned by `FMT-CERT-1` validation and binary decoding.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CertRefusal {
    /// `FDCARE-REF-241` (`DeterminismClassInsufficient`, exit `3`): `ThreadVariant` cannot be
    /// certified (`INV-DET-1`).
    DeterminismClassInsufficient { detail: String },
    /// Malformed `FMT-CERT-1` bytes, unsupported version, out-of-order kernels, or invalid field.
    MalformedCertificate { detail: String },
}

impl CertRefusal {
    /// Catalogue numeric refusal code where defined (`241` for determinism class).
    #[must_use]
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::DeterminismClassInsufficient { .. } => Some(241),
            Self::MalformedCertificate { .. } => None,
        }
    }

    /// CLI exit code (`3` for `241` / invalid format).
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::DeterminismClassInsufficient { .. } => 3,
            Self::MalformedCertificate { .. } => 8,
        }
    }

    /// Actionable catalogue fix hint (plan §12.5).
    #[must_use]
    pub const fn fix(&self) -> &'static str {
        match self {
            Self::DeterminismClassInsufficient { .. } => {
                "re-run in the required class, or use stored outputs"
            }
            Self::MalformedCertificate { .. } => "supply canonical FMT-CERT-1 v1 bytes",
        }
    }
}

impl fmt::Display for CertRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeterminismClassInsufficient { detail } => write!(
                f,
                "FDCARE-REF-241 DeterminismClassInsufficient (exit 3): {detail}; fix={}",
                self.fix()
            ),
            Self::MalformedCertificate { detail } => {
                write!(f, "FMT-CERT-1 malformed certificate: {detail}")
            }
        }
    }
}

impl std::error::Error for CertRefusal {}

// ============================================================================
// Normative §12.4 Certificate Types
// ============================================================================

macro_rules! define_cert_slug {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        pub struct $name(String);

        impl $name {
            /// Validate and construct a non-empty ASCII-printable certificate metadata slug.
            pub fn parse(raw: &str) -> Result<Self, CertRefusal> {
                let trimmed = raw.trim();
                if trimmed.is_empty() || trimmed.len() > MAX_CERT_STR_LEN {
                    return Err(CertRefusal::MalformedCertificate {
                        detail: format!(
                            "{} must be 1..={MAX_CERT_STR_LEN} bytes (got {})",
                            stringify!($name),
                            trimmed.len()
                        ),
                    });
                }
                if !trimmed
                    .bytes()
                    .all(|b| b.is_ascii_graphic() || b == b' ' || b == b'-' || b == b'_')
                {
                    return Err(CertRefusal::MalformedCertificate {
                        detail: format!(
                            "{} must contain only ASCII graphic characters",
                            stringify!($name)
                        ),
                    });
                }
                Ok(Self(trimmed.to_owned()))
            }

            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

define_cert_slug!(GitRev, "Git commit revision identifier bound into a [`Certificate`] (§12.4).");
define_cert_slug!(ToolchainId, "Pinned Rust toolchain identifier (`FD-RUST-00`, §12.4).");
define_cert_slug!(TargetTriple, "Target ISA/OS triple bound into a [`Certificate`] (§12.4).");
define_cert_slug!(SeedPlanId, "Registered Philox seed-plan identifier (§12.4).");

/// Reference to one registered kernel and its pinned closure digest inside a [`Certificate`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct KernelRef {
    pub id: KernelId,
    pub closure: Digest32,
}

impl KernelRef {
    /// Construct a validated kernel reference (rejects zero closure digest).
    pub fn new(id: KernelId, closure: Digest32) -> Result<Self, CertRefusal> {
        if is_zero_digest(closure) {
            return Err(CertRefusal::MalformedCertificate {
                detail: format!("KernelRef '{}' closure digest must be non-zero", id.as_str()),
            });
        }
        Ok(Self { id, closure })
    }
}

/// Canonical determinism & build certificate (`FMT-CERT-1`, plan §12.4).
///
/// `output` is the canonical output digest, comparable across targets; [`Self::certificate_digest`]
/// binds its build (`code_rev`, `toolchain`, `target`, `seed_plan`, `class`, `kernels`, `inputs`,
/// `output`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Certificate {
    pub inputs: Vec<Digest32>,
    pub code_rev: GitRev,
    pub toolchain: ToolchainId,
    pub target: TargetTriple,
    pub seed_plan: SeedPlanId,
    pub class: DeterminismClass,
    pub kernels: Vec<KernelRef>,
    pub output: Digest32,
}

impl Certificate {
    /// Validate all `FMT-CERT-1` and `INV-DET-1` invariants.
    pub fn validate(&self) -> Result<(), CertRefusal> {
        if !self.class.is_certifiable() {
            return Err(CertRefusal::DeterminismClassInsufficient {
                detail: "INV-DET-1: ThreadVariant is never certifiable in FMT-CERT-1".to_owned(),
            });
        }
        if self.inputs.len() > MAX_CERT_INPUTS {
            return Err(CertRefusal::MalformedCertificate {
                detail: format!(
                    "FMT-CERT-1 inputs len {} exceeds max {MAX_CERT_INPUTS}",
                    self.inputs.len()
                ),
            });
        }
        if self.kernels.len() > MAX_CERT_KERNELS {
            return Err(CertRefusal::MalformedCertificate {
                detail: format!(
                    "FMT-CERT-1 kernels len {} exceeds max {MAX_CERT_KERNELS}",
                    self.kernels.len()
                ),
            });
        }
        if is_zero_digest(self.output) {
            return Err(CertRefusal::MalformedCertificate {
                detail: "FMT-CERT-1 output digest must be non-zero".to_owned(),
            });
        }
        for (idx, d) in self.inputs.iter().enumerate() {
            if is_zero_digest(*d) {
                return Err(CertRefusal::MalformedCertificate {
                    detail: format!("FMT-CERT-1 inputs[{idx}] must be non-zero"),
                });
            }
        }
        let mut prev_kernel: Option<&KernelRef> = None;
        for k in &self.kernels {
            if is_zero_digest(k.closure) {
                return Err(CertRefusal::MalformedCertificate {
                    detail: format!(
                        "FMT-CERT-1 kernel '{}' closure digest must be non-zero",
                        k.id.as_str()
                    ),
                });
            }
            if let Some(prev) = prev_kernel
                && k <= prev
            {
                return Err(CertRefusal::MalformedCertificate {
                    detail: format!(
                        "FMT-CERT-1 kernels must be strictly sorted and unique ('{}' >= '{}')",
                        prev.id.as_str(),
                        k.id.as_str()
                    ),
                });
            }
            prev_kernel = Some(k);
        }
        Ok(())
    }

    /// Append canonical `FMT-CERT-1` little-endian binary bytes to `out`:
    /// `b"FDCT" || version(u16 LE) || inputs_len(u32 LE) || inputs[..]*32B ||
    ///  code_rev || toolchain || target || seed_plan || class_tag(u8) ||
    ///  kernels_len(u32 LE) || (kernel_id || closure(32B))* || output(32B)`.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), CertRefusal> {
        self.encode_with_version(FMT_CERT_VERSION, out)
    }

    /// Encode to a standalone canonical `FMT-CERT-1` byte vector.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, CertRefusal> {
        let mut out = Vec::with_capacity(256 + self.inputs.len() * 32 + self.kernels.len() * 48);
        self.encode_canonical(&mut out)?;
        Ok(out)
    }

    /// Encode using version `N - 1` (`0`) solely for N/N-1 backwards-compatibility testing.
    pub fn to_v0_bytes_for_compat_test(&self) -> Result<Vec<u8>, CertRefusal> {
        let mut out = Vec::with_capacity(256 + self.inputs.len() * 32 + self.kernels.len() * 48);
        self.encode_with_version(FMT_CERT_VERSION_PREV, &mut out)?;
        Ok(out)
    }

    fn encode_with_version(&self, version: u16, out: &mut Vec<u8>) -> Result<(), CertRefusal> {
        self.validate()?;
        let inputs_len =
            u32::try_from(self.inputs.len()).map_err(|_| CertRefusal::MalformedCertificate {
                detail: "inputs length exceeds u32::MAX".to_owned(),
            })?;
        let kernels_len =
            u32::try_from(self.kernels.len()).map_err(|_| CertRefusal::MalformedCertificate {
                detail: "kernels length exceeds u32::MAX".to_owned(),
            })?;

        out.extend_from_slice(&FMT_CERT_MAGIC);
        out.extend_from_slice(&version.to_le_bytes());
        out.extend_from_slice(&inputs_len.to_le_bytes());
        for d in &self.inputs {
            d.encode_canonical(out);
        }
        encode_str_le(self.code_rev.as_str(), out)?;
        encode_str_le(self.toolchain.as_str(), out)?;
        encode_str_le(self.target.as_str(), out)?;
        encode_str_le(self.seed_plan.as_str(), out)?;
        out.push(self.class as u8);
        out.extend_from_slice(&kernels_len.to_le_bytes());
        for k in &self.kernels {
            encode_str_le(k.id.as_str(), out)?;
            k.closure.encode_canonical(out);
        }
        self.output.encode_canonical(out);
        Ok(())
    }

    /// Decode canonical `FMT-CERT-1` bytes (accepting versions `N = 1` and `N - 1 = 0`),
    /// checking overflow and bounding every allocation BEFORE reading length-prefixed arrays.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, CertRefusal> {
        if input.len() < 10 || input[0..4] != FMT_CERT_MAGIC {
            return Err(CertRefusal::MalformedCertificate {
                detail: "invalid FMT-CERT-1 magic (expected FDCT)".to_owned(),
            });
        }
        let ver = u16::from_le_bytes([input[4], input[5]]);
        if ver != FMT_CERT_VERSION && ver != FMT_CERT_VERSION_PREV {
            return Err(CertRefusal::MalformedCertificate {
                detail: format!(
                    "unsupported FMT-CERT-1 version {ver} (supported: {FMT_CERT_VERSION_PREV}..={FMT_CERT_VERSION})"
                ),
            });
        }
        let (inputs_len_u32, mut rest) = decode_u32_le(&input[6..], "cert.inputs_len")?;
        let inputs_len =
            usize::try_from(inputs_len_u32).map_err(|_| CertRefusal::MalformedCertificate {
                detail: "cert.inputs_len overflows usize".to_owned(),
            })?;
        if inputs_len > MAX_CERT_INPUTS {
            return Err(CertRefusal::MalformedCertificate {
                detail: format!("cert.inputs_len {inputs_len} exceeds bound {MAX_CERT_INPUTS}"),
            });
        }
        let min_input_bytes =
            inputs_len
                .checked_mul(32)
                .ok_or_else(|| CertRefusal::MalformedCertificate {
                    detail: "cert.inputs byte size overflow".to_owned(),
                })?;
        if rest.len() < min_input_bytes {
            return Err(CertRefusal::MalformedCertificate {
                detail: format!(
                    "truncated FMT-CERT-1 inputs: need {min_input_bytes} bytes, got {}",
                    rest.len()
                ),
            });
        }
        let mut inputs = Vec::with_capacity(inputs_len);
        for _ in 0..inputs_len {
            let (d, next) = decode_digest32(rest, "cert.input")?;
            inputs.push(d);
            rest = next;
        }

        let (code_rev_s, rest) = decode_str_le(rest, "cert.code_rev")?;
        let code_rev = GitRev::parse(&code_rev_s)?;
        let (toolchain_s, rest) = decode_str_le(rest, "cert.toolchain")?;
        let toolchain = ToolchainId::parse(&toolchain_s)?;
        let (target_s, rest) = decode_str_le(rest, "cert.target")?;
        let target = TargetTriple::parse(&target_s)?;
        let (seed_plan_s, rest) = decode_str_le(rest, "cert.seed_plan")?;
        let seed_plan = SeedPlanId::parse(&seed_plan_s)?;

        let (class_tag, rest) = decode_u8(rest, "cert.class")?;
        let class = match class_tag {
            0 => DeterminismClass::Exact,
            1 => DeterminismClass::BitwisePortable,
            2 => DeterminismClass::DeterministicPerIsa,
            3 => {
                return Err(CertRefusal::DeterminismClassInsufficient {
                    detail: "INV-DET-1: ThreadVariant is never certifiable in FMT-CERT-1"
                        .to_owned(),
                });
            }
            other => {
                return Err(CertRefusal::MalformedCertificate {
                    detail: format!("unknown DeterminismClass tag {other}"),
                });
            }
        };

        let (kernels_len_u32, mut rest) = decode_u32_le(rest, "cert.kernels_len")?;
        let kernels_len =
            usize::try_from(kernels_len_u32).map_err(|_| CertRefusal::MalformedCertificate {
                detail: "cert.kernels_len overflows usize".to_owned(),
            })?;
        if kernels_len > MAX_CERT_KERNELS {
            return Err(CertRefusal::MalformedCertificate {
                detail: format!("cert.kernels_len {kernels_len} exceeds bound {MAX_CERT_KERNELS}"),
            });
        }
        // Minimum per KernelRef: 4B len + 1B id + 32B closure = 37B.
        let min_kernel_bytes =
            kernels_len
                .checked_mul(37)
                .ok_or_else(|| CertRefusal::MalformedCertificate {
                    detail: "cert.kernels byte size overflow".to_owned(),
                })?;
        if rest.len() < min_kernel_bytes {
            return Err(CertRefusal::MalformedCertificate {
                detail: format!(
                    "truncated FMT-CERT-1 kernels: need >= {min_kernel_bytes} bytes, got {}",
                    rest.len()
                ),
            });
        }
        let mut kernels = Vec::with_capacity(kernels_len);
        for _ in 0..kernels_len {
            let (id_s, next) = decode_str_le(rest, "cert.kernel.id")?;
            let id = KernelId::parse(&id_s).map_err(|e| CertRefusal::MalformedCertificate {
                detail: format!("invalid cert kernel id: {e}"),
            })?;
            let (closure, next) = decode_digest32(next, "cert.kernel.closure")?;
            kernels.push(KernelRef::new(id, closure)?);
            rest = next;
        }

        let (output, rest) = decode_digest32(rest, "cert.output")?;
        if !rest.is_empty() {
            return Err(CertRefusal::MalformedCertificate {
                detail: format!("trailing {} byte(s) after FMT-CERT-1 payload", rest.len()),
            });
        }

        let cert = Self {
            inputs,
            code_rev,
            toolchain,
            target,
            seed_plan,
            class,
            kernels,
            output,
        };
        cert.validate()?;
        Ok(cert)
    }

    /// Compute the domain-separated BLAKE3 certificate digest binding build + output (§12.4).
    pub fn certificate_digest(&self) -> Result<Digest32, CertRefusal> {
        let bytes = self.to_canonical_bytes()?;
        let mut preimage = Vec::with_capacity(CERT_DIGEST_DOMAIN.len() + bytes.len());
        preimage.extend_from_slice(CERT_DIGEST_DOMAIN);
        preimage.extend_from_slice(&bytes);
        Ok(Digest32::blake3(&preimage))
    }
}

// ============================================================================
// Internal Little-Endian Decode Helpers (Zero Panic, Bounded)
// ============================================================================

fn is_zero_digest(d: Digest32) -> bool {
    d.as_bytes().iter().all(|&b| b == 0)
}

fn encode_str_le(s: &str, out: &mut Vec<u8>) -> Result<(), CertRefusal> {
    if s.len() > MAX_CERT_STR_LEN {
        return Err(CertRefusal::MalformedCertificate {
            detail: format!("string length {} exceeds max {MAX_CERT_STR_LEN}", s.len()),
        });
    }
    let len = u32::try_from(s.len()).map_err(|_| CertRefusal::MalformedCertificate {
        detail: "string length exceeds u32::MAX".to_owned(),
    })?;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

fn decode_u8<'a>(input: &'a [u8], field: &str) -> Result<(u8, &'a [u8]), CertRefusal> {
    let Some((&first, rest)) = input.split_first() else {
        return Err(CertRefusal::MalformedCertificate {
            detail: format!("truncated u8 field '{field}'"),
        });
    };
    Ok((first, rest))
}

fn decode_u32_le<'a>(input: &'a [u8], field: &str) -> Result<(u32, &'a [u8]), CertRefusal> {
    if input.len() < 4 {
        return Err(CertRefusal::MalformedCertificate {
            detail: format!("truncated u32 field '{field}'"),
        });
    }
    let v = u32::from_le_bytes([input[0], input[1], input[2], input[3]]);
    Ok((v, &input[4..]))
}

fn decode_digest32<'a>(input: &'a [u8], field: &str) -> Result<(Digest32, &'a [u8]), CertRefusal> {
    if input.len() < 32 {
        return Err(CertRefusal::MalformedCertificate {
            detail: format!("truncated Digest32 field '{field}'"),
        });
    }
    let mut raw = [0u8; 32];
    raw.copy_from_slice(&input[0..32]);
    Ok((Digest32::from_bytes(raw), &input[32..]))
}

fn decode_str_le<'a>(input: &'a [u8], field: &str) -> Result<(String, &'a [u8]), CertRefusal> {
    let (len_u32, rest) = decode_u32_le(input, field)?;
    let len = usize::try_from(len_u32).map_err(|_| CertRefusal::MalformedCertificate {
        detail: format!("string len overflow for '{field}'"),
    })?;
    if len > MAX_CERT_STR_LEN {
        return Err(CertRefusal::MalformedCertificate {
            detail: format!("string len {len} exceeds bound {MAX_CERT_STR_LEN} for '{field}'"),
        });
    }
    if rest.len() < len {
        return Err(CertRefusal::MalformedCertificate {
            detail: format!(
                "truncated string '{field}': need {len} bytes, got {}",
                rest.len()
            ),
        });
    }
    let s = std::str::from_utf8(&rest[..len])
        .map_err(|e| CertRefusal::MalformedCertificate {
            detail: format!("invalid UTF-8 in '{field}': {e}"),
        })?
        .to_owned();
    Ok((s, &rest[len..]))
}

// ============================================================================
// Unit Tests (`unit:fdcare-ledger::cert`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_cert() -> Certificate {
        Certificate {
            inputs: vec![Digest32::blake3(b"cert-input-0")],
            code_rev: GitRev::parse("89ecc20").expect("rev"),
            toolchain: ToolchainId::parse("nightly-2026-08-31").expect("tc"),
            target: TargetTriple::parse("x86_64-unknown-linux-gnu").expect("target"),
            seed_plan: SeedPlanId::parse("seed-plan-m0-v1").expect("seed_plan"),
            class: DeterminismClass::BitwisePortable,
            kernels: vec![
                KernelRef::new(
                    KernelId::parse("kern.custody.exact").expect("k1"),
                    Digest32::blake3(b"closure-1"),
                )
                .expect("kr1"),
                KernelRef::new(
                    KernelId::parse("kern.des.queue").expect("k2"),
                    Digest32::blake3(b"closure-2"),
                )
                .expect("kr2"),
            ],
            output: Digest32::blake3(b"cert-output-0"),
        }
    }

    #[test]
    fn cert_v1_and_n_minus_1_v0_roundtrip_and_refuse_unknown_version_and_thread_variant() {
        let cert = sample_cert();
        let v1 = cert.to_canonical_bytes().expect("encode v1");
        assert_eq!(&v1[0..4], b"FDCT");
        assert_eq!(Certificate::decode_canonical(&v1).expect("decode v1"), cert);

        // N-1 (version 0) compat vector decodes cleanly.
        let v0 = cert.to_v0_bytes_for_compat_test().expect("encode v0");
        assert_eq!(u16::from_le_bytes([v0[4], v0[5]]), FMT_CERT_VERSION_PREV);
        assert_eq!(Certificate::decode_canonical(&v0).expect("decode v0"), cert);

        // Unknown version N+1 (= 2) refused.
        let mut v2 = v1.clone();
        v2[4..6].copy_from_slice(&2_u16.to_le_bytes());
        assert!(Certificate::decode_canonical(&v2).is_err());

        // Single trailing byte refused.
        let mut trailing = v1.clone();
        trailing.push(0x00);
        assert!(Certificate::decode_canonical(&trailing).is_err());

        // ThreadVariant refused with 241 DeterminismClassInsufficient (INV-DET-1).
        let mut tv = cert.clone();
        tv.class = DeterminismClass::ThreadVariant;
        let err = tv.to_canonical_bytes().expect_err("ThreadVariant refused");
        assert_eq!(err.refusal_code(), Some(241));
        assert_eq!(err.exit_code(), 3);

        // Reordered kernels refused.
        let mut reordered = cert;
        reordered.kernels.reverse();
        assert!(reordered.to_canonical_bytes().is_err());
    }

    #[test]
    fn cert_oversized_length_bomb_refused_without_allocating() {
        let mut bomb = Vec::new();
        bomb.extend_from_slice(&FMT_CERT_MAGIC);
        bomb.extend_from_slice(&FMT_CERT_VERSION.to_le_bytes());
        bomb.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(Certificate::decode_canonical(&bomb).is_err());
    }
}
