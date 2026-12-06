//! Links: a connection to another peer, with one stream each way, over which the two keep their documents equal.

use std::io;
use std::sync::Arc;
use std::time::Duration;

use iroh::endpoint::{Connection, RecvStream, SendStream, VarInt};
use iroh::{EndpointAddr, EndpointId};
use loro::{ExportMode, VersionVector};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

use crate::peer::Shared;
use crate::wire::{self, Frame};

/// How long a dial may take before it's given up and tried again. A handshake on a local network takes milliseconds.
const DIAL_TIMEOUT: Duration = Duration::from_secs(2);
/// The pause after a dial that failed.
const REDIAL_DELAY: Duration = Duration::from_millis(500);
/// How long the peer with the higher id waits for the other to dial before it dials itself.
const SECOND_DIALER_DELAY: Duration = Duration::from_secs(2);

/// Takes every connection other peers dial, for as long as the endpoint is open.
pub(crate) async fn accept(shared: Arc<Shared>) {
    while let Some(incoming) = shared.endpoint.accept().await {
        if !*shared.online.borrow() {
            incoming.refuse();
            continue;
        }
        let shared = Arc::clone(&shared);
        tokio::spawn(async move {
            let Ok(connection) = incoming.await else {
                return;
            };
            let remote = connection.remote_id();
            let Ok((send, receive)) = connection.accept_bi().await else {
                return;
            };
            run(&shared, connection, remote, send, receive).await;
        });
    }
}

/// Keeps a link to one remote peer up: dials it whenever there's no link, and runs the link it dialed.
pub(crate) async fn keep_linked(shared: Arc<Shared>, mut address: watch::Receiver<EndpointAddr>) {
    let remote = address.borrow().id;
    let own = shared.endpoint.id();
    let mut links = shared.links_changed.subscribe();
    let mut online = shared.online.subscribe();
    loop {
        while !*online.borrow_and_update() {
            if online.changed().await.is_err() {
                return;
            }
        }
        if shared.is_linked(remote) {
            tokio::select! {
                result = links.changed() => if result.is_err() { return },
                result = online.changed() => if result.is_err() { return },
            }
            continue;
        }
        // Of two peers that hear of each other, the lower id dials, so they don't both dial at once. The other dials
        // too, after a while, in case only it heard of the other.
        if own > remote {
            sleep(SECOND_DIALER_DELAY).await;
            if shared.is_linked(remote) || !*online.borrow() {
                continue;
            }
        }
        let target = address.borrow_and_update().clone();
        let Ok(Ok(connection)) = timeout(DIAL_TIMEOUT, shared.endpoint.connect(target, &shared.alpn)).await else {
            sleep(REDIAL_DELAY).await;
            continue;
        };
        let Ok((send, receive)) = connection.open_bi().await else {
            sleep(REDIAL_DELAY).await;
            continue;
        };
        run(&shared, connection, own, send, receive).await;
    }
}

/// Runs a link until either side closes it, or it fails.
async fn run(shared: &Arc<Shared>, connection: Connection, dialer: EndpointId, send: SendStream, receive: RecvStream) {
    let remote = connection.remote_id();
    if !shared.register(remote, &connection, dialer) {
        connection.close(VarInt::from_u32(1), b"duplicate");
        return;
    }
    let registration = Registration {
        shared,
        remote,
        connection: &connection,
    };
    // An error only ends the link: the next one starts again from what each side has.
    let _ = sync(shared, send, receive).await;
    connection.close(VarInt::from_u32(0), b"done");
    drop(registration);
}

/// Forgets a link when its task ends, however it ends: aborted at shutdown too.
struct Registration<'a> {
    shared: &'a Shared,
    remote: EndpointId,
    connection: &'a Connection,
}

impl Drop for Registration<'_> {
    fn drop(&mut self) {
        self.shared.unregister(self.remote, self.connection);
    }
}

/// Keeps the two documents equal: says what this side has, then whenever either side gains ops, sends the other
/// what it lacks.
async fn sync(shared: &Shared, mut send: SendStream, receive: RecvStream) -> io::Result<()> {
    let mut frames = read_frames(receive);
    let mut changes = shared.changes.subscribe();
    changes.mark_unchanged();
    wire::write(
        &mut send,
        &Frame {
            version: shared.doc.oplog_vv(),
            updates: Vec::new(),
        },
    )
    .await?;
    // What the other side has, as far as this side knows: nothing is sent until its first frame says.
    let mut known: Option<VersionVector> = None;
    loop {
        tokio::select! {
            frame = frames.receiver.recv() => {
                let frame = frame.ok_or_else(|| io::Error::from(io::ErrorKind::UnexpectedEof))??;
                shared.import(&frame.updates)?;
                let mut version = known.take().unwrap_or_default();
                version.merge(&frame.version);
                known = Some(version);
            }
            sender = changes.changed() => {
                if sender.is_err() {
                    return Ok(());
                }
            }
        }
        if let Some(version) = known.as_mut() {
            send_missing(shared, &mut send, version).await?;
        }
    }
}

/// Sends the ops the other side lacks, if there are any.
async fn send_missing(shared: &Shared, send: &mut SendStream, known: &mut VersionVector) -> io::Result<()> {
    let version = shared.doc.oplog_vv();
    if known.includes_vv(&version) {
        return Ok(());
    }
    let updates = shared
        .doc
        .export(ExportMode::updates(known))
        .map_err(io::Error::other)?;
    wire::write(
        send,
        &Frame {
            version: version.clone(),
            updates,
        },
    )
    .await?;
    known.merge(&version);
    Ok(())
}

/// Frames from the other side, read on a task of their own, since reading one can't be cancelled halfway.
struct Frames {
    receiver: mpsc::Receiver<io::Result<Frame>>,
    task: JoinHandle<()>,
}

impl Drop for Frames {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn read_frames(mut receive: RecvStream) -> Frames {
    let (sender, receiver) = mpsc::channel(8);
    let task = tokio::spawn(async move {
        loop {
            let frame = wire::read(&mut receive).await;
            let is_last = frame.is_err();
            if sender.send(frame).await.is_err() || is_last {
                return;
            }
        }
    });
    Frames { receiver, task }
}
