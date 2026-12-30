use socha::prelude::*;

struct SkipPlayerClient {
    game_state: Option<GameState>,
}

// Always returns the skip move (except for the first round)
impl Client for SkipPlayerClient {
    fn on_move_request(&mut self) -> Move {
        println!("Received a move request!");

        let game_state = self.game_state.clone().unwrap();

        if game_state.get_round() > 1 {
            return Move::Skip(game_state.get_current_turn_color());
        }

        gamerulelogic::get_possible_moves(&game_state).first().cloned().unwrap()
    }

    fn on_game_over(&mut self) {
        println!("Game over!");
    }

    fn on_game_state_updated(&mut self, game_state: GameState ) {
        game_state.get_board().print_board();
        self.game_state = Some(game_state);
        println!("Game state updated!");
    }
}

fn main() -> Result<(), ClientError> {
    let client = SkipPlayerClient { game_state: None };
    start_client_from_commandline_args(client)
}