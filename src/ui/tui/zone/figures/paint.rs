// Painting one decoded picture into the cells a page granted it, through whatever graphics protocol this terminal speaks.

use std::sync::OnceLock;

use image::DynamicImage;
use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use ratatui_image::picker::Picker;
use ratatui_image::picker::cap_parser::QueryStdioOptions;
use ratatui_image::protocol::StatefulProtocol;
use ratatui_image::{Resize, ResizeEncodeRender};

use crate::ui::tui::term::Picture;

// The terminal's own graphics ability, asked once, the first time a picture is about to be drawn.
static PICKER: OnceLock<Picker> = OnceLock::new();

fn picker() -> &'static Picker {
    PICKER.get_or_init(|| {
        #[cfg(not(windows))]
        let options = QueryStdioOptions {
            stdio: QueryStdioOptions::stdio_dev_tty().ok(),
            ..Default::default()
        };
        #[cfg(windows)]
        let options = QueryStdioOptions::default();
        Picker::from_query_stdio_with_options(options).unwrap_or_else(|_| Picker::halfblocks())
    })
}

// One picture, settled inside the cells its page granted it.
pub struct Painting {
    proto: StatefulProtocol,
    area: Rect,
}

impl Painting {
    // Keep the picture's own proportions inside `area`, and centre what is left over.
    pub fn new(image: DynamicImage, area: Rect) -> Painting {
        Painting {
            proto: picker().new_resize_protocol(image),
            area,
        }
    }
}

impl Picture for Painting {
    fn paint(&mut self, buf: &mut Buffer) {
        if self.area.width == 0 || self.area.height == 0 {
            return;
        }
        let fit = Resize::Fit(None);
        let room = Size::new(self.area.width, self.area.height);
        let size = self.proto.size_for(fit.clone(), room);
        let rect = centred(self.area, size);
        self.proto.resize_encode_render(&fit, rect, buf);
    }
}

// The biggest box of `size` cells in the middle of `area`.
fn centred(area: Rect, size: Size) -> Rect {
    let width = size.width.min(area.width);
    let height = size.height.min(area.height);
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}
