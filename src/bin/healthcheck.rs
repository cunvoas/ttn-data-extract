//! Client HTTP minimaliste (zéro dépendance) pour le `HEALTHCHECK` Docker
//! dans une image distroless sans shell ni `curl`.
//!
//! Usage : `healthcheck [host:port] [/health]` (défaut : `127.0.0.1:8080 /health`).

use std::env;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::ExitCode;
use std::time::Duration;

const DEFAULT_ADDR: &str = "127.0.0.1:8080";
const DEFAULT_PATH: &str = "/health";
const TIMEOUT: Duration = Duration::from_secs(3);

fn check_health(addr: &str, path: &str) -> Result<(), String> {
    let mut stream = TcpStream::connect(addr).map_err(|e| format!("connect {addr}: {e}"))?;
    stream
        .set_read_timeout(Some(TIMEOUT))
        .map_err(|e| format!("set_read_timeout: {e}"))?;
    stream
        .set_write_timeout(Some(TIMEOUT))
        .map_err(|e| format!("set_write_timeout: {e}"))?;

    let req = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("write request: {e}"))?;

    let mut buf = [0u8; 256];
    let n = stream
        .read(&mut buf)
        .map_err(|e| format!("read response: {e}"))?;
    let status_line = std::str::from_utf8(&buf[..n])
        .unwrap_or("")
        .lines()
        .next()
        .unwrap_or("");

    if status_line.contains(" 200 ") {
        Ok(())
    } else {
        Err(format!("unhealthy response: '{status_line}'"))
    }
}

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let addr = args.next().unwrap_or_else(|| DEFAULT_ADDR.to_string());
    let path = args.next().unwrap_or_else(|| DEFAULT_PATH.to_string());

    match check_health(&addr, &path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("[healthcheck] {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::thread;

    use super::*;

    #[test]
    fn returns_ok_on_200_and_err_on_503() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let addr = listener.local_addr().expect("local_addr").to_string();

        let handle = thread::spawn(move || {
            for response in [
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok",
                "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 4\r\n\r\ndown",
            ] {
                let (mut sock, _) = listener.accept().expect("accept");
                let mut req = [0u8; 256];
                let _ = sock.read(&mut req);
                sock.write_all(response.as_bytes()).expect("write response");
            }
        });

        assert!(check_health(&addr, "/health").is_ok());
        assert!(check_health(&addr, "/health").is_err());
        handle.join().expect("server thread");
    }
}
