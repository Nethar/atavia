//! Pomůcky k dalšímu pátrání po předcích: kde hledat osobu online (matriky
//! archivů, rodopisné servery) a později přehled toho, co v rodokmenu chybí.

pub mod coverage;
pub mod evidence;
pub mod gaps;
pub mod online;
pub mod unverified;

pub use coverage::Coverage;
pub use evidence::{Evidence, EvidenceFact, EvidenceState, PersonEvidence, UnionEvidence};
pub use gaps::{GenerationStat, LineEnd, SourceGap, TreeGaps};
pub use online::{Archive, OnlineLink, OnlineSearch, RegisterEvent, RegisterPlace};
pub use unverified::UnverifiedEvent;
