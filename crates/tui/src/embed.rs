//! `--embed`: 터미널 대신 다른 프로그램(Claude Code 플러그인)이 화면을 그리게 한다.
//!
//! 표준 입력으로 `{"cols":80,"rows":24}`(크기), `{"key":"up","shift":true}`(키),
//! `{"x":3,"y":0}`(마우스로 누른 칸)를 한 줄씩 받고,
//! 화면이 바뀔 때마다 표준 출력에 `{"lines":[[{"t":"글자","c":"green","b":true}]]}`를 한 줄씩 쓴다.
//! 업데이트한 뒤에는 `{"restart":true}`를 쓰고 끝난다. 받는 쪽이 새 실행 파일을 다시 띄운다.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Utc;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::{Buffer, Cell};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::{Color, Modifier};
use serde_json::{Map, Value, json};
use unicode_width::UnicodeWidthStr;

use crate::app::App;
use crate::run::{Input, Screen};
use crate::ui;

/// 주고받는 형식의 버전. 형식을 바꾸면 올리고 플러그인도 함께 고친다.
pub const PROTOCOL: u32 = 1;

/// 받아들이는 가장 큰 화면. 잘못된 크기로 메모리를 크게 잡지 않게 한다.
const MAX_SIDE: u64 = 500;

enum Message {
    Size(u16, u16),
    Key(KeyEvent),
    Click(u16, u16),
}

pub struct EmbedScreen<W> {
    terminal: Terminal<TestBackend>,
    messages: Receiver<Message>,
    out: W,
    /// 크기를 받기 전에는 그리지 않는다
    sized: bool,
    /// 마지막으로 보낸 줄. 그대로면 다시 보내지 않는다.
    sent: String,
    /// 마지막으로 그린 화면의 링크: 칸 → 주소
    links: HashMap<(u16, u16), String>,
}

impl<W: Write> EmbedScreen<W> {
    pub fn new(input: impl Read + Send + 'static, out: W) -> Self {
        let (tx, messages) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(input).lines() {
                let Ok(line) = line else { return };
                // 모르는 줄은 건너뛴다
                if let Some(m) = parse(&line)
                    && tx.send(m).is_err()
                {
                    return;
                }
            }
        });
        let Ok(terminal) = Terminal::new(TestBackend::new(1, 1));
        EmbedScreen {
            terminal,
            messages,
            out,
            sized: false,
            sent: String::new(),
            links: HashMap::new(),
        }
    }

    /// 새 버전으로 바뀌었으니 끝난 뒤 다시 띄워 달라고 알린다. 표준 입력을 이미 읽고 있어 스스로 이어받지 못한다.
    pub fn restart(&mut self) -> io::Result<()> {
        self.send(r#"{"restart":true}"#)
    }

    fn send(&mut self, line: &str) -> io::Result<()> {
        writeln!(self.out, "{line}")?;
        self.out.flush()
    }
}

impl<W: Write> Screen for EmbedScreen<W> {
    fn draw(&mut self, app: &App) -> io::Result<()> {
        if !self.sized {
            return Ok(());
        }
        // 백엔드에는 바뀐 칸만 가서 앞 화면의 글자가 남으므로, 다 그린 화면을 읽는다
        let Ok(done) = self
            .terminal
            .draw(|f| ui::render(f, app, Utc::now(), Instant::now()));
        self.links = links(done.buffer);
        let line = frame(done.buffer).to_string();
        if line != self.sent {
            self.send(&line)?;
            self.sent = line;
        }
        Ok(())
    }

    fn read(&mut self, wait: Duration) -> io::Result<Input> {
        Ok(match self.messages.recv_timeout(wait) {
            Ok(Message::Key(k)) => Input::Key(k),
            Ok(Message::Click(x, y)) => match self.links.get(&(x, y)) {
                Some(url) => Input::Open(url.clone()),
                None => Input::Idle,
            },
            Ok(Message::Size(cols, rows)) => {
                self.terminal.backend_mut().resize(cols, rows);
                self.sized = true;
                Input::Idle
            }
            Err(RecvTimeoutError::Timeout) => Input::Idle,
            Err(RecvTimeoutError::Disconnected) => Input::Closed,
        })
    }

    fn bell(&mut self) -> io::Result<()> {
        self.send(r#"{"bell":true}"#)
    }
}

fn parse(line: &str) -> Option<Message> {
    let v: Value = serde_json::from_str(line).ok()?;
    let side = |name: &str| {
        let n = v.get(name)?.as_u64()?;
        u16::try_from(n.clamp(1, MAX_SIDE)).ok()
    };
    if let (Some(cols), Some(rows)) = (side("cols"), side("rows")) {
        return Some(Message::Size(cols, rows));
    }
    let cell = |name: &str| u16::try_from(v.get(name)?.as_u64()?).ok();
    if let (Some(x), Some(y)) = (cell("x"), cell("y")) {
        return Some(Message::Click(x, y));
    }
    let code = key_code(v.get("key")?.as_str()?)?;
    let mut modifiers = KeyModifiers::NONE;
    for (name, m) in [
        ("shift", KeyModifiers::SHIFT),
        ("ctrl", KeyModifiers::CONTROL),
        ("meta", KeyModifiers::ALT),
    ] {
        if v.get(name).and_then(Value::as_bool) == Some(true) {
            modifiers |= m;
        }
    }
    Some(Message::Key(KeyEvent::new(code, modifiers)))
}

fn key_code(name: &str) -> Option<KeyCode> {
    Some(match name {
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "return" | "enter" => KeyCode::Enter,
        "escape" => KeyCode::Esc,
        "backspace" => KeyCode::Backspace,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "tab" => KeyCode::Tab,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "space" => KeyCode::Char(' '),
        _ => {
            let mut chars = name.chars();
            let c = chars.next()?;
            if chars.next().is_some() || c.is_control() {
                return None;
            }
            KeyCode::Char(c)
        }
    })
}

/// 화면 전체를 줄마다 같은 모양끼리 묶은 글자 조각으로.
fn frame(buf: &Buffer) -> Value {
    let lines: Vec<Value> = (0..buf.area.height).map(|y| line(buf, y)).collect();
    json!({ "lines": lines })
}

fn line(buf: &Buffer, y: u16) -> Value {
    let mut runs: Vec<(Map<String, Value>, String)> = Vec::new();
    let mut x = 0;
    while let Some(cell) = buf.cell((x, y)) {
        let look = look(cell);
        // 받는 쪽은 제어 문자가 든 화면을 통째로 거절한다
        let symbol = match split_link(cell.symbol()).0 {
            "" => " ",
            s if s.chars().any(char::is_control) => " ",
            s => s,
        };
        match runs.last_mut() {
            Some((last, text)) if *last == look => text.push_str(symbol),
            _ => runs.push((look, symbol.to_owned())),
        }
        // 한글은 두 칸을 차지하고 뒤 칸은 빈칸으로 남는다
        x += symbol.width().max(1) as u16;
    }
    runs.into_iter()
        .map(|(mut look, text)| {
            look.insert("t".into(), text.into());
            Value::Object(look)
        })
        .collect()
}

/// 화면의 링크. 두 칸을 차지하는 글자는 뒤 칸을 눌러도 열리게 한다.
fn links(buf: &Buffer) -> HashMap<(u16, u16), String> {
    let mut out = HashMap::new();
    for (i, cell) in buf.content().iter().enumerate() {
        if let (text, Some(url)) = split_link(cell.symbol()) {
            let (x, y) = buf.pos_of(i);
            for x in x..x + text.width().max(1) as u16 {
                out.insert((x, y), url.to_owned());
            }
        }
    }
    out
}

/// 칸을 감싼 하이퍼링크 명령(OSC 8)을 글자와 주소로 나눈다. 링크가 아니면 글자만.
fn split_link(symbol: &str) -> (&str, Option<&str>) {
    symbol
        .strip_prefix("\x1b]8;")
        .and_then(|s| s.split_once("\x1b\\"))
        .and_then(|(open, s)| {
            let (_, url) = open.split_once(';')?;
            let (text, _) = s.split_once('\x1b')?;
            Some((text, Some(url)))
        })
        .unwrap_or((symbol, None))
}

fn look(cell: &Cell) -> Map<String, Value> {
    let mut look = Map::new();
    for (name, color) in [("c", cell.fg), ("bg", cell.bg)] {
        if let Some(color) = color_name(color) {
            look.insert(name.into(), color.into());
        }
    }
    for (name, m) in [
        ("b", Modifier::BOLD),
        ("d", Modifier::DIM),
        ("i", Modifier::ITALIC),
        ("u", Modifier::UNDERLINED),
        ("r", Modifier::REVERSED),
    ] {
        if cell.modifier.contains(m) {
            look.insert(name.into(), true.into());
        }
    }
    look
}

/// 받는 쪽이 아는 색 이름. 기본색이면 None.
fn color_name(color: Color) -> Option<String> {
    let name = match color {
        Color::Black => "black",
        Color::Red | Color::LightRed => "red",
        Color::Green | Color::LightGreen => "green",
        Color::Yellow | Color::LightYellow => "yellow",
        Color::Blue | Color::LightBlue => "blue",
        Color::Magenta | Color::LightMagenta => "magenta",
        Color::Cyan | Color::LightCyan => "cyan",
        Color::Gray | Color::White => "white",
        Color::DarkGray => "gray",
        Color::Rgb(r, g, b) => return Some(format!("#{r:02x}{g:02x}{b:02x}")),
        Color::Reset | Color::Indexed(_) => return None,
    };
    Some(name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use agentree_core::Snapshot;
    use ratatui::layout::Rect;
    use ratatui::style::Style;

    fn app() -> App {
        let empty = Snapshot {
            sessions: vec![],
            warnings: 0,
        };
        App::new("C:\\한글 폴더", empty, false)
    }

    #[test]
    fn groups_cells_by_look_and_keeps_wide_characters_whole() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 8, 1));
        let bold = Style::new().fg(Color::Green).add_modifier(Modifier::BOLD);
        buf.set_string(0, 0, "한글", bold);
        buf.set_string(4, 0, "ab", Style::new());
        assert_eq!(
            frame(&buf),
            json!({ "lines": [[{ "t": "한글", "c": "green", "b": true }, { "t": "ab  " }]] })
        );
    }

    #[test]
    fn reads_sizes_and_keys_and_skips_the_rest() {
        assert!(matches!(
            parse(r#"{"cols":80,"rows":99999}"#),
            Some(Message::Size(80, 500))
        ));
        let key = |line| match parse(line) {
            Some(Message::Key(k)) => Some((k.code, k.modifiers)),
            _ => None,
        };
        assert_eq!(
            key(r#"{"key":"up"}"#),
            Some((KeyCode::Up, KeyModifiers::NONE))
        );
        assert_eq!(
            key(r#"{"key":"ㅂ","shift":true}"#),
            Some((KeyCode::Char('ㅂ'), KeyModifiers::SHIFT))
        );
        for bad in ["", "{", "{}", r#"{"key":"f13"}"#, r#"{"cols":80}"#] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn draws_after_the_size_arrives_and_sends_only_changes() {
        let mut out = Vec::new();
        let mut screen = EmbedScreen::new(&br#"{"cols":60,"rows":5}"#[..], &mut out);
        let app = app();
        let wait = Duration::from_secs(5);
        screen.draw(&app).unwrap();
        assert!(screen.sent.is_empty());
        assert!(matches!(screen.read(wait), Ok(Input::Idle)));
        screen.draw(&app).unwrap();
        screen.draw(&app).unwrap();
        // 입력이 끝나면 닫힌 것으로 본다
        assert!(matches!(screen.read(wait), Ok(Input::Closed)));
        let out = String::from_utf8(out).unwrap();
        assert_eq!(out.lines().count(), 1);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["lines"].as_array().unwrap().len(), 5);
        assert!(
            v["lines"][0][0]["t"]
                .as_str()
                .unwrap()
                .contains("한글 폴더")
        );
    }

    /// 바뀐 칸만 받는 백엔드의 화면에는 한글 뒤 칸에 앞 화면의 글자가 남는다.
    #[test]
    fn leaves_nothing_of_the_previous_screen() {
        let open = || {
            let mut s = EmbedScreen::new(io::empty(), io::sink());
            s.terminal.backend_mut().resize(80, 20);
            s.sized = true;
            s
        };
        let (mut used, mut fresh) = (open(), open());
        let mut app = app();
        app.help = true;
        used.draw(&app).unwrap();
        app.help = false;
        used.draw(&app).unwrap();
        fresh.draw(&app).unwrap();
        assert_eq!(used.sent, fresh.sent);
    }

    #[test]
    fn asks_to_be_started_again_after_an_update() {
        let mut out = Vec::new();
        EmbedScreen::new(io::empty(), &mut out).restart().unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "{\"restart\":true}\n");
    }

    /// 상세 패널의 PR 줄은 칸마다 하이퍼링크 명령을 담고 있다.
    #[test]
    fn keeps_the_text_of_links_and_knows_where_they_are() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 8, 1));
        for (x, c) in [(0, "#"), (1, "한"), (3, "7")] {
            let linked = format!("\x1b]8;id=pr0;https://e.com/7\x1b\\{c}\x1b]8;;\x1b\\");
            buf[(x, 0)].set_symbol(&linked);
        }
        buf.set_string(7, 0, "│", Style::new());
        assert_eq!(frame(&buf), json!({ "lines": [[{ "t": "#한7   │" }]] }));
        let links = links(&buf);
        let mut cells: Vec<u16> = links.keys().map(|(x, _)| *x).collect();
        cells.sort_unstable();
        assert_eq!(cells, [0, 1, 2, 3]);
        assert_eq!(links[&(2, 0)], "https://e.com/7");
    }

    #[test]
    fn clicking_a_link_opens_it() {
        let input = &br#"{"x":2,"y":0}
{"x":9,"y":0}"#[..];
        let mut screen = EmbedScreen::new(input, io::sink());
        screen.links = HashMap::from([((2, 0), "https://e.com/7".to_owned())]);
        let wait = Duration::from_secs(5);
        assert!(matches!(screen.read(wait), Ok(Input::Open(url)) if url == "https://e.com/7"));
        assert!(matches!(screen.read(wait), Ok(Input::Idle)));
    }
}
