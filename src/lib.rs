pub mod cli;
pub mod config;
pub mod frontmatter;
pub mod vault;
pub mod project_match;
pub mod context;
pub mod capture;
pub mod check;
pub mod init;
pub mod bind;
pub mod doctor;
pub mod inbox;
pub mod index;
pub mod merge;
pub mod new;

type Result<T> = std::result::Result<T, String>;
