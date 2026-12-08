use crate::{
    connection::{
        handler::ConnectionHandler, parser::{message::Message, parse_result::GameResult},
    }, games::active::{
        Parser, gamestate::GameState, r#move::Move,
    },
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

    // TODO: Give the GameResult via the on_game_over
    // NOTICE: Default implementation is this way so the api isnt broken by this addition
    /// Called after the final result message is received. 
    #[allow(unused_variables)]
    fn on_game_result(&mut self, gameresult: GameResult) {
        return;
    }

    /// Called after the final result message was sent to the client.
    fn on_game_over(&mut self);
}

// TODO: Evaluate if the result should be returned by this function
/// Starts a client instance using the command line arguments passed to the program.
///
/// This helper configures the network connection and dispatches server messages
/// to the `Client` trait methods until the match ends.
pub fn start_client_from_commandline_args<C: Client>(mut client: C) -> Result<(), Box<dyn std::error::Error>> {
    let mut connection = ConnectionHandler::new_from_commandline_args(Parser)?;

    let mut local_game_state: Option<GameState> = None;

    loop {
        let message = connection.get_new_message()?;
        match *message {
            Message::MementoInitial(game_state) => {
                local_game_state = Some(*game_state.clone());
                client.on_game_state_updated(*game_state);
            },
            Message::MementoLastMove(turn, last_move) => {
                if let Some(game_state) = &mut local_game_state {
                    game_state.apply_move_unchecked(&last_move, turn);
                    client.on_game_state_updated(game_state.clone());
                } else {
                    eprintln!("Received LastMove message without existing game state!");
                }
            },
            Message::MoveRequest => {
                let m = client.on_move_request();
                connection.send_move(&m)?;
            },
            Message::Result(result) => {
                client.on_game_result(*result);
                client.on_game_over();
                break;
            },
        }
    }

    Ok(())
}