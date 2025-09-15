use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, read};
use std::cmp::min;
use std::panic::{set_hook, take_hook};

use crate::terminal::{Terminal, TerminalSize};

const WELCOME_MESSAGE: &str = "txty";
const GOODBYE_MESSAGE: &str = "Goodbye!\r\n";

#[derive(Debug, Copy, Clone)]
struct Position {
    x: u16,
    y: u16,
}

impl Default for Position {
    fn default() -> Self {
        Self { x: 0, y: 0 }
    }
}

struct Buffer {
    lines: Vec<String>,
    max_width: usize,
}

impl Buffer {
    pub fn default() -> Buffer {
        Buffer { lines: Vec::new(), max_width: 0 }
    }
    pub fn read_line(&self, line: usize) -> Option<String> {
        self.lines.get(line).cloned()
    }

    pub fn write_line(&mut self, string: String) {
        if string.len() > self.max_width {
            self.max_width = string.len();
        }

        self.lines.push(string);
    }

    pub fn is_empty(&self) -> bool {
        self.lines.len() < 1
    }

    pub fn width(&self) -> usize {
        self.max_width
    }

    pub fn length(&self) -> usize {
        self.lines.len()
    }
}

struct View {
    buffer: Buffer,
    scroll_offset: Position,
    size: TerminalSize,
    needs_redraw: bool,
}

impl View {
    pub fn render_line(at: usize, line: &str) -> Result<(), std::io::Error> {
        Terminal::move_cursor(0, u16::try_from(at).unwrap())?;
        Terminal::clear_current_line()?;
        Terminal::print(line)?;
        Ok(())
    }

    pub fn resize(&mut self, to: TerminalSize) {
        self.size = to;
        self.needs_redraw = true;
    }

    pub fn render(&mut self) -> Result<(), std::io::Error> {
        if !self.needs_redraw {
            return Ok(());
        }

        let width = self.size.width() as usize;
        let height = self.size.height() as usize;
        let scroll_x = self.scroll_offset.x as usize;
        let scroll_y = self.scroll_offset.y as usize;

        if width == 0 || height == 0 {
            return Ok(());
        }

        Terminal::change_cursor_visibility(false)?;

        if self.buffer.is_empty() {
            Self::display_welcome()?;
        }

        for current_row in 0..height {
            let line_to_read = current_row.saturating_add(scroll_y);
            if let Some(line) = self.buffer.read_line(line_to_read) {
                let line_width = width.saturating_add(scroll_x);

                // Take a slice of the string at the scroll position
                let truncated_line = if line.len() >= line_width {
                    &line[scroll_x..line_width]
                } else if line.len() >= scroll_x {
                    &line[scroll_x..]
                } else {
                    "" 
                };
                
                Self::render_line(current_row, truncated_line)?;
            } else {
                Self::render_line(current_row, "~")?;
            }
        }

        Terminal::change_cursor_visibility(true)?;
        Terminal::flush()?;

        self.needs_redraw = false;
        Ok(())
    }

    fn display_welcome() -> Result<(), std::io::Error> {
        let size = Terminal::size();
        let length: u16 = u16::try_from(WELCOME_MESSAGE.len()).unwrap();
        let x = (size.width() - length) / 2;
        let y = size.height() / 2;

        Terminal::move_cursor(x, y)?;
        Terminal::print(WELCOME_MESSAGE)?;

        Ok(())
    }

    pub fn scroll(&mut self, x: i32, y: i32) {
        // Because x and y can be negative, we want their magnitude
        let x_u16 = u16::try_from(x.wrapping_abs()).unwrap();
        let y_u16 = u16::try_from(y.wrapping_abs()).unwrap();

        let max_x_scroll = u16::try_from(self.buffer.width()).unwrap().saturating_sub(self.size.width());
        let max_y_scroll = u16::try_from(self.buffer.length()).unwrap().saturating_sub(self.size.height());

        if x.is_negative() {   
            self.scroll_offset.x = self.scroll_offset.x.saturating_sub(x_u16);
        } else {
            self.scroll_offset.x = self.scroll_offset.x.saturating_add(x_u16);
        }

        if y.is_negative() {
            self.scroll_offset.y = self.scroll_offset.y.saturating_sub(y_u16);
        } else {
            self.scroll_offset.y = self.scroll_offset.y.saturating_add(y_u16);
        }

        if self.scroll_offset.x > max_x_scroll {
            self.scroll_offset.x = max_x_scroll;
        }

        if self.scroll_offset.y > max_y_scroll {
            self.scroll_offset.y = max_y_scroll;
        }

        self.needs_redraw = true;
    }
}

impl Default for View {
    fn default() -> Self {
        Self {
            buffer: Buffer::default(),
            scroll_offset: Position::default(),
            size: Terminal::size(),
            needs_redraw: true,
        }
    }
}

pub struct Editor {
    cursor_pos: Position,
    should_quit: bool,
    view: View,
}

impl Editor {
    pub fn new() -> Result<Self, std::io::Error> {
        let current_hook = take_hook();
        set_hook(Box::new(move |panic_info| {
            let _ = Terminal::cleanup();
            current_hook(panic_info);
        }));

        Ok(Self {
            cursor_pos: Position::default(),
            should_quit: false,
            view: View::default(),
        })
    }

    pub fn load_file(&mut self, filename: &str) -> Result<(), std::io::Error> {
        let contents = std::fs::read_to_string(filename)?;
        for line in contents.lines() {
            self.view.buffer.write_line(String::from(line));
        }

        Ok(())
    }

    pub fn run(&mut self) {
        Terminal::initialize().unwrap();
        self.refresh_screen().unwrap();
        self.move_cursor(Position { x: 0, y: 0 }).unwrap();
        Terminal::flush().unwrap();
        let result = self.repl();
        Terminal::cleanup().unwrap();
        result.unwrap();
    }

    fn move_cursor(&mut self, position: Position) -> Result<(), std::io::Error> {
        self.cursor_pos = position;
        Terminal::move_cursor(self.cursor_pos.x, self.cursor_pos.y)
    }

    fn repl(&mut self) -> Result<(), std::io::Error> {
        loop {
            self.refresh_screen()?;

            if self.should_quit {
                break;
            }

            match read() {
                Ok(event) => self.evaluate_event(event),
                Err(err) => {
                    #[cfg(debug_assertions)]
                    {
                        panic!("Could not read event: {err:?}");
                    }
                }
            }
        }

        Ok(())
    }

    // Passing by value should be fine, it greatly simplifies the matching
    // and because Event is not that large, the performance overhead should
    // be negligible.
    #[allow(clippy::needless_pass_by_value)]
    fn evaluate_event(&mut self, event: Event) {
        match event {
            Event::Key(KeyEvent {
                code,
                kind: KeyEventKind::Press,
                modifiers,
                ..
            }) => match (code, modifiers) {
                (KeyCode::Char('q'), KeyModifiers::CONTROL) => {
                    self.should_quit = true;
                }
                (
                    KeyCode::Up
                    | KeyCode::Down
                    | KeyCode::Left
                    | KeyCode::Right
                    | KeyCode::PageUp
                    | KeyCode::PageDown
                    | KeyCode::Home
                    | KeyCode::End,
                    _,
                ) => {
                    self.move_point(code);
                }
                _ => {}
            },
            Event::Resize(width, height) => {
                self.view.resize(TerminalSize::from(width, height));
            }
            _ => {}
        }
    }

    fn move_point(&mut self, keycode: KeyCode) {
        match keycode {
            KeyCode::Up => {
                if self.cursor_pos.y == 0 {
                    self.view.scroll(0, -1);
                }
                self.cursor_pos.y = self.cursor_pos.y.saturating_sub(1);
            }
            KeyCode::Down => {
                if self.cursor_pos.y == Terminal::size().height() - 1 {
                    self.view.scroll(0, 1);
                }
                self.cursor_pos.y = min(
                    self.view.size.height().saturating_sub(1),
                    self.cursor_pos.y.saturating_add(1),
                );
                
            }
            KeyCode::Left => {
                if self.cursor_pos.x == 0 {
                    self.view.scroll(-1, 0);
                }
                self.cursor_pos.x = self.cursor_pos.x.saturating_sub(1);
            }
            KeyCode::Right => {
                if self.cursor_pos.x == Terminal::size().width() - 1 {
                    self.view.scroll(1, 0);
                }
                self.cursor_pos.x = min(
                    self.view.size.width().saturating_sub(1),
                    self.cursor_pos.x.saturating_add(1),
                );
            }
            KeyCode::PageUp => {
                self.cursor_pos.y = 0;
            }
            KeyCode::PageDown => {
                self.cursor_pos.y = self.view.size.height().saturating_sub(1);
            }
            KeyCode::Home => {
                self.cursor_pos.x = 0;
            }
            KeyCode::End => {
                self.cursor_pos.x = self.view.size.height().saturating_sub(1);
            }
            _ => {}
        }
    }

    fn refresh_screen(&mut self) -> Result<(), std::io::Error> {
        self.view.render()?;

        if self.cursor_pos.x >= Terminal::size().width() - 1 {
            self.cursor_pos.x = Terminal::size().width() - 1;
        }
        if self.cursor_pos.y >= Terminal::size().height() - 1 {
            self.cursor_pos.y = Terminal::size().height() - 1;
        }

        self.move_cursor(self.cursor_pos)?;

        Terminal::flush()?;

        Ok(())
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        let _ = Terminal::cleanup();
        if self.should_quit {
            let _ = Terminal::print(GOODBYE_MESSAGE);
        }
    }
}
