//! The browser edition of `fdcare-runtime`.
//!
//! The project's runtime crate schedules work on native threads through `asupersync`, which has no
//! WASI build. A browser tab runs one command at a time on one thread, so this edition keeps the
//! same public names and calls the kernels directly. The ledger store and the atlas reader are the
//! project's own source files.

#![forbid(unsafe_code)]

#[path = "../../../../crates/fdcare-runtime/src/atlas.rs"]
pub mod atlas;

/// The project's `filesystem.rs`, prepared by `build.rs`.
pub mod filesystem {
    include!(concat!(env!("OUT_DIR"), "/filesystem.rs"));
}

pub mod regions {
    use fdcare_core::kernelctl::{
        DeterminismClass, KernelCtl, KernelCtlRefusal, NeverCancelProbe, PhiloxKey,
        RegisteredKernel, WorkBudget,
    };
    use fdcare_core::time::DcInstant;

    /// Refusal to enter a registered exact kernel.
    #[derive(Debug)]
    pub struct KernelReadRefusal(KernelCtlRefusal);

    impl KernelReadRefusal {
        #[must_use]
        pub fn code(&self) -> u16 {
            self.0.refusal_code().unwrap_or(241)
        }
    }

    impl std::fmt::Display for KernelReadRefusal {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            self.0.fmt(f)
        }
    }

    impl std::error::Error for KernelReadRefusal {}

    /// Runs a registered `Exact` kernel under the same admission rule and work bound as the native
    /// runtime. Nothing can cancel it: the tab that asked is the thread that runs it.
    pub fn run_exact_read<T>(
        kernel: RegisteredKernel,
        now: DcInstant,
        max_steps: u64,
        read: impl FnOnce(&mut KernelCtl<'_>) -> T,
    ) -> Result<T, KernelReadRefusal> {
        kernel
            .require_class(DeterminismClass::Exact)
            .map_err(KernelReadRefusal)?;
        let mut ctl = KernelCtl::new(
            kernel,
            PhiloxKey::from_sealer_bytes([0; 32]),
            now,
            WorkBudget::new(max_steps),
            &NeverCancelProbe,
        );
        Ok(read(&mut ctl))
    }
}

mod tab {
    use std::fs::{File, TryLockError};

    /// Names the store's temporary files, which native processes keep apart by process id.
    pub(crate) const PROCESS_ID: u32 = 1;

    /// The store lives in this tab's memory and no other process can open it, so there is no
    /// writer to fence out.
    pub(crate) fn try_lock(_file: &File) -> Result<(), TryLockError> {
        Ok(())
    }

    pub(crate) fn unlock(_file: &File) -> std::io::Result<()> {
        Ok(())
    }
}
