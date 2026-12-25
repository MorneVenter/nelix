//! Extensions to the standard library. A collection of helper functions
//! used throughout nelix.

pub mod env;
pub mod faccess;
pub mod file_stamp;
pub mod path;
pub mod process;
pub mod range;
pub mod rope;
pub mod uri;

pub use file_stamp::FileStamp;
pub use range::Range;
pub use uri::Url;
