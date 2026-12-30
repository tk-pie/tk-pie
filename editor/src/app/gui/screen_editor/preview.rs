use egui::{Color32, Rect, Sense, Ui, Vec2};
use tk_pie::niceview::{DISP_HEIGHT, DISP_WIDTH, KeyboardDisplay, color::Color};

/// Screen pixels to editor pixels.
const SCALE: f32 = 4.0;
const WHITE: Color32 = Color32::from_rgb(160, 230, 180);
const BLACK: Color32 = Color32::from_rgb(20, 40, 30);

/// A display that keeps its pixels in memory, so the preview is drawn by the same code as the
/// keyboard. `true` is white, `false` is green.
pub struct Preview {
    pixels: [[bool; DISP_HEIGHT]; DISP_WIDTH],
}

impl Preview {
    pub fn new() -> Self {
        Self {
            pixels: [[false; DISP_HEIGHT]; DISP_WIDTH],
        }
    }

    pub fn paint(&self, ui: &mut Ui) {
        let size = Vec2::new(DISP_WIDTH as f32, DISP_HEIGHT as f32) * SCALE;
        let (response, painter) = ui.allocate_painter(size, Sense::hover());
        let origin = response.rect.min;

        for (x, column) in self.pixels.iter().enumerate() {
            for (y, &on) in column.iter().enumerate() {
                let min = origin + Vec2::new(x as f32, y as f32) * SCALE;
                let color = if on { WHITE } else { BLACK };
                painter.rect_filled(Rect::from_min_size(min, Vec2::splat(SCALE)), 0.0, color);
            }
        }
    }
}

impl KeyboardDisplay for Preview {
    async fn clear_display(&mut self) {
        self.fill_white();
    }

    async fn flush(&mut self) {}

    fn fill_white(&mut self) {
        self.pixels = [[true; DISP_HEIGHT]; DISP_WIDTH];
    }

    fn draw_pixel(&mut self, x: usize, y: usize, color: Color) {
        if x < DISP_WIDTH && y < DISP_HEIGHT {
            self.pixels[x][y] = matches!(color, Color::White);
        }
    }

    async fn write(&mut self, _data: &[u8]) {}
}
