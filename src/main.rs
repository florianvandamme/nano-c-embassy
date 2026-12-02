#![no_std]
#![no_main]

mod clock;
mod debug;
mod display;
mod environment;
mod sound;
mod state;

use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_nrf::{
    bind_interrupts,
    gpio::{Input, Level, Output, OutputDrive, Pull},
    pdm::{self, Pdm},
    peripherals,
    spim::{self, Spim},
    twim::{self, Twim},
};

use embassy_time::{Delay, Timer};
use embedded_hal_bus::spi::ExclusiveDevice;
use epd_waveshare::{epd7in5_v2::Epd7in5, prelude::WaveshareDisplay};
use heapless::{String, format};
use panic_probe as _;

use crate::{
    debug::publish_debug_message, display::display_task, environment::measure_environment,
    sound::measure_sound_level,
};

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = embassy_nrf::init(Default::default());

    bind_interrupts!(struct Irqs {
        TWISPI0 => spim::InterruptHandler<peripherals::TWISPI0>;
        TWISPI1 => twim::InterruptHandler<peripherals::TWISPI1>;
        PDM => pdm::InterruptHandler<peripherals::PDM>;
    });

    let busy = Input::new(p.P0_23, Pull::None); // BUSY (P0.23) - D7
    let cs = Output::new(p.P1_02, Level::High, OutputDrive::Standard); // CS (P1.02) - D10
    let dc = Output::new(p.P0_27, Level::Low, OutputDrive::Standard); // DC (P0.27) - D9
    let rst = Output::new(p.P0_21, Level::Low, OutputDrive::Standard); // RST (P0.21) - D8
    let pwr = Output::new(p.P1_14, Level::High, OutputDrive::Standard); // PWR (P1.14) - D6

    let mut config = spim::Config::default();
    config.frequency = spim::Frequency::M4;
    config.mode = spim::MODE_0;
    config.bit_order = spim::BitOrder::MsbFirst;

    let spim = Spim::new_txonly(p.TWISPI0, Irqs, p.P0_13, p.P1_01, config);
    let mut spi = ExclusiveDevice::new_no_delay(spim, cs).unwrap();
    let mut delay = Delay;

    let epd7in5 = Epd7in5::new(&mut spi, busy, dc, rst, &mut delay, None).expect("to work");

    // Microphone initialization
    let _mic_power = Output::new(p.P0_17, Level::High, OutputDrive::Standard);
    let mut pdm = Pdm::new(p.PDM, Irqs, p.P0_26, p.P0_25, pdm::Config::default());
    pdm.start().await;

    // Environmental sensor (HS3003) on internal I2C1 bus
    let _env_power = Output::new(p.P0_22, Level::High, OutputDrive::Standard);
    let _i2c_pullup = Output::new(p.P1_00, Level::High, OutputDrive::Standard);
    let twim = Twim::new(
        p.TWISPI1,
        Irqs,
        p.P0_14,
        p.P0_15,
        twim::Config::default(),
        &mut [],
    );

    spawner.spawn(display_task(epd7in5, spi, delay, pwr).unwrap());
    spawner.spawn(measure_sound_level(pdm).unwrap());
    spawner.spawn(measure_environment(twim).unwrap());

    loop {
        Timer::after_secs(15).await;
    }
}
