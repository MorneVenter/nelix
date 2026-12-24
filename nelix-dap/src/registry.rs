use crate::{Client, Epoch, Payload, Result, StackFrame};
use futures_util::stream::SelectAll;
use nelix_core::syntax::config::DebugAdapterConfig;
use slotmap::SlotMap;
use std::{fmt, future::Future, net::SocketAddr};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio_stream::wrappers::UnboundedReceiverStream;

/// The resgistry is a struct that manages and owns multiple debugger clients
/// This holds the responsibility of managing the lifecycle of each client
/// plus showing the heirarcihical nature betweeen them
pub struct Registry {
    /// The clients, or `None` for those that are still starting.
    inner: SlotMap<DebugAdapterId, Option<Client>>,
    /// The active debugger client
    ///
    /// TODO: You can have multiple active debuggers, so the concept of a single active debugger
    /// may need to be changed
    current_client_id: Option<DebugAdapterId>,
    /// A stream of incoming messages from all debuggers
    pub incoming: SelectAll<UnboundedReceiverStream<(DebugAdapterId, Payload)>>,
}

impl Registry {
    /// Creates a new DebuggerService instance
    pub fn new() -> Self {
        Self {
            inner: SlotMap::with_key(),
            current_client_id: None,
            incoming: SelectAll::new(),
        }
    }

    /// Starts a debug adapter, or connects to one at `socket`. The future finishes once it is
    /// ready. Pass the result to [`Self::finish_start`], or call [`Self::remove_client`] if it
    /// failed.
    pub fn start_client(
        &mut self,
        socket: Option<SocketAddr>,
        config: DebugAdapterConfig,
    ) -> (
        DebugAdapterId,
        impl Future<Output = Result<StartedClient>> + Send + use<>,
    ) {
        let id = self.inner.insert(None);
        let start = async move {
            let (mut client, incoming) = match socket {
                Some(socket) => Client::tcp(socket, id).await?,
                None => {
                    Client::process(
                        &config.transport,
                        &config.command,
                        config.args.iter().map(|arg| arg.as_str()).collect(),
                        config.port_arg.as_deref(),
                        id,
                    )
                    .await?
                }
            };
            client.initialize(config.name.clone()).await?;
            client.quirks = config.quirks.clone();
            client.config = Some(config);
            Ok(StartedClient { client, incoming })
        };
        (id, start)
    }

    /// Adds a client that has started. Returns `None`, and drops it, if it was removed meanwhile.
    pub fn finish_start(&mut self, started: StartedClient) -> Option<&mut Client> {
        let StartedClient { client, incoming } = started;
        let slot = self.inner.get_mut(client.id())?;
        self.incoming.push(UnboundedReceiverStream::new(incoming));
        Some(slot.insert(client))
    }

    pub fn is_starting(&self) -> bool {
        self.inner.values().any(Option::is_none)
    }

    /// Gives up on the clients that are still starting. Returns whether there were any.
    pub fn cancel_starting(&mut self) -> bool {
        let starting = self.is_starting();
        self.inner.retain(|_, client| client.is_some());
        starting
    }

    /// Returns whether the client existed.
    pub fn remove_client(&mut self, id: DebugAdapterId) -> bool {
        self.inner.remove(id).is_some()
    }

    pub fn get_client(&self, id: DebugAdapterId) -> Option<&Client> {
        self.inner.get(id)?.as_ref()
    }

    pub fn get_client_mut(&mut self, id: DebugAdapterId) -> Option<&mut Client> {
        self.inner.get_mut(id)?.as_mut()
    }

    /// The client that `epoch` belongs to, unless the epoch is over.
    pub fn client_in(&mut self, epoch: &Epoch) -> Option<&mut Client> {
        self.get_client_mut(epoch.client)
            .filter(|client| client.is_in(epoch))
    }

    pub fn get_active_client(&self) -> Option<&Client> {
        self.current_client_id.and_then(|id| self.get_client(id))
    }

    pub fn get_active_client_mut(&mut self) -> Option<&mut Client> {
        self.current_client_id
            .and_then(|id| self.get_client_mut(id))
    }

    pub fn set_active_client(&mut self, id: DebugAdapterId) {
        if self.get_client(id).is_some() {
            self.current_client_id = Some(id);
        } else {
            self.current_client_id = None;
        }
    }

    pub fn unset_active_client(&mut self) {
        self.current_client_id = None;
    }

    pub fn current_stack_frame(&self) -> Option<&StackFrame> {
        self.get_active_client()
            .and_then(|debugger| debugger.current_stack_frame())
    }
}

/// A debug adapter that is ready for requests.
pub struct StartedClient {
    client: Client,
    incoming: UnboundedReceiver<(DebugAdapterId, Payload)>,
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

slotmap::new_key_type! {
    pub struct DebugAdapterId;
}

impl fmt::Display for DebugAdapterId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.0)
    }
}
