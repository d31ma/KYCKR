use crate::handler_toolchain::HandlerToolchain;
use crate::served_project::ProbeProject;
use std::error::Error;
use std::io::Write as _;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct EgressProbe;

impl EgressProbe {
    const REACHED: &'static str = "reached-the-undeclared-loopback-service";
    const PRODUCTION: &'static str = "--production";
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";

    fn undeclared_service() -> Result<(u16, Arc<AtomicUsize>), Box<dyn Error>> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let connections = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&connections);
        std::thread::spawn(move || {
            for stream in listener.incoming().map_while(Result::ok) {
                counted.fetch_add(1, Ordering::SeqCst);
                Self::answer_reached(stream);
            }
        });
        Ok((port, connections))
    }

    fn answer_reached(mut stream: TcpStream) {
        let answer = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            Self::REACHED.len(),
            Self::REACHED
        );
        let _written = stream.write_all(answer.as_bytes());
    }

    fn assert_guarded(arguments: &[&str]) -> Result<(), Box<dyn Error>> {
        if !HandlerToolchain::checked(Self::NODE, Self::VERSION_FLAG) {
            return Ok(());
        }
        let project = ProbeProject::new()?;
        let (target_port, connections) = Self::undeclared_service()?;
        let (_backend, port) = project.ready(arguments)?;
        let path = format!("/probe?target=http://127.0.0.1:{target_port}/");
        let answer = project.get(port, &path, &[])?;
        assert!(answer.starts_with(ProbeProject::OK), "{answer}");
        assert!(!answer.contains(Self::REACHED), "{answer}");
        assert_eq!(connections.load(Ordering::SeqCst), 0, "{answer}");
        Ok(())
    }
}

#[test]
fn a_kyckr_serve_handler_cannot_reach_an_undeclared_host() -> Result<(), Box<dyn Error>> {
    EgressProbe::assert_guarded(&[])
}

#[test]
fn a_production_kyckr_serve_handler_cannot_reach_an_undeclared_host() -> Result<(), Box<dyn Error>>
{
    EgressProbe::assert_guarded(&[EgressProbe::PRODUCTION])
}
