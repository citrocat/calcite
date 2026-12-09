#![cfg_attr(not(feature = "gui"), allow(dead_code))]

mod settings;
#[cfg(feature = "gui")]
mod window;

use std::net::{Ipv4Addr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub use settings::GuiSettings;

use crate::messages::EventSender;

#[cfg(feature = "gui")]
const THREAD_NAME: &str = "AWT-EventQueue-0";
const LAN_PROBE: (Ipv4Addr, u16) = (Ipv4Addr::new(192, 0, 2, 1), 9);
const LOCAL_HOST: &str = "localhost";

#[derive(Clone)]
pub struct PlayerEntry {
    pub name: String,
    pub operator: bool,
}

#[derive(Clone)]
pub struct Completion {
    pub command: String,
    pub start: usize,
    pub options: Vec<String>,
}

pub struct Link {
    player_list_ticks: u32,
    players: Mutex<Vec<PlayerEntry>>,
    average_tick_nanos: AtomicU64,
    address: Mutex<Option<String>>,
    completion: Mutex<Option<Completion>>,
    repaint: Mutex<Option<Box<dyn Fn() + Send>>>,
    stopped: AtomicBool,
}

impl Link {
    pub fn lists_players_at(&self, tick: u32) -> bool {
        tick.is_multiple_of(self.player_list_ticks)
    }

    pub fn set_players(&self, entries: Vec<PlayerEntry>) {
        if let Ok(mut players) = self.players.lock() {
            *players = entries;
        }
        self.request_repaint();
    }

    pub fn set_average_tick(&self, nanos: u64) {
        self.average_tick_nanos.store(nanos, Ordering::Relaxed);
    }

    pub fn set_running(&self, server_ip: &str, port: i32) {
        let host = if server_ip.is_empty() { lan_address().unwrap_or_else(|| LOCAL_HOST.to_owned()) } else { server_ip.to_owned() };
        if let Ok(mut address) = self.address.lock() {
            *address = Some(format!("{host}:{port}"));
        }
        self.request_repaint();
    }

    pub fn set_completion(&self, completion: Completion) {
        if let Ok(mut current) = self.completion.lock() {
            *current = Some(completion);
        }
        self.request_repaint();
    }

    fn request_repaint(&self) {
        if let Ok(repaint) = self.repaint.lock()
            && let Some(repaint) = repaint.as_ref()
        {
            repaint();
        }
    }
}

#[cfg(feature = "gui")]
impl Link {
    fn new(player_list_ticks: u32) -> Link {
        Link {
            player_list_ticks,
            players: Mutex::default(),
            average_tick_nanos: AtomicU64::default(),
            address: Mutex::default(),
            completion: Mutex::default(),
            repaint: Mutex::default(),
            stopped: AtomicBool::new(false),
        }
    }

    fn repaint_with(&self, repaint: impl Fn() + Send + 'static) {
        if let Ok(mut current) = self.repaint.lock() {
            *current = Some(Box::new(repaint));
        }
    }

    fn players(&self) -> Vec<PlayerEntry> {
        self.players.lock().map(|players| players.clone()).unwrap_or_default()
    }

    fn average_tick_nanos(&self) -> u64 {
        self.average_tick_nanos.load(Ordering::Relaxed)
    }

    fn address(&self) -> Option<String> {
        self.address.lock().ok().and_then(|address| address.clone())
    }

    fn completion_for(&self, command: &str) -> Option<Completion> {
        self.completion.lock().ok().and_then(|completion| completion.as_ref().filter(|completion| completion.command == command).cloned())
    }

    fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    #[cfg(target_os = "macos")]
    fn mark_stopped(&self) {
        self.stopped.store(true, Ordering::Relaxed);
        self.request_repaint();
    }
}

fn lan_address() -> Option<String> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(LAN_PROBE).ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_unspecified()).then(|| ip.to_string())
}

pub fn wanted(nogui: bool) -> bool {
    cfg!(feature = "gui") && !nogui && !headless()
}

fn headless() -> bool {
    cfg!(all(unix, not(target_os = "macos"))) && std::env::var_os("DISPLAY").is_none_or(|display| display.is_empty())
}

#[cfg(all(feature = "gui", target_os = "macos"))]
pub type MainThreadLaunch = (GuiSettings, Arc<Link>, EventSender);

#[cfg(all(feature = "gui", target_os = "macos"))]
static MACOS_LAUNCH: Mutex<Option<std::sync::mpsc::Sender<MainThreadLaunch>>> = Mutex::new(None);

#[cfg(all(feature = "gui", target_os = "macos"))]
static MACOS_LINK: Mutex<Option<Arc<Link>>> = Mutex::new(None);

#[cfg(all(feature = "gui", target_os = "macos"))]
pub fn prepare_main_thread() -> std::sync::mpsc::Receiver<MainThreadLaunch> {
    let (tx, rx) = std::sync::mpsc::channel();
    if let Ok(mut slot) = MACOS_LAUNCH.lock() {
        *slot = Some(tx);
    }
    rx
}

#[cfg(all(feature = "gui", target_os = "macos"))]
pub fn finish_main_thread() {
    if let Ok(mut slot) = MACOS_LAUNCH.lock() {
        *slot = None;
    }
    if let Ok(mut slot) = MACOS_LINK.lock()
        && let Some(link) = slot.take()
    {
        link.mark_stopped();
    }
}

#[cfg(all(feature = "gui", target_os = "macos"))]
pub fn run_on_main_thread((settings, link, events): MainThreadLaunch) {
    let _ = THREAD_NAME;
    window::run(settings, link, events);
}

#[cfg(all(feature = "gui", target_os = "macos"))]
pub fn show(settings: &GuiSettings, events: EventSender) -> Option<Arc<Link>> {
    let link = Arc::new(Link::new(settings.stats.player_list_ticks));
    let sent = MACOS_LAUNCH
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
        .is_some_and(|tx| tx.send((settings.clone(), Arc::clone(&link), events)).is_ok());
    if sent {
        if let Ok(mut active) = MACOS_LINK.lock() {
            *active = Some(Arc::clone(&link));
        }
        calcite_console::detach_own_console();
        Some(link)
    } else {
        crate::log::error("Couldn't build server GUI: main thread receiver unavailable");
        None
    }
}

#[cfg(all(feature = "gui", not(target_os = "macos")))]
pub fn show(settings: &GuiSettings, events: EventSender) -> Option<Arc<Link>> {
    let link = Arc::new(Link::new(settings.stats.player_list_ticks));
    let window_link = Arc::clone(&link);
    let settings = settings.clone();
    let started = std::thread::Builder::new().name(THREAD_NAME.to_owned()).spawn(move || window::run(settings, window_link, events));
    match started {
        Ok(_) => {
            calcite_console::detach_own_console();
            Some(link)
        }
        Err(error) => {
            crate::log::error(&format!("Couldn't build server GUI: {error}"));
            None
        }
    }
}

#[cfg(not(feature = "gui"))]
pub fn show(_settings: &GuiSettings, _events: EventSender) -> Option<Arc<Link>> {
    None
}
