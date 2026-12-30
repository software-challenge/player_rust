#![allow(clippy::indexing_slicing)]

use std::{
    io::{Read, Write}, net::TcpStream
};

#[cfg(feature = "debug-recv-comm-log")]
use std::fs::OpenOptions;

use quick_xml::{Reader, events::BytesStart};

use crate::{
    connection::parser::{
        message::Message,
        parse_error::parse_error,
        parse_joined::parse_joined,
        parse_result::parse_result,
        parser_strategy::{ParserStrategy, MementoReturn}
    },
    error::{ClientError, ErrorKind},
    games::active::r#move::Move
};

///Indicates that the ConnectionHandler is connected.
#[derive(Debug)]
pub struct Connected;
///Indicates that the ConnectionHandler has joined a game, also holds the room id.
#[derive(Debug)]
pub struct Joined {
    room_id: Box<str>
}

#[derive(Debug)]
pub struct ConnectionHandler<State, S: ParserStrategy> {
    connection: TcpStream,
    receive_buffer: Vec<u8>,
    #[cfg(feature = "debug-recv-comm-log")]
    log_file: std::fs::File,
    strategy: S,
    state: State,
}

impl<S: ParserStrategy> ConnectionHandler<(), S> {
    /// Attempts to create a new ConnectionHandler instance by connecting to the specified host and port.
    /// If no host or port is provided, defaults to "127.0.0.1" and "13050".
    pub fn try_new(host: Option<&str>, port: Option<&str>, strategy: S) -> Result<ConnectionHandler<Connected, S>, ClientError> {
        // Construct address using provided host and port, or default values if not provided
        let host = host.unwrap_or("127.0.0.1");
        let port = port.unwrap_or("13050");

        let address = format!("{}:{}", host, port);

        let connection = TcpStream::connect(&address).map_err(|source| {
            ClientError::new(ErrorKind::Connect, format!("could not connect to {}", address))
                .with_source(source)
        })?;

        Ok(ConnectionHandler{
            connection,
            receive_buffer: Vec::new(),
            #[cfg(feature = "debug-recv-comm-log")]
            log_file: OpenOptions::new()
                .create(true)
                .append(true)
                .open("connection_log.xml")
                .map_err(|source| {
                    ClientError::new(ErrorKind::Connect, "could not open connection_log.xml")
                        .with_source(source)
                })?,
                state: Connected,
                strategy
        })
    }

    /// Creates a new `ConnectionHandler` instance by retrieving competition system parameters from command line arguments.
    /// Automatically connects to the competition system using the provided host, port and reservation code.
    pub fn new_from_commandline_args(strategy: S) -> Result<ConnectionHandler<Joined, S>, ClientError> {
        let cmd_args = crate::util::cmdl_args::get_competition_system_parameters();

        let connection_handler = Self::try_new(cmd_args.get_host().as_deref(), cmd_args.get_port().as_deref(), strategy)?;

        connection_handler.join(cmd_args.get_reservation().as_deref())
    }
}

impl<S: ParserStrategy> ConnectionHandler<Connected, S> {
    /// Joins a game, optionally using a reservation code if provided.
    pub fn join(mut self, reservation_code: Option<&str>) -> Result<ConnectionHandler<Joined, S>, ClientError> {
        let join_request = match reservation_code {
            Some(rc) => format!("<protocol><joinPrepared reservationCode=\"{}\"/>", rc),
            None => "<protocol><join/>".to_owned()
        };
        self.connection.write_all(join_request.as_bytes()).map_err(|source| {
            ClientError::new(ErrorKind::Send, "could not send the join request")
                .with_source(source)
                .with_context(join_request.as_str())
        })?;

        // Receive the welcome message from the server and read it into the buffer
        #[cfg(feature = "debug-recv-comm-log")]
        let buffer = read_message_to_buffer(
            &mut self.connection,
            &mut self.receive_buffer,
            &mut self.log_file,
        )?;
        #[cfg(not(feature = "debug-recv-comm-log"))]
        let buffer = read_message_to_buffer(&mut self.connection, &mut self.receive_buffer)?;

        if buffer.is_empty() {
            return Err(ClientError::new(ErrorKind::ConnectionClosed, "no bytes received after the join request"));
        }

        if !buffer.starts_with(b"<protocol>") {
            return Err(ClientError::new(ErrorKind::Join, "the answer to the join request does not start with <protocol>")
                .with_context(String::from_utf8_lossy(&buffer)));
        }

        // Parse the welcome message to extract the roomId
        let raw_xml: &[u8] = xml_payload_from_buffer(&buffer);
        let room_id = parse_joined(raw_xml)?;

        Ok(ConnectionHandler {
            connection: self.connection,
            receive_buffer: self.receive_buffer,
            #[cfg(feature = "debug-recv-comm-log")]
            log_file: self.log_file,
            state: Joined { room_id },
            strategy: self.strategy
        })
    }


}

impl<S: ParserStrategy> ConnectionHandler<Joined, S> {
    pub fn get_room_id(&self) -> &str {
        &self.state.room_id
    }

    /// Sends a move to the server in XML format.
    ///
    /// The move-specific serialization is provided by the game's
    /// `ParserStrategy`.
    pub fn send_move(&mut self, m: &Move) -> Result<(), ClientError> {
        let move_xml = self.strategy.move_to_xml(self.get_room_id(), m);

        self.connection.write_all(move_xml.as_bytes())
            .and_then(|_| self.connection.flush())
            .map_err(|source| {
                ClientError::new(ErrorKind::Send, format!("could not send the move {:?}", m))
                    .with_source(source)
                    .with_context(move_xml.as_str())
            })
    }

    /// Reads a new message from the server, parses it, and returns the parsed message
    pub fn get_new_message(&mut self) -> Result<Box<Message>, ClientError> {
        #[cfg(feature = "debug-recv-comm-log")]
        let buffer: Vec<u8> = read_message_to_buffer(
            &mut self.connection,
            &mut self.receive_buffer,
            &mut self.log_file,
        )?;
        #[cfg(not(feature = "debug-recv-comm-log"))]
        let buffer: Vec<u8> = read_message_to_buffer(&mut self.connection, &mut self.receive_buffer)?;

        if buffer.is_empty() {
            return Err(ClientError::new(ErrorKind::ConnectionClosed, "no bytes received from the server"));
        }

        let raw_xml: &[u8] = xml_payload_from_buffer(&buffer);
        let message: Box<Message> = Self::parse_message(raw_xml)?;

        Ok(message)
    }

    /// Parses a `<room>` message from the server.
    ///
    /// Every returned error contains the received XML as context.
    pub fn parse_message(xml: &[u8])-> Result<Box<Message>, ClientError> {
        let xml_str = std::str::from_utf8(xml).map_err(|source| {
            ClientError::new(ErrorKind::Parse, "the message is not valid UTF-8")
                .with_source(source)
                .with_context(String::from_utf8_lossy(xml))
        })?;

        Self::parse_message_str(xml_str).map_err(|error| error.with_context(xml_str))
    }

    fn parse_message_str(xml_str: &str) -> Result<Box<Message>, ClientError> {
        let data_start = xml_str.find("<data ").ok_or_else(|| {
            ClientError::new(ErrorKind::Protocol, "could not find <data start tag")
        })?;
        let data_end = xml_str.rfind("</data>");

        let mut reader = Reader::from_str(xml_str);
        loop {
            let event = reader.read_event().map_err(|source| {
                ClientError::new(ErrorKind::Parse, "the message is not valid XML").with_source(source)
            })?;
            match event {
                quick_xml::events::Event::Start(e) if e.name().as_ref() == "data"=> {
                    let data_end = data_end.ok_or_else(|| {
                        ClientError::new(ErrorKind::Parse, "could not find </data> end tag")
                    })? + 6;
                    let data_xml = &xml_str[data_start..=data_end];
                    match &*class_attribute(&e)? {
                        "memento" => {
                            return match S::parse_memento(data_xml).map_err(|source| {
                                ClientError::new(ErrorKind::Parse, "could not parse the memento")
                                    .with_source(source.to_string())
                            })? {
                                MementoReturn::GameState(game_state) => Ok(Box::from(Message::MementoInitial(game_state))),
                                MementoReturn::LastMove(turn, last_move) => Ok(Box::from(Message::MementoLastMove(turn, last_move))),
                            }
                        },
                        "result" => {
                            return parse_result(data_xml)
                        },
                        "error" => {
                            return parse_error(data_xml)
                        },
                        attr_val => {return Err(ClientError::new(
                                    ErrorKind::Protocol,
                                    format!("Unknown class attribute value: {}", attr_val)))}

                    }
                },
                quick_xml::events::Event::Empty(e) if e.name().as_ref() == "data"=> {
                    match &*class_attribute(&e)? {
                        "moveRequest" => {
                            return Ok(Box::new(Message::MoveRequest))
                        },
                        "error" => {
                            let relative_end = xml_str[data_start..].find("/>")
                                .ok_or_else(|| ClientError::new(
                                    ErrorKind::Parse,
                                    "could not find end of empty data tag",
                                ))?;
                            let data_end = data_start + relative_end + 2;
                            let data_xml = &xml_str[data_start..data_end];
                            return parse_error(data_xml)
                        },
                        attr_val => {return Err(ClientError::new(
                                    ErrorKind::Protocol,
                                    format!("Unknown class attribute value: {}", attr_val)))}

                    }
                },
                quick_xml::events::Event::Eof => {break},
                _ => ()
            }
        }

        Err(ClientError::new(ErrorKind::Protocol, "could not find data class"))
    }
}

/// Returns the value of the `class` attribute of a `<data>` tag.
fn class_attribute(data: &BytesStart) -> Result<String, ClientError> {
    let attribute = data.attributes()
        .find(|attribute| matches!(attribute, Ok(attr) if attr.key.as_ref() == "class"))
        .ok_or_else(|| ClientError::new(ErrorKind::Protocol, "could not find class attribute on data tag"))?
        .map_err(|source| {
            ClientError::new(ErrorKind::Parse, "invalid class attribute on data tag").with_source(source)
        })?;
    Ok(attribute.value.into_owned())
}

/// Removes the first complete room message and retains any following bytes.
fn take_room_message(buffer: &mut Vec<u8>) -> Option<Vec<u8>> {
    const ROOM_END_TAG: &[u8] = b"</room>";
    let message_end = buffer
        .windows(ROOM_END_TAG.len())
        .position(|window| window == ROOM_END_TAG)?
        + ROOM_END_TAG.len();
    let remaining = buffer.split_off(message_end);
    Some(std::mem::replace(buffer, remaining))
}

fn xml_payload_from_buffer(buffer: &[u8]) -> &[u8] {
    let start = buffer.iter().position(|&b| b == b'<').unwrap_or(0);
    &buffer[start..]
}

fn read_message_to_buffer(
    tcp_stream: &mut TcpStream,
    buffer: &mut Vec<u8>,
    #[cfg(feature = "debug-recv-comm-log")] log_file: &mut std::fs::File,
) -> Result<Vec<u8>, ClientError> {
    loop {
        if let Some(message) = take_room_message(buffer) {
            return Ok(message);
        }

        #[cfg(feature = "debug-recv-comm-log")]
        read_to_buffer(tcp_stream, buffer, log_file)?;
        #[cfg(not(feature = "debug-recv-comm-log"))]
        read_to_buffer(tcp_stream, buffer)?;
    }
}

/// Reads new bytes into the buffer. Reading zero bytes means the server closed the connection.
fn read_to_buffer(
    tcp_stream: &mut TcpStream,
    buffer: &mut Vec<u8>,
    #[cfg(feature = "debug-recv-comm-log")] log_file: &mut std::fs::File,
) -> Result<(), Box<dyn std::error::Error>> {
    let start_len = buffer.len();
    buffer.resize(start_len + 4096, 0);

    match tcp_stream.read(&mut buffer[start_len..]){
        Ok(0) => {
            buffer.truncate(start_len);
            let error = ClientError::new(ErrorKind::ConnectionClosed, "the server closed the connection");
            if buffer.is_empty() {
                Err(error)
            } else {
                Err(error.with_context(format!(
                    "incomplete message received before the connection was closed:\n{}",
                    String::from_utf8_lossy(buffer)
                )))
            }
        },
        Ok(b) => {
            buffer.truncate(start_len + b);

            #[cfg(feature = "debug-recv-comm-log")]
            {
                let new_bytes = &buffer[start_len..start_len + b];
                log_file.write_all(new_bytes)
                    .and_then(|_| log_file.write_all(b"\n"))
                    .and_then(|_| log_file.flush())
                    .map_err(|source| {
                        ClientError::new(ErrorKind::Receive, "could not write to connection_log.xml")
                            .with_source(source)
                    })?;
            }

            Ok(())
        },
        Err(source) => {
            buffer.truncate(start_len);
            Err(ClientError::new(ErrorKind::Receive, "could not read from the connection").with_source(source))
        },
    }
}

#[cfg(test)]
mod tests {
    use crate::connection::handler::{take_room_message, xml_payload_from_buffer};
    use crate::error::ErrorKind;
    use crate::{connection::parser::message::Message, games::active::Parser};

    #[test]
    fn extracts_xml_payload_from_room_message() {
        let buffer = b"<room roomId=\"abc\"><data/></room>";
        let payload = xml_payload_from_buffer(buffer);

        assert_eq!(payload, b"<room roomId=\"abc\"><data/></room>");
    }

    #[test]
    fn extracts_first_room_message_and_retains_trailing_bytes() {
        let message = b"<room roomId=\"abc\"><data/></room>";
        let trailing = b"<removedFromGame roomId=\"abc\"/>";
        let mut buffer = [message.as_slice(), trailing.as_slice()].concat();

        assert_eq!(take_room_message(&mut buffer), Some(message.to_vec()));
        assert_eq!(buffer, trailing);
    }

    #[test]
    fn extracts_coalesced_room_messages_in_order() {
        let first = b"<room roomId=\"first\"><data/></room>";
        let second = b"<room roomId=\"second\"><data/></room>";
        let mut buffer = [first.as_slice(), second.as_slice()].concat();

        assert_eq!(take_room_message(&mut buffer), Some(first.to_vec()));
        assert_eq!(take_room_message(&mut buffer), Some(second.to_vec()));
        assert!(buffer.is_empty());
    }

    #[test]
    fn leaves_incomplete_room_message_buffered() {
        let mut buffer = b"<room roomId=\"abc\"><data/>".to_vec();

        assert_eq!(take_room_message(&mut buffer), None);
        assert_eq!(buffer, b"<room roomId=\"abc\"><data/>");
    }

    #[test]
    fn parses_move_request_message() {
        let xml = br#"<room roomId="room123"><data class="moveRequest"/></room>"#;

        let message = super::ConnectionHandler::<super::Joined, Parser>::parse_message(xml)
            .expect("valid move request should parse");

        assert_eq!(message.as_ref(), &Message::MoveRequest);
    }

    #[test]
    fn parses_result_message() {
        let xml = br#"<room roomId="room123"><data class="result"><definition/><scores/><winner regular="false"/></data></room>"#;

        let message = super::ConnectionHandler::<super::Joined, Parser>::parse_message(xml)
            .expect("valid result message should parse");

        assert!(matches!(
            message.as_ref(),
            Message::Result(_)
        ));
    }

    #[test]
    fn parses_error_message() {
        let xml = br#"<room roomId="room123"><data class="error" message="Ungueltiger Zug"><originalMessage class="sc.plugin2027.Move"/></data></room>"#;

        let message = super::ConnectionHandler::<super::Joined, Parser>::parse_message(xml)
            .expect("valid error message should parse");

        assert!(matches!(
            message.as_ref(),
            Message::Error(error) if error.message == "Ungueltiger Zug"
        ));
    }

    #[test]
    fn parses_self_closing_error_message() {
        let xml = br#"<room roomId="room123"><data class="error" message="Ungueltiger Zug"/></room>"#;

        let message = super::ConnectionHandler::<super::Joined, Parser>::parse_message(xml)
            .expect("valid self-closing error message should parse");

        assert!(matches!(
            message.as_ref(),
            Message::Error(error) if error.message == "Ungueltiger Zug"
        ));
    }

    #[test]
    fn parses_result_after_coalesced_error_message() {
        let error = br#"<room roomId="room123"><data class="error" message="Ungueltiger Zug"><originalMessage class="sc.plugin2027.Move"/></data></room>"#;
        let result = br#"<room roomId="room123"><data class="result"><definition/><scores/><winner regular="false"/></data></room>"#;
        let mut buffer = [error.as_slice(), result.as_slice()].concat();

        let first = take_room_message(&mut buffer).expect("error message should be complete");
        let first = super::ConnectionHandler::<super::Joined, Parser>::parse_message(&first)
            .expect("error message should parse");
        assert!(matches!(first.as_ref(), Message::Error(_)));

        let second = take_room_message(&mut buffer).expect("result message should be complete");
        let second = super::ConnectionHandler::<super::Joined, Parser>::parse_message(&second)
            .expect("result message should parse");
        assert!(matches!(second.as_ref(), Message::Result(_)));

        assert!(buffer.is_empty());
    }

    #[test]
    fn rejects_unknown_data_class() {
        let xml = br#"<room roomId="room123"><data class="unknown"/></room>"#;

        let error = super::ConnectionHandler::<super::Joined, Parser>::parse_message(xml)
            .expect_err("unknown data classes should be rejected");

        assert_eq!(error.kind(), ErrorKind::Protocol);
        assert!(error.to_string().contains("Unknown class attribute value: unknown"));
        assert_eq!(error.context(), Some(r#"<room roomId="room123"><data class="unknown"/></room>"#));
    }

    #[test]
    fn rejects_message_without_data_element() {
        let xml = br#"<room roomId="room123"/>"#;

        let error = super::ConnectionHandler::<super::Joined, Parser>::parse_message(xml)
            .expect_err("messages without a data element should be rejected");

        assert!(error.to_string().contains("could not find <data start tag"));
    }

    #[test]
    fn reports_invalid_result_as_parse_error_with_context() {
        let xml = br#"<room roomId="room123"><data class="result"><scores/></data></room>"#;

        let error = super::ConnectionHandler::<super::Joined, Parser>::parse_message(xml)
            .expect_err("a result without winner should be rejected");

        assert_eq!(error.kind(), ErrorKind::Parse);
        assert!(error.context().is_some_and(|context| context.contains(r#"<data class="result">"#)));
    }

    #[test]
    fn invalid_color_in_memento_is_a_parse_error_with_xml() {
        let xml = r#"<room roomId="abc"><data class="memento"><state turn="2"><lastMove class="sc.plugin2027.SkipMove"><color>PINK</color></lastMove></state></data></room>"#;

        let error = super::ConnectionHandler::<super::Joined, Parser>::parse_message(xml.as_bytes())
            .expect_err("invalid color should be rejected");

        assert_eq!(error.kind(), ErrorKind::Parse);
        assert!(error.to_string().contains("invalid color: PINK"));
        assert_eq!(error.context(), Some(xml));
    }
}
