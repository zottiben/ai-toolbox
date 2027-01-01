//! Setting a machine up: what every machine gets, plus the profiles this one uses.
//!
//! The rest of the crate configures a repo. This configures the person's own Pi: its
//! settings, packages, user-level MCP servers, global instructions and skills. What to
//! install is data in the catalogue (`setup/base.json` and one file per profile), so a
//! machine never gets something only another kind of machine needs.
//!
//! - [`definition`] reads those files.
//! - [`record`] remembers what was installed here. Without it a setup can only ever add:
//!   it could not tell an item it put there from one somebody wrote, or an item nobody
//!   installed yet from one they removed on purpose.
//! - [`plan`] holds the three against each other and says what would change. Nothing is
//!   written by asking.
//! - [`apply`] backs up, writes, and runs the package installs Pi owns.

mod apply;
mod definition;
mod host;
mod merge;
mod plan;
mod record;

pub use apply::{apply, Applied, Ran};
pub use definition::{load, Pi, Profile, BASE};
pub use host::Host;
pub use plan::{plan, Act, Change, Choices, Command, Item, Kind, Setup, State};
pub use record::Record;

#[cfg(test)]
mod tests;
