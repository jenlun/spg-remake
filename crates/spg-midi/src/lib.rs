//! CoreMIDI layer: endpoint discovery, SpG-style port table, timestamped I/O.
//!
//! SpG addressed MIDI through numbered *ports* (VAPI). Here, output ports 1..N map to
//! CoreMIDI destinations (or our virtual source "SPG Out"), and input ports 1..N map to
//! CoreMIDI sources (or "all sources", or our virtual destination "SPG In").

use anyhow::{anyhow, Result};
use coremidi::{Client, Destination, Destinations, InputPort, OutputPort, PacketBuffer, Source, Sources, VirtualDestination, VirtualSource};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub mod hosttime;
pub use hosttime::{host_now, host_to_nanos, nanos_to_host};

pub const VIRTUAL_OUT_NAME: &str = "SPG Out";
pub const VIRTUAL_IN_NAME: &str = "SPG In";

/// Virtual port names; SPG_PORT_SUFFIX (used by tests) makes them unique per process.
pub fn virtual_out_name() -> String {
    format!("{VIRTUAL_OUT_NAME}{}", std::env::var("SPG_PORT_SUFFIX").unwrap_or_default())
}
pub fn virtual_in_name() -> String {
    format!("{VIRTUAL_IN_NAME}{}", std::env::var("SPG_PORT_SUFFIX").unwrap_or_default())
}
pub const MAX_PORTS: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutAssign {
    None,
    /// Our virtual source "SPG Out" (other apps receive from it).
    Virtual,
    /// A CoreMIDI destination, matched by unique id then by name.
    Endpoint { name: String, unique_id: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InAssign {
    None,
    /// Merge every hardware/app source.
    AllSources,
    /// Our virtual destination "SPG In" (other apps send to it).
    Virtual,
    Endpoint { name: String, unique_id: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortConfig {
    pub outputs: Vec<OutAssign>,
    pub inputs: Vec<InAssign>,
}

impl Default for PortConfig {
    fn default() -> Self {
        // Port 1..n = destinations in system order, then the virtual port.
        let mut outputs: Vec<OutAssign> = list_destinations()
            .into_iter()
            .take(MAX_PORTS - 1)
            .map(|e| OutAssign::Endpoint { name: e.name, unique_id: e.unique_id })
            .collect();
        outputs.push(OutAssign::Virtual);
        PortConfig { outputs, inputs: vec![InAssign::AllSources, InAssign::Virtual] }
    }
}

impl OutAssign {
    pub fn label(&self) -> String {
        match self {
            OutAssign::None => "-- none --".into(),
            OutAssign::Virtual => format!("{VIRTUAL_OUT_NAME} (virtual)"),
            OutAssign::Endpoint { name, .. } => name.clone(),
        }
    }
}

impl InAssign {
    pub fn label(&self) -> String {
        match self {
            InAssign::None => "-- none --".into(),
            InAssign::AllSources => "All sources".into(),
            InAssign::Virtual => format!("{VIRTUAL_IN_NAME} (virtual)"),
            InAssign::Endpoint { name, .. } => name.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndpointInfo {
    pub name: String,
    pub unique_id: u32,
}

pub fn list_destinations() -> Vec<EndpointInfo> {
    Destinations
        .into_iter()
        .map(|d| EndpointInfo { name: d.display_name().unwrap_or_else(|| "?".into()), unique_id: d.unique_id().unwrap_or(0) })
        .filter(|e| !e.name.starts_with(VIRTUAL_IN_NAME))
        .collect()
}

pub fn list_sources() -> Vec<EndpointInfo> {
    Sources
        .into_iter()
        .map(|s| EndpointInfo { name: s.display_name().unwrap_or_else(|| "?".into()), unique_id: s.unique_id().unwrap_or(0) })
        .filter(|e| !e.name.starts_with(VIRTUAL_OUT_NAME))
        .collect()
}

fn find_destination(name: &str, uid: u32) -> Option<Destination> {
    let all: Vec<Destination> = Destinations.into_iter().collect();
    all.iter()
        .position(|d| d.unique_id() == Some(uid))
        .or_else(|| all.iter().position(|d| d.display_name().as_deref() == Some(name)))
        .map(|i| all[i].clone())
}

fn find_source(name: &str, uid: u32) -> Option<Source> {
    Source::from_unique_id(uid).or_else(|| Sources.into_iter().find(|s| s.display_name().as_deref() == Some(name)))
}

/// A message received on an SpG input port.
#[derive(Clone, Debug)]
pub struct InMsg {
    /// 1-based SpG input port.
    pub port: u8,
    /// Host time (mach_absolute_time units); 0 means "now".
    pub host_time: u64,
    pub bytes: Vec<u8>,
}

enum OutTarget {
    None,
    Virtual,
    Dest(Destination),
}

/// Owns the CoreMIDI client and the resolved port table.
pub struct Midi {
    client: Client,
    out_port: OutputPort,
    virt_out: VirtualSource,
    _virt_in: VirtualDestination,
    in_ports: Vec<InputPort>,
    outputs: Vec<OutTarget>,
    config: PortConfig,
    in_tx: crossbeam_channel::Sender<InMsg>,
    /// Port number the virtual destination feeds (shared with its callback).
    virt_in_port: Arc<std::sync::atomic::AtomicU8>,
    /// Set by CoreMIDI notifications when the setup changes (hot-plug).
    pub setup_changed: Arc<AtomicBool>,
}

// CoreMIDI objects are plain refs usable from any thread.
unsafe impl Send for Midi {}

impl Midi {
    pub fn new(config: PortConfig) -> Result<(Self, crossbeam_channel::Receiver<InMsg>)> {
        let setup_changed = Arc::new(AtomicBool::new(false));
        let sc = setup_changed.clone();
        let client = Client::new_with_notifications("SPG", coremidi::NotifyCallback::by_ownership(move |n: coremidi::Notification| {
            if matches!(n, coremidi::Notification::SetupChanged) {
                sc.store(true, Ordering::Relaxed);
            }
        }))
        .map_err(|e| anyhow!("CoreMIDI client error {e}"))?;
        let out_port = client.output_port("SPG output").map_err(|e| anyhow!("output port error {e}"))?;
        let virt_out = client.virtual_source(&virtual_out_name()).map_err(|e| anyhow!("virtual source error {e}"))?;
        let (in_tx, in_rx) = crossbeam_channel::unbounded();
        let virt_in_port = Arc::new(std::sync::atomic::AtomicU8::new(0));
        let vtx = in_tx.clone();
        let vport = virt_in_port.clone();
        let vsx: Mutex<Option<Vec<u8>>> = Mutex::new(None);
        let virt_in = client
            .virtual_destination(&virtual_in_name(), move |pl| {
                let p = vport.load(Ordering::Relaxed);
                if p == 0 {
                    return;
                }
                for pk in pl.iter() {
                    push_packet(&vtx, &vsx, p, pk.timestamp(), pk.data());
                }
            })
            .map_err(|e| anyhow!("virtual destination error {e}"))?;
        let mut m = Midi {
            client,
            out_port,
            virt_out,
            _virt_in: virt_in,
            in_ports: Vec::new(),
            outputs: Vec::new(),
            config: PortConfig { outputs: vec![], inputs: vec![] },
            in_tx,
            virt_in_port,
            setup_changed,
        };
        m.apply_config(config)?;
        Ok((m, in_rx))
    }

    pub fn config(&self) -> &PortConfig {
        &self.config
    }

    pub fn num_outputs(&self) -> usize {
        self.outputs.len()
    }

    /// (Re)resolve the port table. Also call after hot-plug.
    pub fn apply_config(&mut self, config: PortConfig) -> Result<()> {
        self.outputs = config
            .outputs
            .iter()
            .map(|a| match a {
                OutAssign::None => OutTarget::None,
                OutAssign::Virtual => OutTarget::Virtual,
                OutAssign::Endpoint { name, unique_id } => {
                    find_destination(name, *unique_id).map(OutTarget::Dest).unwrap_or(OutTarget::None)
                }
            })
            .collect();
        // Inputs: one legacy input port per SpG input so the callback knows the port number.
        self.in_ports.clear();
        self.virt_in_port.store(0, Ordering::Relaxed);
        for (i, a) in config.inputs.iter().enumerate() {
            let pnum = (i + 1) as u8;
            let sources: Vec<Source> = match a {
                InAssign::None => vec![],
                InAssign::Virtual => {
                    self.virt_in_port.store(pnum, Ordering::Relaxed);
                    vec![]
                }
                InAssign::AllSources => Sources
                    .into_iter()
                    .filter(|s| s.display_name().map(|n| !n.starts_with(VIRTUAL_OUT_NAME)).unwrap_or(true))
                    .collect(),
                InAssign::Endpoint { name, unique_id } => find_source(name, *unique_id).into_iter().collect(),
            };
            if sources.is_empty() {
                continue;
            }
            let tx = self.in_tx.clone();
            let sx: Mutex<Option<Vec<u8>>> = Mutex::new(None);
            #[allow(deprecated)]
            let port = self
                .client
                .input_port(&format!("SPG input {pnum}"), move |pl| {
                    for pk in pl.iter() {
                        push_packet(&tx, &sx, pnum, pk.timestamp(), pk.data());
                    }
                })
                .map_err(|e| anyhow!("input port error {e}"))?;
            for s in &sources {
                let _ = port.connect_source(s);
            }
            self.in_ports.push(port);
        }
        self.config = config;
        self.setup_changed.store(false, Ordering::Relaxed);
        Ok(())
    }

    /// Re-resolve endpoints after a setup change.
    pub fn refresh(&mut self) -> Result<()> {
        let c = self.config.clone();
        self.apply_config(c)
    }

    /// Whether `port` (1-based) currently goes anywhere.
    pub fn port_active(&self, port: u8) -> bool {
        matches!(self.outputs.get(port as usize - 1), Some(OutTarget::Virtual | OutTarget::Dest(_)))
    }

    /// Send bytes on a 1-based port at a host time (0 = now).
    /// Destinations are scheduled by CoreMIDI; the virtual source is sent immediately
    /// (callers should send virtual-port data just in time).
    pub fn send(&self, port: u8, host_time: u64, bytes: &[u8]) {
        let Some(t) = self.outputs.get((port as usize).wrapping_sub(1)) else { return };
        let pb = PacketBuffer::new(host_time, bytes);
        match t {
            OutTarget::None => {}
            OutTarget::Virtual => {
                let _ = self.virt_out.received(&pb);
            }
            OutTarget::Dest(d) => {
                let _ = self.out_port.send(d, &pb);
            }
        }
    }

    pub fn is_virtual(&self, port: u8) -> bool {
        matches!(self.outputs.get((port as usize).wrapping_sub(1)), Some(OutTarget::Virtual))
    }

    /// Unschedule everything pending (used on Stop).
    pub fn flush(&self) {
        for t in &self.outputs {
            if let OutTarget::Dest(d) = t {
                let _ = d.flush();
            }
        }
    }
}

fn push_packet(tx: &crossbeam_channel::Sender<InMsg>, sysex: &Mutex<Option<Vec<u8>>>, port: u8, ts: u64, data: &[u8]) {
    let mut sx = sysex.lock().unwrap_or_else(|e| e.into_inner());
    split_messages(&mut sx, data, |bytes| {
        let _ = tx.send(InMsg { port, host_time: ts, bytes });
    });
}

/// Split a packet into messages. A System Exclusive message may continue over several
/// packets (`sysex` holds it until F7); real-time bytes inside it are passed on at once.
/// Running status is not used by CoreMIDI.
pub fn split_messages(sysex: &mut Option<Vec<u8>>, data: &[u8], mut emit: impl FnMut(Vec<u8>)) {
    let mut i = 0;
    while i < data.len() {
        let b = data[i];
        if let Some(buf) = sysex.as_mut() {
            if b >= 0xF8 {
                emit(vec![b]);
                i += 1;
                continue;
            }
            if b < 0x80 || b == 0xF7 {
                buf.push(b);
                i += 1;
                if b == 0xF7 || buf.len() >= 1 << 20 {
                    emit(sysex.take().unwrap());
                }
                continue;
            }
            // Another status byte ends an unterminated SysEx.
            emit(sysex.take().unwrap());
        }
        if b == 0xF0 {
            *sysex = Some(vec![0xF0]);
            i += 1;
            continue;
        }
        if b < 0x80 {
            i += 1;
            continue;
        }
        let end = (i + msg_len(b)).min(data.len());
        emit(data[i..end].to_vec());
        i = end;
    }
}

pub fn msg_len(status: u8) -> usize {
    match status & 0xF0 {
        0x80 | 0x90 | 0xA0 | 0xB0 | 0xE0 => 3,
        0xC0 | 0xD0 => 2,
        _ => match status {
            0xF1 | 0xF3 => 2,
            0xF2 => 3,
            _ => 1,
        },
    }
}

#[cfg(test)]
mod split_tests {
    use super::split_messages;

    #[test]
    fn sysex_over_packets_and_realtime() {
        let mut st = None;
        let mut out = vec![];
        split_messages(&mut st, &[0x90, 60, 100, 0xF0, 0x43, 0x10], |m| out.push(m));
        split_messages(&mut st, &[0x01, 0xF8, 0x02, 0xF7, 0xFE], |m| out.push(m));
        assert_eq!(out, vec![vec![0x90, 60, 100], vec![0xF8], vec![0xF0, 0x43, 0x10, 0x01, 0x02, 0xF7], vec![0xFE]]);
    }
}
