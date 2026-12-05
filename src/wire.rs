//! What two peers send each other over a link's one stream: frames that carry the sender's version vector and the
//! updates it thinks the other side lacks. Since every frame says what its sender has, each side always knows what
//! to send next, and a link that drops and comes back picks up where the document is, not where the link was.

use std::io;

use iroh::endpoint::{RecvStream, SendStream};
use loro::VersionVector;

/// The largest frame a peer takes, so that a broken peer can't make it allocate without bound. A whole board with a
/// long note is a few hundred kilobytes.
const MAX_FRAME_LENGTH: usize = 16 * 1024 * 1024;

/// One frame: a version vector, and updates, which may be empty.
pub(crate) struct Frame {
    /// Everything the sender has, these updates included.
    pub(crate) version: VersionVector,
    /// Loro updates the receiver lacked, as far as the sender knew.
    pub(crate) updates: Vec<u8>,
}

/// Writes a frame: the two lengths as big-endian `u32`s, then the encoded version vector, then the updates.
pub(crate) async fn write(stream: &mut SendStream, frame: &Frame) -> io::Result<()> {
    let version = frame.version.encode();
    let mut bytes = Vec::with_capacity(8 + version.len() + frame.updates.len());
    bytes.extend_from_slice(&length_prefix(version.len())?);
    bytes.extend_from_slice(&length_prefix(frame.updates.len())?);
    bytes.extend_from_slice(&version);
    bytes.extend_from_slice(&frame.updates);
    stream.write_all(&bytes).await.map_err(io::Error::other)
}

/// Reads the next frame. A stream that ends, a frame over the size limit and a version vector that doesn't decode
/// are all errors, which end the link.
pub(crate) async fn read(stream: &mut RecvStream) -> io::Result<Frame> {
    let mut lengths = [0; 8];
    stream.read_exact(&mut lengths).await.map_err(io::Error::other)?;
    let (version_length, updates_length) = lengths.split_at(4);
    let version_length = parse_length(version_length);
    let updates_length = parse_length(updates_length);
    if version_length.saturating_add(updates_length) > MAX_FRAME_LENGTH {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "a frame over the size limit",
        ));
    }
    let mut version = vec![0; version_length];
    stream.read_exact(&mut version).await.map_err(io::Error::other)?;
    let mut updates = vec![0; updates_length];
    stream.read_exact(&mut updates).await.map_err(io::Error::other)?;
    let version = VersionVector::decode(&version).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    Ok(Frame { version, updates })
}

fn length_prefix(length: usize) -> io::Result<[u8; 4]> {
    if length > MAX_FRAME_LENGTH {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a frame over the size limit",
        ));
    }
    let length = u32::try_from(length).map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    Ok(length.to_be_bytes())
}

fn parse_length(bytes: &[u8]) -> usize {
    let mut array = [0; 4];
    array.copy_from_slice(bytes);
    // A u32 always fits in a usize on the 64-bit targets this builds for.
    usize::try_from(u32::from_be_bytes(array)).unwrap_or(usize::MAX)
}
