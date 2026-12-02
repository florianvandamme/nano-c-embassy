use embassy_nrf::pdm::Pdm;
use embassy_time::Timer;
use embedded_graphics::{
    Drawable,
    geometry::{Point, Size},
    primitives::{Primitive, PrimitiveStyleBuilder, Rectangle},
};
use epd_waveshare::{color::Color, epd7in5_v2::Display7in5};

use crate::state::{DISPLAY_UPDATE, STATE};

#[embassy_executor::task]
pub async fn measure_sound_level(mut microphone: Pdm<'static>) {
    const SAMPLES: usize = 256;
    let mut buffer = [0i16; SAMPLES];

    loop {
        if microphone.sample(&mut buffer).await.is_ok() {
            let mut sum = 0.0f32;

            for sample in buffer.iter() {
                let x = *sample as f32;
                sum += x * x;
            }

            let rms = libm::sqrtf(sum / SAMPLES as f32) as i32;

            let sound_level = match rms {
                ..10 => 0,
                10..100 => 1,
                100..500 => 2,
                500..10000 => 3,
                10000.. => 4,
            };

            {
                let mut state = STATE.lock().await;

                if state.sound_level != sound_level {
                    state.sound_level = sound_level;
                    DISPLAY_UPDATE.signal(());
                }
            }
        }

        Timer::after_secs(15).await;
    }
}

const MAX_SOUND_LEVEL: u8 = 4;
const BOX_SIZE: u32 = 15;
const BOX_GAP: i32 = 5;

pub fn draw_sound_level(sound_level: u8, screen: &mut Display7in5) {
    let origin = Point::new(5, 5);

    for i in 0..MAX_SOUND_LEVEL {
        let style = PrimitiveStyleBuilder::new()
            .stroke_color(Color::White)
            .stroke_width(1)
            .fill_color(if i < sound_level {
                Color::White
            } else {
                Color::Black
            })
            .build();

        let _ = Rectangle::new(
            origin + Point::new((i as i32) * (BOX_SIZE as i32 + BOX_GAP), 0),
            Size::new(BOX_SIZE, BOX_SIZE),
        )
        .into_styled(style)
        .draw(screen);
    }
}
