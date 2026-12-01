//! The servo bus: one serial port, or a simulated one, behind a small trait.
//!
//! Everything the controller does with servos goes through `Bus`, so the same controller and the
//! same interface run against a real arm or against the simulated one in `sim.rs`.
//!
//! Addressed reads and writes are retried: on a real half-duplex bus a reply is now and then lost to
//! a collision or a USB hiccup, and a servo that is busy storing a setting answers late.

use crate::protocol::*;
use anyhow::{anyhow, bail, Result};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::time::{Duration, Instant};

/// How many times an addressed read or write is tried before it is given up.
pub const RETRIES: usize = 3;

/// One servo's status reply to a sync read, or `None` when it did not answer.
pub type SyncReadReply = Vec<(u8, Option<Status>)>;

pub trait Bus: Send {
    fn name(&self) -> String;
    /// Ping one ID. `Ok(Some(error_byte))` when it answered, `Ok(None)` when nothing did.
    fn ping(&mut self, id: u8) -> Result<Option<u8>>;
    /// Broadcast ping: every ID that answered, plus whether any bytes failed to parse.
    fn broadcast_ping(&mut self) -> Result<(Vec<u8>, bool)>;
    fn read(&mut self, id: u8, address: u8, length: u8) -> Result<Vec<u8>>;
    fn write(&mut self, id: u8, address: u8, data: &[u8]) -> Result<()>;
    fn sync_read(&mut self, ids: &[u8], address: u8, length: u8) -> Result<SyncReadReply>;
    fn sync_write(&mut self, address: u8, length: u8, entries: &[(u8, Vec<u8>)]) -> Result<()>;
    /// Whether a read of this ID came back corrupt lately: two servos answering on one ID.
    fn last_read_was_corrupt(&self) -> bool;
    /// How many addressed transactions had to be asked again since the port was opened.
    fn retry_count(&self) -> u64 {
        0
    }
    /// How long one addressed transaction waits for its reply. A slow USB adapter (an FTDI with its
    /// default 16 ms latency timer) needs more than the few milliseconds a servo itself takes.
    fn set_reply_timeout(&mut self, _timeout: Duration) {}
    /// Simulated bus only: let `dt` seconds pass for the simulated servos. A real bus has real time.
    fn advance(&mut self, _dt: f32) {}
    /// The simulated servos behind this bus, when it is one.
    fn sim(&mut self) -> Option<&mut crate::sim::SimBus> {
        None
    }

    // -- conveniences built on the primitives --

    fn read_u8(&mut self, id: u8, address: u8) -> Result<u8> {
        Ok(self.read(id, address, 1)?[0])
    }
    fn read_u16(&mut self, id: u8, address: u8) -> Result<u16> {
        Ok(word_from(&self.read(id, address, 2)?))
    }
    fn write_u8(&mut self, id: u8, address: u8, value: u8) -> Result<()> {
        self.write(id, address, &[value])
    }
    fn write_u16(&mut self, id: u8, address: u8, value: u16) -> Result<()> {
        self.write(id, address, &word_bytes(value))
    }
}

// -- the real port ---------------------------------------------------------------

/// USB vendor IDs of the serial chips servo adapter boards use: WCH (CH340/CH343, the Waveshare
/// board), Silicon Labs (CP210x) and FTDI.
pub const ADAPTER_VIDS: [u16; 3] = [0x1A86, 0x10C4, 0x0403];

#[derive(Debug, Clone)]
pub struct PortInfo {
    pub name: String,
    pub description: String,
    /// A USB serial device from one of the chips the known adapter boards use (WCH, Silicon Labs, FTDI).
    pub looks_like_adapter: bool,
    /// Any USB serial device at all: a candidate for probing when no known chip is present.
    pub is_usb: bool,
    /// USB vendor ID, when the OS reports one.
    pub vid: Option<u16>,
}

pub fn list_ports() -> Vec<PortInfo> {
    let mut out: Vec<PortInfo> = serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .map(|p| {
            let (description, looks_like_adapter, is_usb, vid) = match &p.port_type {
                serialport::SerialPortType::UsbPort(usb) => (
                    format!(
                        "{} {:04X}:{:04X}",
                        usb.product.clone().unwrap_or_default(),
                        usb.vid,
                        usb.pid
                    ),
                    ADAPTER_VIDS.contains(&usb.vid),
                    true,
                    Some(usb.vid),
                ),
                serialport::SerialPortType::PciPort => {
                    ("PCI serial port".to_string(), false, false, None)
                }
                serialport::SerialPortType::BluetoothPort => {
                    ("Bluetooth serial port".to_string(), false, false, None)
                }
                serialport::SerialPortType::Unknown => {
                    ("Serial port".to_string(), false, false, None)
                }
            };
            PortInfo {
                name: p.port_name,
                description,
                looks_like_adapter,
                is_usb,
                vid,
            }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub struct SerialBus {
    port: Box<dyn serialport::SerialPort>,
    name: String,
    corrupt: bool,
    /// Reply timeout for a single addressed transaction.
    reply_timeout: Duration,
    retries: u64,
}

impl SerialBus {
    pub fn open(name: &str, baud: u32) -> Result<Self> {
        let port = serialport::new(name, baud)
            .timeout(Duration::from_millis(5))
            .open()
            .map_err(|e| anyhow!("could not open {name}: {e}"))?;
        Ok(Self {
            port,
            name: name.to_string(),
            corrupt: false,
            reply_timeout: Duration::from_millis(8),
            retries: 0,
        })
    }

    fn send(&mut self, packet: &[u8]) -> Result<()> {
        // Anything still in the input buffer belongs to an earlier transaction.
        let _ = self.port.clear(serialport::ClearBuffer::Input);
        self.port.write_all(packet)?;
        self.port.flush()?;
        Ok(())
    }

    /// Read until `want` bytes have arrived or `timeout` passes. Strips an echo of `sent` -- an adapter
    /// with its jumper caps set wrong returns our own transmission first.
    fn receive(&mut self, sent: &[u8], want: usize, timeout: Duration) -> Vec<u8> {
        let mut buf = Vec::with_capacity(want + sent.len());
        let mut chunk = [0u8; 256];
        let deadline = Instant::now() + timeout;
        let mut echo_checked = false;
        while Instant::now() < deadline {
            match self.port.read(&mut chunk) {
                Ok(n) if n > 0 => {
                    buf.extend_from_slice(&chunk[..n]);
                    if !echo_checked && buf.len() >= sent.len() {
                        echo_checked = true;
                        if buf.starts_with(sent) {
                            buf.drain(..sent.len());
                        }
                    }
                    if buf.len() >= want {
                        break;
                    }
                }
                Ok(_) => {}
                Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(_) => break,
            }
        }
        buf
    }

    fn transact(&mut self, packet: &[u8], expect_params: usize) -> Result<Option<Status>> {
        self.send(packet)?;
        let want = 6 + expect_params;
        let data = self.receive(packet, want, self.reply_timeout);
        let (found, garbled) = parse_status_packets(&data);
        self.corrupt = garbled || found.len() > 1;
        if found.is_empty() {
            if garbled {
                bail!("corrupt reply (two servos on one ID?)");
            }
            return Ok(None);
        }
        Ok(Some(found[0].clone()))
    }
}

impl Bus for SerialBus {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn ping(&mut self, id: u8) -> Result<Option<u8>> {
        Ok(self.transact(&ping_packet(id), 0)?.map(|s| s.error))
    }

    fn broadcast_ping(&mut self) -> Result<(Vec<u8>, bool)> {
        let packet = ping_packet(BROADCAST_ID);
        self.send(&packet)?;
        // Each servo answers after a delay proportional to its ID; a full bus of 252 needs a few tens
        // of milliseconds at 1 Mbaud, so this is generous.
        let data = self.receive(&packet, usize::MAX, Duration::from_millis(150));
        let (found, garbled) = parse_status_packets(&data);
        let mut ids: Vec<u8> = found.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids.dedup();
        Ok((ids, garbled))
    }

    fn read(&mut self, id: u8, address: u8, length: u8) -> Result<Vec<u8>> {
        let packet = read_packet(id, address, length);
        let mut last = String::new();
        for attempt in 0..RETRIES {
            match self.transact(&packet, length as usize) {
                Ok(Some(s)) if s.params.len() >= length as usize => return Ok(s.params),
                Ok(Some(s)) => {
                    last = format!(
                        "servo {id} answered {} bytes for a read of {length}",
                        s.params.len()
                    )
                }
                Ok(None) => {
                    last = format!("servo {id} did not answer a read of register {address}")
                }
                // Two servos on one ID never get better by asking again.
                Err(e) => return Err(e),
            }
            self.retries += 1;
            std::thread::sleep(Duration::from_millis(2 * (attempt as u64 + 1)));
        }
        bail!(last)
    }

    fn write(&mut self, id: u8, address: u8, data: &[u8]) -> Result<()> {
        let packet = write_packet(id, address, data);
        if id == BROADCAST_ID {
            return self.send(&packet);
        }
        // A setting (below register 40) is stored in the servo's flash, and it answers when it is done.
        let stored = address < REG_TORQUE_ENABLE;
        let patient = self.reply_timeout.max(Duration::from_millis(60));
        for attempt in 0..RETRIES {
            let was = self.reply_timeout;
            if stored {
                self.reply_timeout = patient;
            }
            let reply = self.transact(&packet, 0);
            self.reply_timeout = was;
            if reply?.is_some() {
                if stored {
                    std::thread::sleep(Duration::from_millis(4));
                }
                return Ok(());
            }
            self.retries += 1;
            std::thread::sleep(Duration::from_millis(2 * (attempt as u64 + 1)));
        }
        bail!("servo {id} did not acknowledge a write to register {address}")
    }

    fn sync_read(&mut self, ids: &[u8], address: u8, length: u8) -> Result<SyncReadReply> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let packet = sync_read_packet(ids, address, length);
        self.send(&packet)?;
        let want = ids.len() * (6 + length as usize);
        // Every servo answers in turn; allow a little per servo on top of the base timeout.
        let timeout = self.reply_timeout + Duration::from_micros(400 * ids.len() as u64);
        let data = self.receive(&packet, want, timeout);
        let (found, garbled) = parse_status_packets(&data);
        self.corrupt = garbled;
        let by_id: BTreeMap<u8, Status> = found.into_iter().map(|s| (s.id, s)).collect();
        Ok(ids
            .iter()
            .map(|id| {
                (
                    *id,
                    by_id
                        .get(id)
                        .filter(|s| s.params.len() >= length as usize)
                        .cloned(),
                )
            })
            .collect())
    }

    fn sync_write(&mut self, address: u8, length: u8, entries: &[(u8, Vec<u8>)]) -> Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        // Broadcast: no servo acknowledges, so this is fire-and-forget by design.
        self.send(&sync_write_packet(address, length, entries))
    }

    fn last_read_was_corrupt(&self) -> bool {
        self.corrupt
    }

    fn retry_count(&self) -> u64 {
        self.retries
    }

    fn set_reply_timeout(&mut self, timeout: Duration) {
        self.reply_timeout = timeout.clamp(Duration::from_millis(8), Duration::from_millis(80));
        let _ = self
            .port
            .set_timeout(self.reply_timeout.min(Duration::from_millis(5)));
    }
}
