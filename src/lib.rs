//! A Loro document that phones share over iroh, with no server.
//!
//! A [`LoroIrohPeer`] holds the document, an iroh endpoint that serves it on the local network, and a link to each
//! peer it's told about. Swift and Kotlin create it, pass on the peers the platform's own service discovery finds,
//! edit the document and pull other phones' edits into it, all through the C functions in [`abi`].
//!
//! The document has two replicas. The network's lives on the peer's own threads, which merge remote edits into it and
//! send from it. The UI's changes only on the thread that calls in, so the indices a text field gives always match
//! the text it shows, and remote edits reach it as exact splices when the UI pulls them.

mod abi;
mod document;
mod link;
mod peer;
mod wire;

pub use abi::*;
