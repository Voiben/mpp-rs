//! `mpp-core` — project model, working calendar and Critical Path Method engine.
//!
//! Pure Rust, no external dependencies beyond serde for the JSON schema.

pub mod calendar;
pub mod cpm;
pub mod date;
pub mod model;
pub mod report;
pub mod validate;

pub use calendar::WorkCalendar;
pub use cpm::{project_finish, schedule, ScheduleResult, TaskSchedule};
pub use date::Date;
pub use model::{
    Baseline, BaselineTask, ConstraintType, Link, LinkType, Project, Resource, Task, TaskKind,
};
pub use report::{render_schedule, render_validation, wbs_numbers};
pub use validate::{validate, Issue, Severity, ValidationReport};
