//! The data behind /reports/: `fetch` downloads the published report archives,
//! `facts` reads what one archive says, `pages` joins that with the varve
//! layers and writes the overview and one page per tool and version.

pub mod facts;
pub mod fetch;
pub mod pages;
