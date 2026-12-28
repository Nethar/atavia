//! Pomůcky k dalšímu pátrání po předcích: kde hledat osobu online (matriky
//! archivů, rodopisné servery) a později přehled toho, co v rodokmenu chybí.

pub mod evidence;
pub mod gaps;
pub mod news;
pub mod online;
pub mod unverified;

pub use evidence::{Evidence, EvidenceFact, EvidenceState, PersonEvidence, UnionEvidence};
pub use gaps::{GenerationStat, LineEnd, SourceGap, TreeGaps};
pub use news::{News, NewsSummary, Snapshot};
pub use online::{Archive, OnlineLink, OnlineSearch, RegisterEvent, RegisterPlace};
pub use unverified::UnverifiedEvent;
