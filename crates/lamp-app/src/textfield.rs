//! A one-line text box (GPUI has no built-in one): type, paste, backspace, Enter.

use gpui::KeyDownEvent;

#[derive(Default)]
pub struct TextField {
    pub text: String,
}

pub enum Outcome {
    Changed,
    Submit,
    Ignored,
}

impl TextField {
    pub fn key(&mut self, e: &KeyDownEvent, clipboard: impl FnOnce() -> Option<String>, digits_only: bool) -> Outcome {
        let k = &e.keystroke;
        let ctrl = k.modifiers.control || k.modifiers.platform;
        match k.key.as_str() {
            "enter" => return Outcome::Submit,
            "backspace" if ctrl => self.text.clear(),
            "backspace" => {
                self.text.pop();
            }
            "escape" => self.text.clear(),
            "v" if ctrl => {
                if let Some(t) = clipboard() {
                    let line = t.lines().next().unwrap_or("").to_string();
                    self.push(&line, digits_only);
                }
            }
            _ if !ctrl => match &k.key_char {
                Some(c) => self.push(&c.clone(), digits_only),
                None => return Outcome::Ignored,
            },
            _ => return Outcome::Ignored,
        }
        Outcome::Changed
    }

    fn push(&mut self, s: &str, digits_only: bool) {
        if digits_only {
            self.text.extend(s.chars().filter(|c| c.is_ascii_digit()));
        } else {
            self.text.push_str(s);
        }
    }
}
