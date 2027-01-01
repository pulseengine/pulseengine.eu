//! The data behind /reports/: `fetch` downloads the published report archives,
//! `facts` and `release_file` read what one archive or file says, `pages` joins that with the varve
//! layers and writes the overview and one page per tool and version.

pub mod build_record;
pub mod facts;
pub mod fetch;
pub mod pages;
pub mod release_file;
