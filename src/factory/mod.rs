pub mod dialogue;
pub mod synthesizer;
pub mod materializer;
pub mod templates;

pub use dialogue::{analyze_dialogue_state, resolve_canonical_capabilities};
pub use synthesizer::synthesize_agent_proposal;
pub use materializer::materialize_factory_session;
pub use templates::{get_factory_templates, FactoryTemplate};
