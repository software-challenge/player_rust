use crate::{
    connection::{
        handler::ConnectionHandler,
        parser::{message::Message, parse_error::ServerError, parse_result::GameResult},
    },
    error::{ClientError, ErrorKind},
    games::active::{Parser, gamestate::GameState, r#move::Move},
};

/// A player implementation that handles the game flow.
///
/// The trait is driven by the server protocol: a new `GameState` is pushed via
/// `on_game_state_updated`, a move is requested through `on_move_request`, and
/// the game ends with `on_game_over`.
pub trait Client {
    /// Called when the server asks the player to submit a move.
    fn on_move_request(&mut self) -> Move;

    /// Called whenever the engine updates the current board state.
    fn on_game_state_updated(&mut self, gamestate: GameState);

    /// Called when the server reports an error, e.g. after an invalid move.
    ///
    /// `error` contains the message of the server, the rejected move and the
    /// turn and round in which it happened. The server ends the game afterwards,
    /// so `on_game_over` follows. By default the full report is printed to stderr.
    fn on_error(&mut self, error: &ServerError) {
        eprintln!("{}", error);
    }

    // TODO: Give the GameResult via the on_game_over
    // NOTICE: Default implementation is this way so the api isnt broken by this addition
    /// Called after the final result message is received.
    #[allow(unused_variables)]
    fn on_game_result(&mut self, gameresult: GameResult) {}

    /// Called after the final result message was sent to the client.
    fn on_game_over(&mut self);
}

// TODO: Evaluate if the result should be returned by this function
/// Starts a client instance using the command line arguments passed to the program.
///
/// This helper configures the network connection and dispatches server messages
/// to the `Client` trait methods until the match ends.
///
/// Returns a [`ClientError`] if the connection fails or a message from the server
/// cannot be processed. Its `Debug` output (e.g. when returned from `main`)
/// contains the cause and the received XML, and with `RUST_BACKTRACE=1` also a backtrace.
pub fn start_client_from_commandline_args<C: Client>(mut client: C) -> Result<(), ClientError> {
    let mut connection = ConnectionHandler::new_from_commandline_args(Parser)?;

    let mut local_game_state: Option<GameState> = None;
    // The last move sent to the server that has not been confirmed by a memento yet.
    let mut unconfirmed_move: Option<Move> = None;

    loop {
        let message = connection.get_new_message()?;
        match *message {
            Message::MementoInitial(game_state) => {
                unconfirmed_move = None;
                local_game_state = Some((*game_state).clone());
                client.on_game_state_updated(*game_state);
            }
            Message::MementoLastMove(turn, last_move) => {
                unconfirmed_move = None;
                let game_state = local_game_state.as_mut().ok_or_else(|| {
                    ClientError::new(
                        ErrorKind::Protocol,
                        "received a last move before the initial game state",
                    )
                    .with_context(format!("turn: {}, last move: {:?}", turn, last_move))
                })?;
                game_state.apply_move_unchecked(&last_move, turn);
                client.on_game_state_updated(game_state.clone());
            }
            Message::MoveRequest => {
                let m = client.on_move_request();
                connection.send_move(&m)?;
                unconfirmed_move = Some(m);
            }
            Message::Result(result) => {
                client.on_game_result(*result);
                client.on_game_over();
                break;
            }
            Message::Error(mut error) => {
                error.sent_move = unconfirmed_move.take();
                if let Some(game_state) = &local_game_state {
                    error.turn = Some(game_state.get_turn());
                    error.round = Some(game_state.get_round());
                }
                client.on_error(&error);
                // The server sends the game result right after the error,
                // so keep reading to receive it.
            }
        }
    }

    Ok(())
}
