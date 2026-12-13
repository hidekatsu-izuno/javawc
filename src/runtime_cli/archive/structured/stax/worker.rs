//! Suspend the streaming parser on demand, keeping Java reads on the caller.

use std::{
    io::{self, BufReader},
    sync::mpsc::{Receiver, SyncSender, sync_channel},
    thread::{self, JoinHandle},
};

use fastxml::{Parser, event::XmlEvent};

use super::super::xml_input::{Input, Mode};
use super::position::{Position, Positioned, Tracker};

pub(super) struct Document {
    pub encoding: Option<&'static str>,
    pub scheme: Option<String>,
    pub version: Option<String>,
    pub standalone: Option<bool>,
}

pub(super) enum Message {
    Read,
    Start(Document, Position),
    Event(XmlEvent, Position),
    Error(String, Position),
}

enum Command {
    Resume,
    Bytes(Vec<u8>),
}

pub(super) struct Worker {
    channels: Option<(SyncSender<Command>, Receiver<Message>)>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub(super) fn spawn(
        characters: bool,
        label: Option<String>,
        coalescing: bool,
    ) -> io::Result<Self> {
        let (commands, input) = sync_channel(0);
        let (output, messages) = sync_channel(0);
        let thread = thread::Builder::new()
            .name("javawc-stax".into())
            .spawn(move || {
                let tracker = Tracker::new();
                if let Err(error) = parse(
                    &input,
                    &output,
                    characters,
                    label.as_deref(),
                    coalescing,
                    &tracker,
                ) {
                    let _ = output.send(Message::Error(
                        error.to_string(),
                        tracker.position(false, characters),
                    ));
                }
            })?;
        Ok(Self {
            channels: Some((commands, messages)),
            thread: Some(thread),
        })
    }

    pub(super) fn resume(&self) -> io::Result<()> {
        self.send(Command::Resume)
    }

    pub(super) fn bytes(&self, bytes: Vec<u8>) -> io::Result<()> {
        self.send(Command::Bytes(bytes))
    }

    pub(super) fn receive(&self) -> io::Result<Message> {
        self.channels
            .as_ref()
            .expect("active XML cursor")
            .1
            .recv()
            .map_err(|_| disconnected())
    }

    fn send(&self, command: Command) -> io::Result<()> {
        self.channels
            .as_ref()
            .expect("active XML cursor")
            .0
            .send(command)
            .map_err(|_| disconnected())
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        drop(self.channels.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn disconnected() -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, "XML parser disconnected")
}

fn parse(
    input: &Receiver<Command>,
    output: &SyncSender<Message>,
    characters: bool,
    label: Option<&str>,
    coalescing: bool,
    tracker: &Tracker,
) -> fastxml::error::Result<()> {
    let resume = || match input.recv() {
        Ok(Command::Resume) => Ok(()),
        _ => Err(disconnected()),
    };
    let publish = |message| {
        output.send(message).map_err(|_| disconnected())?;
        resume()
    };
    resume()?;
    let source = Input::new(Mode::Stax, characters, label, || {
        output.send(Message::Read).map_err(|_| disconnected())?;
        match input.recv() {
            Ok(Command::Bytes(bytes)) => Ok(bytes),
            _ => Err(disconnected()),
        }
    })?;
    let encoding = (!characters).then(|| source.encoding());
    let mut started = false;
    let mut depth: usize = 0;
    let mut pending = String::new();
    let mut pending_position = Position::UNKNOWN;
    let source = Positioned::new(BufReader::new(source), tracker);
    Parser::from_reader(source).for_each_event(|event| {
        let position = tracker.position(matches!(event, XmlEvent::Text(_)), characters);
        if !started {
            started = true;
            let (version, scheme, standalone) = match event {
                XmlEvent::Declaration {
                    version,
                    encoding,
                    standalone,
                } => (version.clone(), encoding.clone(), *standalone),
                _ => (None, None, None),
            };
            let start = if matches!(event, XmlEvent::Declaration { .. }) {
                position
            } else {
                Position {
                    offset: if characters { 0 } else { -1 },
                    ..Position::START
                }
            };
            publish(Message::Start(
                Document {
                    encoding,
                    scheme,
                    version,
                    standalone,
                },
                start,
            ))?;
        }
        match event {
            XmlEvent::Declaration { .. } => return Ok(()),
            XmlEvent::Text(_) if depth == 0 => return Ok(()),
            XmlEvent::Text(text) | XmlEvent::CData(text) if coalescing => {
                pending.push_str(text);
                pending_position = position;
                return Ok(());
            }
            XmlEvent::StartElement { .. } => depth += 1,
            XmlEvent::EndElement { .. } => depth -= 1,
            _ => {}
        }
        if !pending.is_empty() {
            publish(Message::Event(
                XmlEvent::Text(std::mem::take(&mut pending)),
                pending_position,
            ))?;
        }
        if matches!(event, XmlEvent::Eof) {
            output
                .send(Message::Event(XmlEvent::Eof, Position::UNKNOWN))
                .map_err(|_| disconnected())?;
        } else {
            publish(Message::Event(event.clone(), position))?;
        }
        Ok(())
    })
}
