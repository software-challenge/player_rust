use std::fmt;

use crate::{
    connection::parser::message::Message,
    error::{ClientError, ErrorKind},
    games::active::r#move::Move,
};

use serde::Deserialize;
use quick_xml::de::from_str;

/// An error reported by the game server, e.g. after an invalid move.
///
/// The server ends the game after sending it.
/// `Display` (`{}`) gives a readable report with all known information.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ServerError {
    /// The error message of the server. For an invalid move it contains the reason.
    #[serde(rename = "@message")]
    pub message: String,

    /// The move this client sent last, if the server has not confirmed it yet.
    /// For an invalid move this is the rejected move.
    #[serde(skip)]
    pub sent_move: Option<Move>,

    /// The turn of the local game state when the error was received.
    #[serde(skip)]
    pub turn: Option<u8>,

    /// The round of the local game state when the error was received.
    #[serde(skip)]
    pub round: Option<u8>,
}

impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "The game server reported an error:")?;
        let mut lines = self.message.lines();
        writeln!(f, "  message:   {}", lines.next().unwrap_or_default())?;
        for line in lines {
            writeln!(f, "             {}", line)?;
        }
        match &self.sent_move {
            Some(sent_move) => writeln!(f, "  sent move: {:?}", sent_move)?,
            None => writeln!(f, "  sent move: none (no unconfirmed move)")?,
        }
        match (self.turn, self.round) {
            (Some(turn), Some(round)) => write!(f, "  turn: {}, round: {}", turn, round),
            _ => write!(f, "  turn: unknown (no game state received yet)"),
        }
    }
}

/// Parses a `<data class="error">` element.
pub fn parse_error(xml: &str) -> Result<Box<Message>, ClientError> {
    let error: ServerError = from_str(xml).map_err(|source| {
        ClientError::new(ErrorKind::Parse, "could not parse the error message").with_source(source)
    })?;
    Ok(Box::from(Message::Error(Box::new(error))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::active::{color::Color, piece::PieceType, rotation::Rotation};

    #[test]
    fn test_parse_error_with_original_message() {
        let xml = r#"<data class="error" message="Ungueltiger Zug von 'Spieler 1'.">
                <originalMessage class="sc.plugin2027.Move" color="BLUE">
                    <piece kind="MONO" rotation="NONE" isFlipped="false"/>
                </originalMessage>
            </data>"#;

        let error = parse_error(xml).expect("valid error message should parse");

        assert_eq!(
            error.as_ref(),
            &Message::Error(Box::new(ServerError {
                message: "Ungueltiger Zug von 'Spieler 1'.".to_owned(),
                sent_move: None,
                turn: None,
                round: None,
            }))
        );
    }

    #[test]
    fn test_parse_error_without_message_attribute() {
        let xml = r#"<data class="error"/>"#;

        let error = parse_error(xml).expect_err("an error without message should be rejected");

        assert_eq!(error.kind(), ErrorKind::Parse);
    }

    #[test]
    fn test_display_with_all_information() {
        let error = ServerError {
            message: "Ungueltiger Zug.\nDer erste Zug muss an den Rand gesetzt werden".to_owned(),
            sent_move: Some(Move::new_set(Color::Yellow, PieceType::PentoU, 9, 9, false, Rotation::None)),
            turn: Some(0),
            round: Some(1),
        };

        let report = error.to_string();

        assert!(report.contains("  message:   Ungueltiger Zug.\n             Der erste Zug muss an den Rand gesetzt werden"));
        assert!(report.contains("sent move: Set(SetMove { color: Yellow, piece: PentoU, x: 9, y: 9"));
        assert!(report.contains("turn: 0, round: 1"));
    }

    #[test]
    fn test_display_without_game_information() {
        let error = ServerError {
            message: "Fehler".to_owned(),
            sent_move: None,
            turn: None,
            round: None,
        };

        let report = error.to_string();

        assert!(report.contains("sent move: none"));
        assert!(report.contains("turn: unknown"));
    }
}
