use core::fmt::Write;
use embassy_nrf::twim::Twim;
use embassy_time::Timer;
use embedded_graphics::geometry::Point;
use epd_waveshare::epd7in5_v2::Display7in5;
use heapless::String;

use crate::{
    display::{Font, render_message},
    state::{DISPLAY_UPDATE, STATE},
};

const HS3003_ADDR: u8 = 0x44;
const RAW_MAX: f32 = 16383.0;

#[embassy_executor::task]
pub async fn measure_environment(mut twim: Twim<'static>) {
    // Allow sensor startup after VDD_ENV power-on.
    Timer::after_millis(10).await;

    let mut buffer = [0u8; 4];

    loop {
        if twim.write(HS3003_ADDR, &[]).await.is_ok() {
            // 14-bit humidity + temperature conversion takes up to ~34 ms.
            Timer::after_millis(35).await;

            if twim.read(HS3003_ADDR, &mut buffer).await.is_ok() {
                let status = buffer[0] >> 6;

                if status == 0 {
                    let raw_humidity = (((buffer[0] & 0x3F) as u16) << 8) | (buffer[1] as u16);
                    let raw_temp = (((buffer[2] as u16) << 8) | (buffer[3] as u16)) >> 2;

                    let humidity_pct = (raw_humidity as f32 / RAW_MAX) * 100.0;
                    let temp_c = (raw_temp as f32 / RAW_MAX) * 165.0 - 40.0;

                    let temperature_tenths = libm::roundf(temp_c * 10.0) as i16;
                    let humidity = libm::roundf(humidity_pct) as u8;

                    let mut state = STATE.lock().await;

                    if state.temperature_tenths != Some(temperature_tenths)
                        || state.humidity != Some(humidity)
                    {
                        state.temperature_tenths = Some(temperature_tenths);
                        state.humidity = Some(humidity);
                        DISPLAY_UPDATE.signal(());
                    }
                }
            }
        }

        Timer::after_secs(15).await;
    }
}

pub fn draw_environment(
    temperature_tenths: Option<i16>,
    humidity: Option<u8>,
    screen: &mut Display7in5,
) {
    let mut text = String::<24>::new();

    match temperature_tenths {
        Some(tenths) => {
            let sign = if tenths < 0 { "-" } else { "" };
            let abs = tenths.abs();
            let _ = write!(text, "{}{}.{} C", sign, abs / 10, abs % 10);
        }
        None => {
            let _ = text.push_str("--.- C");
        }
    }

    let _ = text.push_str("  ");

    match humidity {
        Some(h) => {
            let _ = write!(text, "{}%", h);
        }
        None => {
            let _ = text.push_str("--%");
        }
    }

    render_message(screen, &text, Point::new(92, 8), Some(Font::Regular));
}
