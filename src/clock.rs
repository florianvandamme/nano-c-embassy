use embedded_graphics::{
    Drawable,
    geometry::{Dimensions, Point},
    text::{Alignment, Text},
};
use epd_waveshare::{color::Color, epd7in5_v2::Display7in5};
use u8g2_fonts::{U8g2TextStyle, fonts::u8g2_font_logisoso92_tn};

pub fn draw_clock(_: u32, display: &mut Display7in5) {
    let style = U8g2TextStyle::new(u8g2_font_logisoso92_tn, Color::White);
    Text::with_alignment(
        "05:28",
        display.bounding_box().center() + Point::new(0, 48),
        style,
        Alignment::Center,
    )
    .draw(display);
}
