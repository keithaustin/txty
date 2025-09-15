use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::{Command, queue};
use crossterm::style::Print;
use crossterm::terminal::{
    Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, 
    disable_raw_mode, enable_raw_mode,
};
use std::io::{Write, stdout};

pub struct TerminalSize {
    width: u16,
    height: u16,
}

impl TerminalSize {
    pub fn from(width: u16, height: u16) -> Self {
        Self { width, height }
    }
    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }
}
pub struct Terminal {}

impl Terminal {
    pub fn initialize() -> Result<(), std::io::Error> {
        enable_raw_mode()?;
        Self::enter_alternate_screen()?;
        Self::clear_screen()?;
        Self::flush()?;
        Ok(())
    }

    pub fn cleanup() -> Result<(), std::io::Error> {
        Self::change_cursor_visibility(true)?;
        Self::leave_alternate_screen()?;
        Self::flush()?;
        disable_raw_mode()?;
        Ok(())
    }

    pub fn enter_alternate_screen() -> Result<(), std::io::Error> {
        Self::queue_command(EnterAlternateScreen)?;
        Ok(())
    }

    pub fn leave_alternate_screen() -> Result<(), std::io::Error> {
        Self::queue_command(LeaveAlternateScreen)?;
        Ok(())
    }

    pub fn flush() -> Result<(), std::io::Error> {
        stdout().flush()
    }

    pub fn change_cursor_visibility(visible: bool) -> Result<(), std::io::Error> {
        if visible {
            queue!(stdout(), Show)?;
        } else {
            queue!(stdout(), Hide)?;
        }
        Ok(())
    }

    pub fn move_cursor(x: u16, y: u16) -> Result<(), std::io::Error> {
        queue!(stdout(), MoveTo(x, y))
    }

    pub fn clear_screen() -> Result<(), std::io::Error> {
        queue!(stdout(), Clear(ClearType::All))
    }

    pub fn clear_current_line() -> Result<(), std::io::Error> {
        queue!(stdout(), Clear(ClearType::CurrentLine))
    }

    pub fn print(msg: &str) -> Result<(), std::io::Error> {
        queue!(stdout(), Print(msg))
    }

    pub fn queue_command<T: Command>(command: T) -> Result<(), std::io::Error> {
        queue!(stdout(), command)?;
        Ok(())
    }

    pub fn size() -> TerminalSize {
        let (width, height) = crossterm::terminal::size().unwrap();
        TerminalSize { width, height }
    }
}
