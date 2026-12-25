//! Checks now and then, on its own thread, that the server is still there.
use crate::Shared;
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
}

impl Reach {
    fn record(&mut self, server: &str, answered: bool, now: Instant) {
        if answered || self.server != server {
            *self = Reach { server: server.into(), ..Reach::default() };
        }
        if !answered {
            self.failures += 1;
            self.since.get_or_insert(now);
        }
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

pub fn watch(shared: Arc<Shared>) {
    std::thread::spawn(move || loop {
        let server = {
            let c = shared.config.lock().unwrap_or_else(|e| e.into_inner());
            if c.send { c.server.clone() } else { String::new() }
        };
        // Only connects: a request would keep the server busy and reset the level the page shows.
        let answered = match format!("{server}:8090").parse::<SocketAddr>() {
            Ok(address) => TcpStream::connect_timeout(&address, Duration::from_secs(2)).is_ok(),
            Err(_) => true, // nothing to check
        };
        shared.reach.lock().unwrap_or_else(|e| e.into_inner()).record(&server, answered, Instant::now());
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
