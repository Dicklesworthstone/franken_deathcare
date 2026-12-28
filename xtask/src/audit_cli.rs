//! Command selection and evidence files for the two human-input audits.
//! Running a single negative control never validates a supplied record.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub(super) enum Request<'a> {
    Help,
    Negative(&'a str),
    Check(Check),
}

pub(super) struct Check {
    pub input: PathBuf,
    pub cas: Option<PathBuf>,
    pub witness: Option<PathBuf>,
    log: Option<PathBuf>,
    pub prep_check: bool,
    pub run_negatives: bool,
    pub json: bool,
}

#[derive(Clone, Copy)]
pub(super) enum Audit {
    Day1,
    Pool,
}

impl Audit {
    pub fn parse<'a>(self, args: &'a [String], root: &Path) -> Result<Request<'a>, String> {
        let (input_flag, default) = match self {
            Self::Day1 => ("--manifest", crate::day1_manifest::DEFAULT_MANIFEST_REL),
            Self::Pool => ("--file", crate::pool_read::DEFAULT_TEMPLATE_REL),
        };
        let mut check = Check {
            input: root.join(default),
            cas: match self {
                Self::Day1 => Some(root.join(crate::day1_manifest::DEFAULT_CAS_REL)),
                Self::Pool => None,
            },
            witness: None,
            log: None,
            prep_check: false,
            run_negatives: false,
            json: false,
        };
        let mut control = None;
        let mut seen = BTreeSet::new();
        let mut words = args.iter().map(String::as_str);
        while let Some(flag) = words.next() {
            if !seen.insert(flag) {
                return Err(format!("repeated option '{flag}'"));
            }
            let mut value = || {
                words
                    .next()
                    .filter(|s| !s.trim().is_empty() && !s.starts_with('-'))
                    .ok_or_else(|| format!("{flag} requires a value"))
            };
            match flag {
                "--help" | "-h" if args.len() == 1 => return Ok(Request::Help),
                "--help" | "-h" => return Err("request help on its own".into()),
                "--json" => check.json = true,
                "--negative" => control = Some(value()?),
                "--prep-check" => check.prep_check = true,
                "--run-negatives" => check.run_negatives = true,
                "--cas" => check.cas = Some(root.join(value()?)),
                "--witness" if matches!(self, Self::Day1) => {
                    check.witness = Some(root.join(value()?));
                }
                "--log" => check.log = Some(root.join(value()?)),
                _ if flag == input_flag => check.input = root.join(value()?),
                _ => return Err(format!("unknown option '{flag}'")),
            }
        }
        if let Some(case) = control {
            if let Some(flag) = seen
                .into_iter()
                .find(|f| !matches!(*f, "--negative" | "--json"))
            {
                return Err(format!(
                    "--negative runs one control and cannot be combined with {flag}"
                ));
            }
            return Ok(Request::Negative(case));
        }
        // Even a missing input must not turn into a file of audit results.
        if check
            .log
            .as_deref()
            .is_some_and(|path| check.is_input(path))
        {
            return Err("--log must be distinct from the audit inputs".into());
        }
        Ok(Request::Check(check))
    }
}

impl Check {
    fn is_input(&self, path: &Path) -> bool {
        path.starts_with(&self.input)
            || self.cas.as_ref().is_some_and(|dir| path.starts_with(dir))
            || self.witness.as_ref().is_some_and(|p| path.starts_with(p))
    }

    /// An explicit path belongs to this invocation or the write fails. Keep
    /// the conventional default for the first run and retain later runs beside it.
    pub fn write_log(&self, root: &Path, default: &str, body: &str) -> Result<PathBuf, String> {
        let default = root.join(default);
        let first = self.log.as_ref().unwrap_or(&default);
        if let Some(parent) = first.parent() {
            if self.is_input(parent) {
                return Err("log directory must be distinct from the audit inputs".into());
            }
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create log directory '{}': {e}", parent.display()))?;
        }
        for n in 0_u64.. {
            let path = if n == 0 {
                first.clone()
            } else {
                default.with_extension(format!("{}-{n}.jsonl", std::process::id()))
            };
            if self.is_input(&path) {
                continue;
            }
            match File::create_new(&path) {
                Ok(mut file) => {
                    file.write_all(body.as_bytes())
                        .and_then(|()| file.sync_all())
                        .map_err(|e| format!("cannot write log '{}': {e}", path.display()))?;
                    return Ok(path);
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists && self.log.is_none() => {}
                Err(e) => {
                    return Err(format!(
                        "cannot create log '{}': {e}. Use a fresh --log path",
                        path.display()
                    ));
                }
            }
        }
        Err("no free audit log name".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_cli_resolves_only_the_selected_audits_inputs() {
        let root = Path::new("workspace");
        let Request::Check(day) = Audit::Day1.parse(&[], root).unwrap() else {
            panic!("default must check the manifest");
        };
        assert_eq!(
            day.input,
            root.join(crate::day1_manifest::DEFAULT_MANIFEST_REL)
        );
        assert_eq!(
            day.cas,
            Some(root.join(crate::day1_manifest::DEFAULT_CAS_REL))
        );
        assert!(day.witness.is_none() && day.log.is_none());
        assert!(!day.prep_check && !day.run_negatives && !day.json);
        let Request::Check(pool) = Audit::Pool.parse(&[], root).unwrap() else {
            panic!("default must check the curator record");
        };
        assert_eq!(
            pool.input,
            root.join(crate::pool_read::DEFAULT_TEMPLATE_REL)
        );
        assert!(pool.cas.is_none() && pool.witness.is_none());

        let args = [
            "--manifest",
            "m",
            "--witness",
            "w",
            "--cas",
            "c",
            "--log",
            "l",
            "--prep-check",
            "--json",
            "--run-negatives",
        ]
        .map(String::from);
        assert!(Audit::Pool.parse(&args, root).is_err());
        let Request::Check(day) = Audit::Day1.parse(&args, root).unwrap() else {
            panic!("requested a full check with controls");
        };
        assert_eq!(day.input, root.join("m"));
        assert_eq!(day.witness, Some(root.join("w")));
        assert_eq!(day.cas, Some(root.join("c")));
        assert_eq!(day.log, Some(root.join("l")));
        assert!(day.prep_check && day.run_negatives && day.json);
    }

    #[test]
    fn audit_cli_help_does_not_mask_a_check() {
        for audit in [Audit::Day1, Audit::Pool] {
            for flag in ["--help", "-h"] {
                assert!(matches!(
                    audit.parse(&[flag.into()], Path::new(".")),
                    Ok(Request::Help)
                ));
                for args in [[flag, "--prep-check"], ["--run-negatives", flag]] {
                    assert!(
                        audit
                            .parse(&args.map(String::from), Path::new("."))
                            .is_err()
                    );
                }
            }
        }
    }
}
