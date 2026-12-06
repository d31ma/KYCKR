use super::{SocketInput, SocketOutput};
use tokio::sync::mpsc;

pub struct SocketChannels {
    pub input: mpsc::Receiver<SocketInput>,
    pub output: mpsc::Sender<SocketOutput>,
}
