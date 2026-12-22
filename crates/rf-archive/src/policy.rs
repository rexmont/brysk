//! Centralized extraction security policy and limit tracking.

use std::fmt;
use std::path::Path;
use std::time::{Duration, Instant};

/// Configurable limits enforced during archive extraction.
///
/// Defaults are conservative enough to block common ZIP bombs while allowing
/// normal archives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractionPolicy {
    /// Maximum compressed archive size in bytes.
    pub max_archive_size: u64,
    /// Maximum cumulative extracted size across the whole operation.
    pub max_total_extracted_size: u64,
    /// Maximum size allowed for a single extracted file.
    pub max_single_file_size: u64,
    /// Maximum number of archive entries allowed.
    pub max_file_count: u64,
    /// Maximum permitted compression ratio (uncompressed / compressed).
    pub max_compression_ratio: u64,
    /// Maximum archive nesting depth if recursive extraction is supported.
    pub max_nesting_depth: u32,
    /// Maximum allowed extraction duration.
    pub max_extraction_time: Duration,
}

impl Default for ExtractionPolicy {
    fn default() -> Self {
        Self {
            max_archive_size: 2 * 1024 * 1024 * 1024,              // 2 GB
            max_total_extracted_size: 10 * 1024 * 1024 * 1024,      // 10 GB
            max_single_file_size: 2 * 1024 * 1024 * 1024,          // 2 GB
            max_file_count: 100_000,
            max_compression_ratio: 1000,
            max_nesting_depth: 3,
            max_extraction_time: Duration::from_secs(10 * 60),
        }
    }
}

impl ExtractionPolicy {
    /// A policy with no practical limits (for trusted internal uses/tests that opt in).
    pub fn unlimited() -> Self {
        Self {
            max_archive_size: u64::MAX,
            max_total_extracted_size: u64::MAX,
            max_single_file_size: u64::MAX,
            max_file_count: u64::MAX,
            max_compression_ratio: u64::MAX,
            max_nesting_depth: u32::MAX,
            max_extraction_time: Duration::from_secs(u64::MAX / 2),
        }
    }

    pub fn validate_archive_size(&self, bytes: u64) -> Result<(), ExtractionError> {
        if bytes > self.max_archive_size {
            return Err(ExtractionError::ArchiveTooLarge { size: bytes, limit: self.max_archive_size });
        }
        Ok(())
    }

    pub fn validate_entry_count(&self, count: u64) -> Result<(), ExtractionError> {
        if count > self.max_file_count {
            return Err(ExtractionError::TooManyEntries { count, limit: self.max_file_count });
        }
        Ok(())
    }

    pub fn validate_total_declared_size(&self, bytes: u64) -> Result<(), ExtractionError> {
        if bytes > self.max_total_extracted_size {
            return Err(ExtractionError::TotalSizeExceeded { size: bytes, limit: self.max_total_extracted_size });
        }
        Ok(())
    }

    pub fn validate_single_declared_size(&self, bytes: u64, entry: &str) -> Result<(), ExtractionError> {
        if bytes > self.max_single_file_size {
            return Err(ExtractionError::FileTooLarge { entry: entry.to_string(), size: bytes, limit: self.max_single_file_size });
        }
        Ok(())
    }

    pub fn validate_compression_ratio(&self, compressed: u64, uncompressed: u64, entry: &str) -> Result<(), ExtractionError> {
        if compressed == 0 {
            // A non-empty output from a zero-byte compressed stream is suspicious.
            if uncompressed > 1024 * 1024 {
                return Err(ExtractionError::SuspiciousCompressionRatio {
                    entry: entry.to_string(),
                    compressed,
                    uncompressed,
                    ratio: u64::MAX,
                    limit: self.max_compression_ratio,
                });
            }
            return Ok(());
        }
        let ratio = uncompressed / compressed;
        if ratio > self.max_compression_ratio {
            // Avoid false positives on small/highly-compressible legitimate files.
            // Enforce when the declared output is meaningfully large, or ratio is extreme.
            if uncompressed >= 8 * 1024 * 1024 || ratio > self.max_compression_ratio.saturating_mul(10) {
                return Err(ExtractionError::SuspiciousCompressionRatio {
                    entry: entry.to_string(),
                    compressed,
                    uncompressed,
                    ratio,
                    limit: self.max_compression_ratio,
                });
            }
        }
        Ok(())
    }
}

/// Structured extraction security/operational errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtractionError {
    ArchiveTooLarge { size: u64, limit: u64 },
    TotalSizeExceeded { size: u64, limit: u64 },
    FileTooLarge { entry: String, size: u64, limit: u64 },
    TooManyEntries { count: u64, limit: u64 },
    SuspiciousCompressionRatio { entry: String, compressed: u64, uncompressed: u64, ratio: u64, limit: u64 },
    InvalidArchive(String),
    PathTraversal(String),
    Timeout { limit: Duration },
    NestingTooDeep { depth: u32, limit: u32 },
}

impl fmt::Display for ExtractionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ArchiveTooLarge { size, limit } => write!(f, "Archive exceeds maximum compressed size ({} > {} bytes)", size, limit),
            Self::TotalSizeExceeded { size, limit } => write!(f, "Total extracted size exceeds the configured limit ({} > {} bytes)", size, limit),
            Self::FileTooLarge { entry, size, limit } => write!(f, "File exceeds maximum allowed size: {} ({} > {} bytes)", entry, size, limit),
            Self::TooManyEntries { count, limit } => write!(f, "Archive contains too many entries ({} > {})", count, limit),
            Self::SuspiciousCompressionRatio { entry, ratio, limit, .. } => write!(f, "Suspicious compression ratio detected for {} ({}:1 > {}:1)", entry, ratio, limit),
            Self::InvalidArchive(msg) => write!(f, "Invalid archive structure: {msg}"),
            Self::PathTraversal(entry) => write!(f, "Path traversal attempt detected: {entry}"),
            Self::Timeout { limit } => write!(f, "Extraction timed out after {:?}", limit),
            Self::NestingTooDeep { depth, limit } => write!(f, "Archive nesting depth exceeded ({} > {})", depth, limit),
        }
    }
}

impl std::error::Error for ExtractionError {}

/// Live tracker enforcing policy during extraction.
#[derive(Debug, Clone)]
pub struct LimitTracker {
    policy: ExtractionPolicy,
    started: Instant,
    total_written: u64,
    files_seen: u64,
}

impl LimitTracker {
    pub fn new(policy: ExtractionPolicy) -> Self {
        Self { policy, started: Instant::now(), total_written: 0, files_seen: 0 }
    }

    pub fn policy(&self) -> &ExtractionPolicy {
        &self.policy
    }

    pub fn check_timeout(&self) -> Result<(), ExtractionError> {
        if self.started.elapsed() > self.policy.max_extraction_time {
            return Err(ExtractionError::Timeout { limit: self.policy.max_extraction_time });
        }
        Ok(())
    }

    pub fn begin_entry(&mut self, declared_size: Option<u64>, entry: &str) -> Result<(), ExtractionError> {
        self.check_timeout()?;
        self.files_seen = self.files_seen.saturating_add(1);
        if self.files_seen > self.policy.max_file_count {
            return Err(ExtractionError::TooManyEntries { count: self.files_seen, limit: self.policy.max_file_count });
        }
        if let Some(size) = declared_size {
            self.policy.validate_single_declared_size(size, entry)?;
            let projected = self.total_written.saturating_add(size);
            if projected > self.policy.max_total_extracted_size {
                return Err(ExtractionError::TotalSizeExceeded { size: projected, limit: self.policy.max_total_extracted_size });
            }
        }
        Ok(())
    }

    /// Record `n` decompressed bytes written for the current entry. Returns error when limits exceeded.
    pub fn record_bytes(&mut self, n: u64, entry_total: u64, entry: &str) -> Result<(), ExtractionError> {
        // timeout checked periodically by caller; check size every time
        let new_entry_total = entry_total.saturating_add(n);
        if new_entry_total > self.policy.max_single_file_size {
            return Err(ExtractionError::FileTooLarge { entry: entry.to_string(), size: new_entry_total, limit: self.policy.max_single_file_size });
        }
        let new_total = self.total_written.saturating_add(n);
        if new_total > self.policy.max_total_extracted_size {
            return Err(ExtractionError::TotalSizeExceeded { size: new_total, limit: self.policy.max_total_extracted_size });
        }
        self.total_written = new_total;
        Ok(())
    }

    pub fn check_global_ratio(&self, compressed_total: u64) -> Result<(), ExtractionError> {
        self.policy.validate_compression_ratio(compressed_total, self.total_written, "archive")
    }

    pub fn total_written(&self) -> u64 {
        self.total_written
    }
}

/// Inspect archive metadata before extraction.
pub fn inspect_metadata(
    policy: &ExtractionPolicy,
    archive_size: u64,
    entries: &[super::ArchiveEntry],
) -> Result<(), ExtractionError> {
    policy.validate_archive_size(archive_size)?;
    policy.validate_entry_count(entries.len() as u64)?;
    let mut total: u64 = 0;
    let mut total_packed: u64 = 0;
    for e in entries {
        if e.is_dir {
            continue;
        }
        policy.validate_single_declared_size(e.size, &e.path)?;
        total = total.saturating_add(e.size);
        total_packed = total_packed.saturating_add(e.packed);
        if e.packed > 0 {
            policy.validate_compression_ratio(e.packed, e.size, &e.path)?;
        }
    }
    policy.validate_total_declared_size(total)?;
    if total_packed > 0 {
        policy.validate_compression_ratio(total_packed, total, "archive")?;
    }
    Ok(())
}
