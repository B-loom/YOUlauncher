//! YOUlauncher: waker for the Nintendo Switch (Horizon OS, libnx), which has neither pipes nor
//! eventfd. Two UDP sockets on 127.0.0.1: waking sends a byte to the receiving one, whose
//! descriptor `poll(2)` watches like a pipe's read end.

use std::io;
use std::net::UdpSocket;
use std::os::fd::{AsRawFd, RawFd};

use crate::sys::Selector;
use crate::{Interest, Token};

#[derive(Debug)]
pub(crate) struct Waker {
    sender: UdpSocket,
    receiver: UdpSocket,
}

impl Waker {
    #[allow(dead_code)] // Not used by the `poll(2)` implementation.
    pub(crate) fn new(selector: &Selector, token: Token) -> io::Result<Waker> {
        let waker = Waker::new_unregistered()?;
        selector.register(waker.receiver.as_raw_fd(), token, Interest::READABLE)?;
        Ok(waker)
    }

    pub(crate) fn new_unregistered() -> io::Result<Waker> {
        let receiver = UdpSocket::bind("127.0.0.1:0")?;
        receiver.set_nonblocking(true)?;
        let sender = UdpSocket::bind("127.0.0.1:0")?;
        sender.connect(receiver.local_addr()?)?;
        sender.set_nonblocking(true)?;
        Ok(Waker { sender, receiver })
    }

    pub(crate) fn wake(&self) -> io::Result<()> {
        match self.sender.send(&[1]) {
            Ok(_) => Ok(()),
            // The receiver's buffer is full: a wake-up is pending already.
            Err(ref err) if err.kind() == io::ErrorKind::WouldBlock => {
                self.empty();
                self.wake()
            },
            Err(ref err) if err.kind() == io::ErrorKind::Interrupted => self.wake(),
            Err(err) => Err(err),
        }
    }

    #[allow(dead_code)] // Only used by the `poll(2)` implementation.
    pub(crate) fn ack_and_reset(&self) {
        self.empty();
    }

    #[allow(dead_code)] // Only used by the `poll(2)` implementation.
    pub(crate) fn fd(&self) -> Option<RawFd> {
        Some(self.receiver.as_raw_fd())
    }

    #[allow(dead_code)] // Only used by the `poll(2)` implementation.
    pub(crate) fn woken(&self) -> bool {
        false
    }

    fn empty(&self) {
        let mut buf = [0; 64];
        while let Ok(_) = self.receiver.recv(&mut buf) {}
    }
}
