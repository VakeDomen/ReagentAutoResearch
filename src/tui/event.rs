use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEventKind};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum Key {
    Esc,
    Enter,
    Tab,
    BackTab,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Backspace,
    Delete,
    Insert,
    F(u8),
    Char(char),
    Ctrl(char),
    Alt(char),
}

impl From<KeyEvent> for Key {
    fn from(ke: KeyEvent) -> Self {
        match ke.code {
            KeyCode::Esc => Key::Esc,
            KeyCode::Enter => Key::Enter,
            KeyCode::Tab => Key::Tab,
            KeyCode::BackTab => Key::BackTab,
            KeyCode::Up => Key::Up,
            KeyCode::Down => Key::Down,
            KeyCode::Left => Key::Left,
            KeyCode::Right => Key::Right,
            KeyCode::Home => Key::Home,
            KeyCode::End => Key::End,
            KeyCode::PageUp => Key::PageUp,
            KeyCode::PageDown => Key::PageDown,
            KeyCode::Backspace => Key::Backspace,
            KeyCode::Delete => Key::Delete,
            KeyCode::Insert => Key::Insert,
            KeyCode::F(n) => Key::F(n),
            KeyCode::Char(c) => {
                if ke.modifiers.contains(KeyModifiers::CONTROL)
                    && !ke.modifiers.contains(KeyModifiers::ALT)
                {
                    Key::Ctrl(c)
                } else if ke.modifiers.contains(KeyModifiers::ALT)
                    && !ke.modifiers.contains(KeyModifiers::CONTROL)
                {
                    Key::Alt(c)
                } else {
                    Key::Char(c)
                }
            }
            _ => Key::Char(' '),
        }
    }
}

pub enum Event {
    Key(Key),
    MouseWheelUp,
    MouseWheelDown,
    Tick,
    #[allow(dead_code)]
    Resize(u16, u16),
}

pub struct EventLoop {
    rx: tokio::sync::mpsc::Receiver<Event>,
}

impl EventLoop {
    pub fn new(tick_rate: Duration) -> Self {
        let (tx, rx) = tokio::sync::mpsc::channel(256);
        let tx_clone = tx.clone();

        tokio::spawn(async move {
            let mut reader = crossterm::event::EventStream::new();
            loop {
                use futures::StreamExt;
                if let Some(Ok(event)) = reader.next().await {
                    match event {
                        crossterm::event::Event::Key(key)
                            if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) =>
                        {
                            let _ = tx_clone.send(Event::Key(Key::from(key))).await;
                        }
                        crossterm::event::Event::Resize(w, h) => {
                            let _ = tx_clone.send(Event::Resize(w, h)).await;
                        }
                        crossterm::event::Event::Mouse(mouse) => match mouse.kind {
                            MouseEventKind::ScrollUp => {
                                let _ = tx_clone.send(Event::MouseWheelUp).await;
                            }
                            MouseEventKind::ScrollDown => {
                                let _ = tx_clone.send(Event::MouseWheelDown).await;
                            }
                            _ => {}
                        },
                        _ => {}
                    }
                }
            }
        });

        let tx_tick = tx.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(tick_rate);
            loop {
                interval.tick().await;
                let _ = tx_tick.send(Event::Tick).await;
            }
        });

        Self { rx }
    }

    pub async fn next(&mut self) -> Option<Event> {
        self.rx.recv().await
    }
}
