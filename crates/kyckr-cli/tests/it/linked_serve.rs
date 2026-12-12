use crate::backend_support::RunningBackend;
use crate::fake_launcher::{FakeLauncher, LauncherConnection};
use std::error::Error;
use std::process::{Command, Stdio};
use yckr_contracts::{LauncherMessage, ProductState};

pub(crate) struct LinkedServe {
    pub(crate) backend: RunningBackend,
    pub(crate) connection: LauncherConnection,
}

impl LinkedServe {
    const MESSAGE_LIMIT: usize = 20;
    const CONTROL: &'static str = "--control";

    pub(crate) fn start(mut command: Command) -> Result<Self, Box<dyn Error>> {
        command
            .args([Self::CONTROL, FakeLauncher::PIPES])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut backend = RunningBackend::start(command)?;
        let stdin = backend.stdin()?;
        let stdout = backend.stdout()?;
        let mut connection = FakeLauncher::attach(stdin, stdout)?;
        let _hello = connection.receive()?;
        connection.ready()?;
        Ok(Self {
            backend,
            connection,
        })
    }

    pub(crate) fn ready_address(&mut self) -> Result<String, Box<dyn Error>> {
        for _ in 0..Self::MESSAGE_LIMIT {
            let event = self.connection.receive_event()?;
            if event.state == ProductState::Ready {
                return Ok(event.address.ok_or("the ready event has no address")?);
            }
        }
        Err("kyckr never reported ready".into())
    }

    pub(crate) fn states_until_closed(&mut self) -> Vec<ProductState> {
        let mut states = Vec::new();
        while let Ok(message) = self.connection.receive() {
            Self::keep_state(&message, &mut states);
        }
        states
    }

    fn keep_state(message: &LauncherMessage, states: &mut Vec<ProductState>) {
        if let LauncherMessage::Event(event) = message {
            states.push(event.state);
        }
    }
}
