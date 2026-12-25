//! Checks now and then, on its own thread, that the server is still there.
use crate::{audio, Shared};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Time without the server before the sound comes back to this PC.
pub const GRACE: Duration = Duration::from_secs(10);
/// The server's Wi-Fi can stall for more than a second, so one failure means nothing.
const FAILURES: u32 = 3;

#[derive(Default)]
pub struct Reach {
    server: String,
    failures: u32,
    since: Option<Instant>,
    /// Checks in a row in which this PC was sending and the server was receiving nothing.
    unheard: u32,
}

impl Reach {
    fn record(&mut self, server: &str, answered: bool, now: Instant) {
        if answered || self.server != server {
            let unheard = if self.server == server { self.unheard } else { 0 };
            *self = Reach { server: server.into(), unheard, ..Reach::default() };
        }
        if !answered {
            self.failures += 1;
            self.since.get_or_insert(now);
        }
    }

    fn heard(&mut self, sending: bool, receiving: Option<bool>) {
        self.unheard = if sending && receiving == Some(false) { self.unheard + 1 } else { 0 };
    }

    /// The server is there, but the sound sent does not arrive.
    pub fn lost(&self, server: &str) -> bool {
        self.server == server && self.unheard >= 2
    }

    pub fn silent(&self, server: &str, now: Instant) -> bool {
        self.server == server && self.failures >= FAILURES && self.since.is_some_and(|t| now.duration_since(t) >= GRACE)
    }
}

/// Which device should be muted: never while the sound has nowhere to go, but a short drop changes nothing.
pub fn mute(sending: Option<String>, muted: Option<String>, no_route: Option<Duration>, silent: bool) -> Option<String> {
    if silent {
        return None;
    }
    sending.or_else(|| muted.filter(|_| no_route.is_some_and(|t| t < GRACE)))
}

/// Asks the server whether sound is arriving; None when it does not say.
fn receiving(mut stream: TcpStream, server: &str) -> Option<bool> {
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    stream.write_all(format!("GET /api/status HTTP/1.1\r\nHost: {server}\r\nConnection: close\r\n\r\n").as_bytes()).ok()?;
    let mut answer = String::new();
    stream.take(4096).read_to_string(&mut answer).ok()?;
    let value = answer.split_once(r#""playing":"#)?.1;
    Some(!value.starts_with("false"))
}

pub fn watch(shared: Arc<Shared>) {
    std::thread::spawn(move || loop {
        let server = {
            let c = shared.config.lock().unwrap_or_else(|e| e.into_inner());
            if c.send { c.server.clone() } else { String::new() }
        };
        let mut arriving = None;
        let answered = match format!("{server}:8090").parse::<SocketAddr>() {
            Ok(address) => match TcpStream::connect_timeout(&address, Duration::from_secs(2)) {
                Ok(stream) => {
                    arriving = receiving(stream, &server);
                    true
                }
                Err(_) => false,
            },
            Err(_) => true, // nothing to check
        };
        {
            let mut reach = shared.reach.lock().unwrap_or_else(|e| e.into_inner());
            reach.record(&server, answered, Instant::now());
            reach.heard(audio::sending(), arriving);
        }
        std::thread::sleep(Duration::from_secs(3));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_several_failures_and_some_time() {
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let mut r = Reach::default();
        assert!(!r.silent("a", at(100)));
        r.record("a", false, at(0));
        assert!(!r.silent("a", at(60))); // the PC slept after a single failure
        r.record("a", false, at(1));
        r.record("a", false, at(2));
        assert!(!r.silent("a", at(9)));
        assert!(r.silent("a", at(10)));
        assert!(!r.silent("b", at(10))); // just switched
        r.record("a", true, at(11));
        assert!(!r.silent("a", at(60)));
        for s in [12, 17, 22] { r.record("a", false, at(s)); }
        assert!(r.silent("a", at(22)));
        r.record("b", false, at(23)); // failures belong to one server
        assert!(!r.silent("b", at(60)));
    }

    #[test]
    fn notices_sound_that_does_not_arrive() {
        let now = Instant::now();
        let mut r = Reach::default();
        let mut check = |server: &str, sending, receiving| {
            r.record(server, true, now);
            r.heard(sending, receiving);
            r.lost(server)
        };
        assert!(!check("a", true, Some(false))); // one check can be bad luck
        assert!(check("a", true, Some(false)));
        assert!(!check("a", true, Some(true)));
        assert!(!check("a", true, Some(false)));
        assert!(!check("a", false, Some(false))); // nothing playing on this PC
        assert!(!check("a", true, None)); // the server did not say
        assert!(!check("a", true, Some(false)));
        assert!(!check("b", true, Some(false))); // counts belong to one server
        assert!(check("b", true, Some(false)));
    }

    #[test]
    fn decides_the_mute() {
        let pc = || Some("PC".to_string());
        let after = |s| Some(Duration::from_secs(s));
        assert_eq!(mute(pc(), None, None, false), pc()); // sending
        assert_eq!(mute(pc(), pc(), None, true), None); // server gone
        assert_eq!(mute(None, pc(), after(5), false), pc()); // short drop
        assert_eq!(mute(None, pc(), after(10), false), None);
        assert_eq!(mute(None, None, after(1), false), None); // no network at start: never muted
        assert_eq!(mute(None, pc(), None, false), None); // switched off, or last server removed
    }
}
