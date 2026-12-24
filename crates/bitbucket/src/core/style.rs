#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub colored: bool,
}

impl Style {
    pub fn red(self, text: &str) -> String {
        self.paint(text, 31, 39)
    }

    pub fn green(self, text: &str) -> String {
        self.paint(text, 32, 39)
    }

    pub fn blue(self, text: &str) -> String {
        self.paint(text, 34, 39)
    }

    pub fn cyan(self, text: &str) -> String {
        self.paint(text, 36, 39)
    }

    pub fn dim(self, text: &str) -> String {
        self.paint(text, 2, 22)
    }

    fn paint(self, text: &str, open: u8, close: u8) -> String {
        if self.colored && !text.is_empty() {
            format!("\x1b[{open}m{text}\x1b[{close}m")
        } else {
            text.to_owned()
        }
    }
}
