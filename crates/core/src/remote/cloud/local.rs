//! Hosted-cloud local state, stubbed out.
//!
//! The fork deleted the hosted-cloud runtime; upstream's `local.rs` carried
//! connection parsing, server selection and the key-escrow registry. Only
//! the escrow seam is referenced by the surviving code (`src/android.rs`
//! installs a Block Store escrow at start), so the trait and its setter are
//! kept here with no registry behind them: nothing ever reads an escrow
//! back, because nothing sealed needs unlocking without the vault.

/// A place a sealed object's key can be kept on this device.
pub trait Escrow: Send + Sync {
    fn get(&self, service: &str, account: &str) -> Option<String>;
    fn put(&self, service: &str, account: &str, text: &str) -> bool;
    /// Whether a copy put now is end-to-end encrypted by the system.
    fn available(&self) -> bool {
        true
    }
}

/// The platform's [`Escrow`] (the Android app sets Block Store's at start).
/// Kept for shape; the boxed escrow is dropped, never stored.
pub fn set_escrow(_e: Box<dyn Escrow>) {}
