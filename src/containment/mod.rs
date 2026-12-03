pub mod discovery;
pub mod governance;
pub mod invariant;
pub mod verifier;

pub use discovery::ProjectCapabilityDiscovery;
pub use invariant::{ConstraintIr, InvariantEnforcement, ProjectInvariant};
pub use verifier::{EvidenceAttestation, IndependentVerifier};
