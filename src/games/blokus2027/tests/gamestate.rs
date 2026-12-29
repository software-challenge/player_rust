use crate::{
    common::team::Team, games::blokus2027::{
        board::Board, color::Color, r#move::{Move, SetMove}, piece::PieceType, rotation::Rotation,
}};

use super::GameState;

#[test]
fn test_initialize_game_state() {
    let game_state = GameState::new(
        PieceType::PentoR,
        Default::default(),
        Board::new(),
        0,
        0,
        Color::Blue,
        vec![PieceType::Mono],
        vec![PieceType::Mono],
        vec![PieceType::Mono],
        vec![PieceType::Mono],
    );

    // Check that the initial board is empty
    for row in 0..20 {
        for col in 0..20 {
            assert_eq!(game_state.get_board().get_cell(row, col), None);
        }
    }

    // Check that the current team is Team One
    assert_eq!(game_state.get_current_turn_color(), Color::Blue);

    // Check that the initial scores are zero
    assert_eq!(game_state.get_points_for_team(Team::One), 0);
    assert_eq!(game_state.get_points_for_team(Team::Two), 0);
}

#[test]
fn test_apply_set_move_unchecked() {
    let mut game_state = GameState::new(
        PieceType::Mono,
        true,
        Board::new(),
        0,
        0,
        Color::Blue,
        vec![PieceType::Mono],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let m = Move::Set(SetMove::new(Color::Blue, PieceType::Mono, 0, 0, false, Rotation::None));

    game_state.apply_move_unchecked(&m, 4);

    assert_eq!(game_state.get_board().get_cell(0, 0), Some(Color::Blue));
    assert!(game_state.get_color_pieces(Color::Blue).is_empty());
    assert_eq!(game_state.get_last_move(Color::Blue), &Some(m));
    assert_eq!(game_state.get_points_for_color(Color::Blue), 16); // 10 for no pieces left + 5 for last piece being mono + 1 for the tile placed
    assert_eq!(game_state.get_points_for_team(Team::One), 26); // 16 for blue and 10 for red because it does not have any pieces left
    assert_eq!(game_state.get_turn(), 4);
    assert_eq!(game_state.get_round(), 2);
    assert_eq!(game_state.get_current_turn_color(), Color::Blue);
}

#[test]
fn test_apply_set_move() {
    let mut game_state = GameState::new(
        PieceType::Mono,
        true,
        Board::new(),
        0,
        0,
        Color::Blue,
        vec![PieceType::Mono],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let m = Move::Set(SetMove::new(Color::Blue, PieceType::Mono, 0, 0, false, Rotation::None));

    assert!(game_state.apply_move(&m, 1));
    assert_eq!(game_state.get_board().get_cell(0, 0), Some(Color::Blue));
    assert_eq!(game_state.get_points_for_color(Color::Blue), 16);
    assert_eq!(game_state.get_turn(), 1);
    assert_eq!(game_state.get_round(), 1);
    assert_eq!(game_state.get_current_turn_color(), Color::Yellow);

    let state_after_success = game_state.clone();
    let invalid_move = Move::Set(SetMove::new(Color::Blue, PieceType::Mono, 0, 0, false, Rotation::None));

    assert!(!game_state.apply_move(&invalid_move, 2));
    assert_eq!(game_state, state_after_success);

}

#[test]
fn test_apply_skip_move() {
    let mut game_state = GameState::new(
        PieceType::Mono,
        true,
        Board::new(),
        0,
        2,
        Color::Blue,
        vec![PieceType::Mono],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );

    assert!(game_state.apply_move(&Move::Skip(Color::Blue), 5));
    assert_eq!(game_state.get_turn(), 5);
    assert_eq!(game_state.get_round(), 2);
    assert_eq!(game_state.get_current_turn_color(), Color::Yellow);

    assert!(game_state.apply_move(&Move::Skip(Color::Yellow), 6));
    assert_eq!(game_state.get_turn(), 6);
    assert_eq!(game_state.get_round(), 2);
    assert_eq!(game_state.get_current_turn_color(), Color::Red);

    assert!(game_state.apply_move(&Move::Skip(Color::Red), 7));
    assert_eq!(game_state.get_turn(), 7);
    assert_eq!(game_state.get_round(), 2);
    assert_eq!(game_state.get_current_turn_color(), Color::Green);

    assert!(game_state.apply_move(&Move::Skip(Color::Green), 8));
    assert_eq!(game_state.get_turn(), 8);
    assert_eq!(game_state.get_round(), 3);
    assert_eq!(game_state.get_current_turn_color(), Color::Blue);
}

#[test]
fn test_round_after_player1_skipped() {
    let mut game_state = GameState::new(
        PieceType::Domino,
        true,
        Board::new(),
        0,
        1,
        Color::Blue,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );

    game_state.apply_move_unchecked(&Move::Skip(Color::Blue), 5);
    assert_eq!(game_state.get_turn(), 5);
    assert_eq!(game_state.get_round(), 2);
}

