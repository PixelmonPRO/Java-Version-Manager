use std::{
    io::{self, Read},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

/// Current work on one approved Java archive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InstallStage {
    /// Bytes received from the archive source.
    Download {
        /// Number of bytes actually read, before checksum verification.
        received: u64,
        /// Size of the decoded response when the source can supply it.
        total: Option<u64>,
    },
    /// Checking the archive's SHA-256 digest.
    Verify,
    /// Extracting the verified ZIP.
    Extract,
    /// Preparing and installing the extracted runtime.
    Install,
}

/// A snapshot handle shared by a single installation and its observers.
/// Create a fresh handle for each operation and keep a clone for polling.
#[derive(Clone, Debug)]
pub struct InstallProgress(Arc<Mutex<InstallStage>>);

impl Default for InstallProgress {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(InstallStage::Download {
            received: 0,
            total: None,
        })))
    }
}

impl InstallProgress {
    fn current(&self) -> MutexGuard<'_, InstallStage> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Last reported stage, including the stage reached on failure.
    #[must_use]
    pub fn stage(&self) -> InstallStage {
        *self.current()
    }

    pub(super) fn report(&self, stage: InstallStage) {
        *self.current() = stage;
    }

    pub(super) fn track(&self, input: impl Read, total: Option<u64>) -> impl Read {
        Download {
            input,
            received: 0,
            total: total.filter(|&size| size > 0),
            progress: self,
        }
    }
}

struct Download<'a, R> {
    input: R,
    received: u64,
    total: Option<u64>,
    progress: &'a InstallProgress,
}

impl<R: Read> Read for Download<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.input.read(buffer)?;
        self.received = self
            .received
            .saturating_add(u64::try_from(count).map_err(io::Error::other)?);
        self.total = self.total.filter(|&size| self.received <= size);
        self.progress.report(InstallStage::Download {
            received: self.received,
            total: self.total,
        });
        Ok(count)
    }
}

#[test]
fn observers_see_cumulative_short_reads_and_no_extra_bytes_at_eof() -> io::Result<()> {
    let progress = InstallProgress::default();
    let observer = progress.clone();
    let mut download = progress.track(b"abc".as_slice().chain(b"de".as_slice()), Some(5));
    let mut buffer = [0; 32];
    assert_eq!(
        observer.stage(),
        InstallStage::Download {
            received: 0,
            total: None
        }
    );
    for (read, total) in [(3, 3), (2, 5), (0, 5)] {
        assert_eq!(download.read(&mut buffer)?, read);
        assert_eq!(
            observer.stage(),
            InstallStage::Download {
                received: total,
                total: Some(5)
            }
        );
    }
    Ok(())
}

#[test]
fn missing_or_inconsistent_length_never_becomes_a_percentage() -> io::Result<()> {
    for total in [None, Some(0), Some(2)] {
        let progress = InstallProgress::default();
        io::copy(
            &mut progress.track(b"abc".as_slice(), total),
            &mut io::sink(),
        )?;
        assert_eq!(
            progress.stage(),
            InstallStage::Download {
                received: 3,
                total: None
            }
        );
    }
    Ok(())
}
