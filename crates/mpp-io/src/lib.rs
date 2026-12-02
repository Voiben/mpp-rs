//! `mpp-io` — MS Project XML (MSPDI), JSON schema v2, and `.mpp` bridges.
//!
//! * `mspdi` — read/write MS Project XML (the open interchange format)
//! * `json`  — read/write the `.tiendo.json` schema v2
//! * `mpp`   — read `.mpp` via MPXJ (Java), write `.mpp` via pymppwriter (Python)
//! * `xml`   — dependency-free XML parser used by the MSPDI layer

pub mod json;
pub mod excel;
pub mod mpp;
pub mod mppspec;
pub mod mspdi;
pub mod xml;

pub use json::{from_json, load_any, to_json};
pub use mpp::{export_mpp, import_mpp, Bridge, MppWriter};
pub use mspdi::{export as export_mspdi, import as import_mspdi, ImportReport};
