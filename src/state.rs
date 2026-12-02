use embassy_sync::{blocking_mutex::raw::ThreadModeRawMutex, mutex::Mutex, signal::Signal};
use heapless::{String, Vec};

pub struct State {
    pub messages: Vec<String<64>, 5>,
    pub sound_level: u8,
    pub temperature_tenths: Option<i16>,
    pub humidity: Option<u8>,
}

pub static STATE: Mutex<ThreadModeRawMutex, State> = Mutex::new(State {
    messages: Vec::new(),
    sound_level: 0,
    temperature_tenths: None,
    humidity: None,
});
pub static DISPLAY_UPDATE: Signal<ThreadModeRawMutex, ()> = Signal::new();
