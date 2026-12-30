#[cfg(test)]
#[path = "tests/gamerulelogic.rs"]
mod tests;


use std::collections::HashSet;

use crate::games::blokus2027::{ board::Board, color::Color, constants::*, coordinate::Coordinate, gamestate::GameState, r#move::{Move, SetMove}, piece::{
                        Piece, 
                        PieceType
                    }, rotation::Rotation
                };

/// Returns all legal moves for the active color in the given position.
/// Includes the Skip Move. The Skip Move will be at the end of the vector.
///
/// This helper delegates to the first-round or regular-placement generator
/// depending on the current round and never includes a pass/skip move.
pub fn get_possible_moves(gamestate: &GameState) -> Vec<Move> {
    if gamestate.get_round() == 1 {
        return get_possible_start_moves(gamestate);
    }
    let mut possible_moves = get_possible_set_moves(gamestate);
    possible_moves.push(Move::Skip(gamestate.get_current_turn_color()));
    possible_moves
}

/// Returns all legal opening placements for the active color in round one.
///
/// The starting piece must be placed along the outer border in one of the valid
/// transformed orientations.
pub fn get_possible_start_moves(gamestate: &GameState) -> Vec<Move> {
    let mut moves: Vec<Move> = vec![];
    let piece: PieceType = gamestate.get_starting_piece();

    for variant in piece.all_variants(true) {
        let (relative_coordinates, (rotation, is_flipped)) = variant;

        // Calculate the bounding box of the piece variant
        let mut max_x = isize::MIN;
        let mut max_y = isize::MIN;

        for coord in &relative_coordinates {
            if coord.x > max_x {
                max_x = coord.x;
            }
            if coord.y > max_y {
                max_y = coord.y;
            }
        }

        // Add all possible border placements
        for x in 0..(BOARD_SIZE_I - max_x) {
            let mut m = Move::Set(SetMove::new(gamestate.get_current_turn_color(), piece, x as usize, 0, is_flipped, rotation)); 

            if is_valid_move(gamestate, &m) {moves.push(m)}

            m = Move::Set(SetMove::new(gamestate.get_current_turn_color(), piece, x as usize, (BOARD_SIZE_I - 1 - max_y) as usize, is_flipped, rotation));

            if is_valid_move(gamestate, &m) {moves.push(m)}
        }

        for y in 0..(BOARD_SIZE_I - max_y) {
            let mut m = Move::Set(SetMove::new(gamestate.get_current_turn_color(), piece, 0, y as usize, is_flipped, rotation));

            if is_valid_move(gamestate, &m) {moves.push(m)}

            m = Move::Set(SetMove::new(gamestate.get_current_turn_color(), piece, (BOARD_SIZE_I - 1 - max_x) as usize, y as usize, is_flipped, rotation)); 

            if is_valid_move(gamestate, &m) {moves.push(m)}
        }
    }

    moves
}

/// Returns all legal regular placements for the active color after round one.
///
/// This function combines the valid corner fields with each remaining piece type.
pub fn get_possible_set_moves(gamestate: &GameState) -> Vec<Move> {
    let mut moves: Vec<Move> = vec![];

    let valid_fields: Vec<Coordinate> = get_valid_fields(gamestate.get_board(), &gamestate.get_current_turn_color());

    for piece in gamestate.get_color_pieces(gamestate.get_current_turn_color()) {
        let piece_moves = get_possible_moves_for_piece(gamestate, piece, &valid_fields);
        moves.extend(piece_moves);
    }

    moves
}

/// Returns all legal placements for a specific piece on the supplied candidate fields.
///
/// This is used for the main-placement phase after the starting round and only
/// considers board positions that already passed the corner-contact check.
pub fn get_possible_moves_for_piece(gamestate: &GameState, piece: &PieceType, valid_fields: &[Coordinate]) -> Vec<Move> {
    let mut moves: Vec<Move> = vec![];
    let mut seen: HashSet<(usize, usize, bool, Rotation)> = HashSet::new();

    for field in valid_fields {
        for variant in piece.all_variants(true) {
            let (relative_coordinates, (rotation, is_flipped)) = variant;

            // Align each block of the variant to this candidate corner field.
            for anchor in &relative_coordinates {
                let origin_x = field.x - anchor.x;
                let origin_y = field.y - anchor.y;

                if origin_x < 0 || origin_y < 0 {
                    continue;
                }

                let sm = SetMove::new(
                    gamestate.get_current_turn_color(),
                    *piece,
                    origin_x as usize,
                    origin_y as usize,
                    is_flipped,
                    rotation,
                );

                if !seen.insert((sm.x, sm.y, sm.is_flipped, sm.rotation)) {
                    continue;
                }

                let m = Move::Set(sm);
                if is_valid_move(gamestate, &m) {
                    moves.push(m)
                }
            }
        }
    }

    moves
}

/// Returns all empty board cells that are legal placement candidates for `color`.
///
/// A candidate must be diagonally adjacent to an existing tile of that color, not
/// be occupied, and not touch the same color along a shared border.
pub fn get_valid_fields(board: &Board, color: &Color) -> Vec<Coordinate> {

    let mut valid_fields: Vec<Coordinate> = Vec::new();

    for colored_field in get_colored_fields(board, color) {
        for dx in [-1, 1] {
            for dy in [-1, 1] {
                let corner = Coordinate {
                    x: colored_field.x + dx,
                    y: colored_field.y + dy,
                };

                // Check if the corner is already in the valid_fields vector
                if valid_fields.iter().any(|&c| c.x == corner.x && c.y == corner.y) {
                    continue;
                }

                // Check if the corner is within boounds
                if corner.x < 0
                    || corner.x >= BOARD_SIZE_I
                    || corner.y < 0
                    || corner.y >= BOARD_SIZE_I
                {
                    continue;
                }

                // Check if the corner is already occupied
                if board.get_cell(corner.x as usize, corner.y as usize).is_some() {
                    continue;
                }

                //Check if the corner is adjacent to any piece of the same color
                if [
                    Coordinate { x: corner.x - 1, y: corner.y },
                    Coordinate { x: corner.x + 1, y: corner.y },
                    Coordinate { x: corner.x, y: corner.y - 1 },
                    Coordinate { x: corner.x, y: corner.y + 1 },
                ]
                .iter()
                .any(|neighbor| {
                           neighbor.x >= 0
                        && neighbor.x < BOARD_SIZE_I
                        && neighbor.y >= 0
                        && neighbor.y < BOARD_SIZE_I
                        && board.get_cell(neighbor.x as usize, neighbor.y as usize) == Some(*color)
                }){
                    continue;
                }

                valid_fields.push(corner);
            }
        }
    }

    valid_fields
}

/// Returns every occupied coordinate belonging to the given color.
pub fn get_colored_fields(board: &Board, color: &Color) -> Vec<Coordinate> {
    let mut colored_fields: Vec<Coordinate> = vec![];

    for y in 0..BOARD_SIZE {
        for x in 0..BOARD_SIZE {
            if board.get_cell(x, y) == Some(*color) {
                colored_fields.push(Coordinate::new(x as isize, y as isize));
            }
        }
    }

    colored_fields
}

/// Returns whether a move is legal in the current game state.
///
/// Checks according to the rules of Blokus, including piece availability, board boundaries, occupied cells, and corner contact requirements.
pub fn is_valid_move(gamestate: &GameState, m: &Move) -> bool {
    // Check if the move is a skip move
    let sm = if let Move::Set(sm) = m {
        sm
    } else {
        if gamestate.get_round() == 1 {
            return false; // Skip moves are not allowed in the first round
        }

        return matches!(m, Move::Skip(color) if *color == gamestate.get_current_turn_color());
    };

    // Check if the move is for the current turn color
    if sm.color != gamestate.get_current_turn_color() {
        return false;
    }

    // Check if team has the piece available
    let team_pieces = gamestate.get_color_pieces(sm.color);
    if !team_pieces.contains(&sm.piece) {
        return false;
    }

    // Check if all coordinates are within bounds and not occupied.
    let transformed_coordinates: Vec<Coordinate> = (Piece::new(sm.piece, sm.rotation, sm.is_flipped)).get_coordinates();
    let mut placed_cells: Vec<Coordinate> = Vec::with_capacity(transformed_coordinates.len());

    for coord in &transformed_coordinates {
        let board_x = sm.x as isize + coord.x;
        let board_y = sm.y as isize + coord.y;

        if !(0..BOARD_SIZE_I).contains(&board_x) || !(0..BOARD_SIZE_I).contains(&board_y)
        {
            return false; // Out of bounds
        }

        if gamestate.get_board().get_cell(board_x as usize, board_y as usize).is_some() {
            return false; // Cell is already occupied
        }

        placed_cells.push(Coordinate { x: board_x, y: board_y });
    }

    let mut has_corner_contact = false;

    for cell in &placed_cells {
        // Direct edge-contact with own pieces is not allowed.
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let nx = cell.x + dx;
            let ny = cell.y + dy;

            if !(0..BOARD_SIZE_I).contains(&nx) || !(0..BOARD_SIZE_I).contains(&ny) {
                continue;
            }

            if gamestate.get_board().get_cell(nx as usize, ny as usize) == Some(sm.color) {
                return false;
            }
        }

        // A legal non-initial move must touch an own piece at a corner.
        for (dx, dy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
            let nx = cell.x + dx;
            let ny = cell.y + dy;

            if !(0..BOARD_SIZE_I).contains(&nx) || !(0..BOARD_SIZE_I).contains(&ny) {
                continue;
            }

            if gamestate.get_board().get_cell(nx as usize, ny as usize) == Some(sm.color) {
                has_corner_contact = true;
            }
        }
    }

    // Only enforce corner contact once the team has at least one tile on the board.
    !(!get_colored_fields(gamestate.get_board(), &sm.color).is_empty() && !has_corner_contact)
}