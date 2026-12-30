# Changelog

## [27.3.0]

# Changes
- New error type `ClientError` with the kind of error, a description, the cause, context (e.g. the received XML) and, with `RUST_BACKTRACE=1`, a backtrace of where the error occurred
   - `Display` gives a short description, `Debug` (e.g. when returned from `main`) gives the full report
- New `on_error` method in the `Client` trait, called with a `ServerError` when the server reports an error (e.g. an invalid move)
   - `ServerError` contains the message of the server, the rejected move and the turn and round
   - Prints the report to stderr by default
- Examples return the error from `main` instead of calling `unwrap`
- Github Actions
   - Publishing
      - Lockfile isnt changed when publishing anymore
      - Stop publishing job if yanked dependency appears in lock file
      - Added option to ignore yanked dependencies in lock file
   - Deactivate auto open pr draft
   - CI
      - Greatly improved MSRV job speed by caching the MSRV binary
      - Improve cache names for better caching
      - Cache backend assets and use in case of download failure of new assets
      - Update artifact upload and download to not use deprecated Node.js 20 anymore

# Breaking API changes
- `start_client_from_commandline_args` now returns `Result<(), ClientError>` instead of `Result<(), Box<dyn std::error::Error>>`
- The functions of `ConnectionHandler` now return `ClientError`

# Fixes
- [#24](https://github.com/software-challenge/player_rust/issues/24) Error handling

## [27.2.7]

# Changes
- Minor refactoring removing dead code and unecissary allocations
- Faulty logic fixes

# Fixes
- [#93](https://github.com/software-challenge/player_rust/issues/93)
- [#95](https://github.com/software-challenge/player_rust/issues/95)

## [27.2.6]

# Changes
- Added workspace for CLI and exlude the cli folder for releases of the library
- Add warning to surpress clippy warning

# Dependencies
- Bump quick-xml from 0.42.0 to 0.43.0
- Bump pin-project-lite and serde_json from yanked versions

# Fixes

## [27.2.5]

# Changes
- Added temporary `on_game_result` to return the game result to a client method. This is a temporary feature to not change the api - should be replaced next season.

# Fixes


## [27.2.4]

# Changes
- Github Actions
   - Publishing
      - Lockfile isnt changed when publishing anymore
      - Stop publishing job if yanked dependency appears in lock file
      - Added option to ignore yanked dependencies in lock file
   - Deactivate auto open pr draft
   - CI
      - Greatly improved MSRV job speed by caching the MSRV binary
      - Improve cache names for better caching
      - Cache backend assets and use in case of download failure of new assets
      - Update artifact upload and download to not use deprecated Node.js 20 anymore

# Fixes

## [27.2.3]

# Changes
- Fixed round number calculation in edge case

# Fixes
- [#71](https://github.com/software-challenge/player_rust/issues/71)

## [27.2.2]

# Changes
- Skip moves are now handled correctly
- `gamerulelogic::get_possible_moves()` now includes the skip move to match its description
- Added example that skips moves
- Test
   - Test if skip moves are handled correctly
- CI / Example Integration Test
   - Uploads all logs into a artifact for easier debugging
   - Caches cargo to hopefully run faster

# Fixes
- [#68](https://github.com/software-challenge/player_rust/issues/68)
- Include skip move in `gamerulelogic::get_possible_moves()` to match its description

## [27.2.1]

# Changes
- Refactored code
- Update Contributing
- Performance increases
   - Piece #55
      - piece_to_coordinate about 45% faster in best case 28% in worst case
      - piece_type_all_variants filtered 55% faster unfiltered 40% faster
   - Gamestate #57
      - apply_move about 35% faster
      - update_gamestate about 54% faster
         - Team points are now only on demand and are cached for the current state so still no duplicate calculations for the same gamestate
      - Removing a piece (part of update_gamestate) about 26% to 13% faster
- Workflows
   - Nighthly releases
   - Mark CI integration test as skipped if download of backend failed
   - Now require to update the version number and changelog in PRs to main
   - Release workflow now works with the branch protection of main
   - Release workflow does not take the new version number as input anymore
   - Potentially fixed the backend download issue
   - Require CHANGELOG changes compared to main for pull requests
   - Cleaned up workflows

# Fixes
- #35
- #58 

## [27.2.0]

# Changes
- Developer documentation
- `on_move_requests` doesn't have an Option as the return type anymore
- `Move` is now an enum with a `Skip` and `Set` variant
- Some functions now return by value and not reference (`get_colored_tiles`, `calculate_points_for_color`, `get_points_for_team`, `get_points_for_color`, `get_last_move`, `get_last_move`, `get_turn`, `get_round`, `get_starting_piece`, `is_starting_team_one`)
- Some functions now take variables by value and not reference (`get_color_pieces`, `set_color_pieces`)

# Breaking API changes
- `on_move_request` now requires a move to be returned (`Move` is no longer wraped in Option)
- Move is now an enum, use `Move::Set(SetMove)` for set moves and `Move::Skip(Color)` to skip
- Some functions now return by value and not reference (`get_colored_tiles`, `calculate_points_for_color`, `get_points_for_team`, `get_points_for_color`, `get_last_move`, `get_last_move`, `get_turn`, `get_round`, `get_starting_piece`, `is_starting_team_one`)
- Some functions now take variables by value and not reference (`get_color_pieces`, `set_color_pieces`)

# Fixes
- #8
- #22
- #37
- #38
- #50
- #51

## [27.1.1]

# Changes
- Moved the API documentation from the README to Rust Docs comments
- Changed folder structure to retain games in the future

# Fixes

## [27.1.0]

# Changes
- Refactored coordinate helper functions for better performance
- Adds tests for the parser
- Adds tests for examples to the CI
   - Because the tests are running games against the Java random player they are effectifly also tests for the client.
- Cleans up the CI and ommits duplicate runs

# Breaking API changes
- The coordinate helper functions now mutate the given vector. See for example [here](https://github.com/software-challenge/player_rust/commit/cffcc9abeb560dd41ee372d6f34acb4c07aee02d#diff-69c63c0aa0c9b3c376b7e9df60c2982dfb31c1beb01040042cca4ca80124c76f). 

# Fixes
- [#40](https://github.com/software-challenge/player_rust/issues/40)
- Edge case communication error

## [27.0.6]

# Changes
- Adds more CI tests
- Adds deployment action
- Corrected the minimum rust version 

# Fixes
- #28

## [27.0.5]

# Changes
- Clippy warnings fixed
- Clippy checks added to the CI for better quality code

# Fixes
- #25


## [27.0.4]

# Changes
- Replace xml-rs with quick-xml for better performance

# Fixes 


## [27.0.3]

# Changes
- Tests
- Performance update for calculating points
- Fix readme

# Fixes 

## [27.0.2]

# Changes
- Functions to calculate points by team and color in game state
- Function to calculate tiles of specified color
- Refactoring

# Fixes
- #12 

## [27.0.1]

# Changes
- Added some potentially missing derives
- Refactored code that switches unnecessarily between isize and usize

# Fixes
- #5 
