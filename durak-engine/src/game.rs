use crate::{
    deck::{Deck, DeckSize}, error::AppError::{self, CardIsOutOfBounds, Defender, InvalidCard, MoveError, NotPlaying, RuleBreaking, TableisEmpty}, game::{  GameState::{Playing, Setup}, ThrowInType::Neighbors, TransferMode::Transferable, }, rules::{allow_transfer, attacker_allowance, beats}, table::Table,
};


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Player {
    pub hand: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    Setup,
    Playing,
    GameOver,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferMode {
    Transferable,
    #[default]
    ThrowIn,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThrowInType {
    #[default]
    Neighbors,
    All,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchStyle {
    #[default]
    Fair,
    Tricky,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndGameType {
    #[default]
    Classic,
    Draw,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameModes{
    pub transfer: TransferMode,
    pub throwin: ThrowInType,
    pub style: MatchStyle,
    pub endgame: EndGameType,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Game {
    deck: Deck,
    players: [Player; 6], //since 6 is the max player count
    players_count: u8,
    attacker: u8,
    defender: u8,
    discard: u64,
    table: Table,
    defender_hand_at_bout_start: u8,
    state: GameState,
    rules: GameModes,
    initial_attacker: Option<u8>,
    attacker_passed: bool,
    throw_in_players: [Option<u8>; 6],
    pass_counter: [Option<u8>; 6],
}

impl Player {
    pub fn new() -> Self {
        Self { hand: 0 }
    }
}

impl Game {
    pub fn new(players_count: u8, size: DeckSize, rules: GameModes) -> Self {
        assert!(players_count >= 2 && players_count <= 6);

        Self {
            deck: Deck::new(size),
            players: std::array::from_fn(|_| Player::new()),
            players_count,
            attacker: 0,
            defender: 0,
            discard: 0,
            table: Table::new(),
            defender_hand_at_bout_start: 0,
            state: Setup,
            rules,
            initial_attacker: None,
            attacker_passed: false,
            throw_in_players: [None; 6],
            pass_counter: [None; 6],
        }
    }

    pub fn deal(&mut self) {
        for _ in 0..6 {
            for i in 0..self.players_count as usize {
                if let Some(card) = self.deck.pop() {
                    self.pop_card_to_hand(i as u8, card);
                }
            }
        }
    }

    pub fn draw(&mut self, player: u8) {
        let hand = self.players[player as usize].hand;
        let hand_size = hand.count_ones();

        if hand_size < 6 {
            for _ in 0..6 - hand_size {
                if let Some(card) = self.deck.pop() {
                    self.pop_card_to_hand(player, card);
                }
            }
        }
    }

    pub fn pop_card_to_hand(&mut self, player: u8, card: u8) {
        self.players[player as usize].hand |= 1u64 << card
    }

    pub fn turn_init(&mut self) {
        let mut lowest_trump: u8 = 255;
        let trump_mask: u64 = 0x1111111111111111 << (self.deck.get_trump_card() % 4);
        let mut attacker_index: usize = 0;
        for i in 0..self.players_count as usize {
            let trump_hand = self.players[i].hand & trump_mask;
            if trump_hand.trailing_zeros() != 64
                && trump_hand.trailing_zeros() < lowest_trump as u32
            {
                lowest_trump = trump_hand.trailing_zeros() as u8;
                attacker_index = i
            }
        }
        self.attacker = attacker_index as u8;
        self.defender = (attacker_index as u8 + 1) % self.players_count;
        self.defender_hand_at_bout_start = 5; //five card first bout rule

        if self.rules.throwin == Neighbors {
            self.throw_in_players[0] = Some(self.find_active(self.defender))
        } else {
            for i in 0..6 {
                self.throw_in_players[i] = Some(i as u8)
            }
        }

        
        self.state = Playing;
    }

    pub fn attack(&mut self, card: u8, player: u8) -> Result<(), AppError> {
        if self.state != Playing {
            return Err(NotPlaying);
        }

        if player != self.attacker && self.throw_in_players.contains(&Some(player)) == false { return Err(RuleBreaking);}

        if player == self.defender {
            return Err(Defender)
        }

        if player != self.attacker && self.attacker_passed == false {
            return Err(RuleBreaking)
        }

        if card >= 52 {return Err(CardIsOutOfBounds);}

        let attacker_have_card = (self.players[player as usize].hand & (1u64 << card)) != 0;
        if !attacker_have_card {
            return Err(InvalidCard);
        }

        let mut max_attack: u8 = 6;

        if self.defender_hand_at_bout_start < 6 {
            max_attack = self.defender_hand_at_bout_start
        }

        if !attacker_allowance(&self.table, card, max_attack) {
            return Err(RuleBreaking);
        }

        for i in 0..max_attack as usize {
            if self.table.attack_cards[i].is_none() {
                self.table.attack_cards[i] = Some(card);
                self.players[player as usize].hand &= !(1u64 << card);
                break;
            }
        }
        self.pass_counter[self.defender as usize] = None;
        Ok(())
    }

    pub fn defend(&mut self, attack_slot: u8, card: u8, player: u8) -> Result<(), AppError> {
        if self.state != Playing {
            return Err(NotPlaying);
        }

        if player != self.defender {
            return Err(RuleBreaking)
        }

        if card >= 52 {return Err(InvalidCard);}

        if attack_slot >= 6 {
            return Err(RuleBreaking);
        }
        if self.table.attack_cards[attack_slot as usize].is_none() {
            return Err(RuleBreaking);
        }
        if self.table.defense_cards[attack_slot as usize].is_some() {
            return Err(RuleBreaking);
        }
        let defender_have_card = (self.players[self.defender as usize].hand & (1u64 << card)) != 0;
        if !defender_have_card {
            return Err(InvalidCard);
        }

        if let Some(attack_card) = self.table.attack_cards[attack_slot as usize] {
            if beats(attack_card, card, self.deck.get_trump_card() % 4) {
                self.table.defense_cards[attack_slot as usize] = Some(card);
                self.players[self.defender as usize].hand &= !(1u64 << card)
            } else {return Err(MoveError)}
        }
        Ok(())
    }

    pub fn take(&mut self, player: u8) -> Result<(), AppError>{
        if self.state != Playing {
            return Err(NotPlaying);
        }
        if self.table.is_empty() {
            return Err(TableisEmpty);
        }

        if player != self.defender {
            return Err(RuleBreaking)
        }

        for i in 0..6 {
            if let Some(card) = self.table.attack_cards[i] {
                self.pop_card_to_hand(self.defender, card);
                self.table.attack_cards[i] = None
            }
            if let Some(card) = self.table.defense_cards[i] {
                self.pop_card_to_hand(self.defender, card);
                self.table.defense_cards[i] = None
            }
        }

        if self.initial_attacker.is_none() {
            self.replenish_cards(self.attacker);
        } else {
            self.replenish_cards(self.initial_attacker.expect("Impossible State"));
        }
        
        if self.pass_counter.iter().flatten().count() >= (self.players_count - 1) as usize { self.end_bout(false); }


        Ok(())
    }

    pub fn pass(&mut self, player: u8) -> Result<(), AppError> {
        if self.state != Playing {
            return Err(NotPlaying);
        }

        if self.table.is_empty() {
            return Err(TableisEmpty);
        }

        if player == self.attacker {
            self.attacker_passed = true;
            self.pass_counter[player as usize] = Some(1);
            return Ok(())
        }

        if player != self.defender {
            self.pass_counter[player as usize] = Some(1);
            return Ok(())
        }

        if player == self.defender {
            self.pass_counter[player as usize] = Some(1);

            for i in 0..6 {
                if let Some(_card_attack) = self.table.attack_cards[i] {
                    if self.table.defense_cards[i].is_none() {
                        return Err(RuleBreaking);
                    }
                }
            }

            for i in 0..6 {
                if let Some(card) = self.table.attack_cards[i] {
                    self.discard |= 1u64 << card;
                    self.table.attack_cards[i] = None
                }
                if let Some(card) = self.table.defense_cards[i] {
                    self.discard |= 1u64 << card;
                    self.table.defense_cards[i] = None
                }
            }

            if self.initial_attacker.is_none() {
                self.replenish_cards(self.attacker);
            } else {
                self.replenish_cards(self.initial_attacker.expect("Impossible state"));
            }
            if self.pass_counter.iter().flatten().count() >= self.players_count as usize { self.end_bout(true); }

            return Ok(())
        } else {return Err(RuleBreaking)}
    }

    pub fn transfer(&mut self, card: u8, player: u8) -> Result<(), AppError> {
        if player != self.defender {
            return Err(RuleBreaking)
        }

        let defender_have_card = (self.players[self.defender as usize].hand & (1u64 << card)) != 0;
        if !defender_have_card {
            return Err(InvalidCard);
        }

        if allow_transfer(&self.table, card, self.get_transfer_state(), &self) {
            self.initial_attacker.get_or_insert(self.attacker);

            self.shift_roles();
            if self.rules.throwin == Neighbors {
                self.throw_in_players[0] = Some(self.find_active(self.defender))
            } else {
                for i in 0..6 {
                    self.throw_in_players[i] = Some(i as u8)
                }
            }

            self.defender_hand_at_bout_start = self.get_defender_hand_len();
            self.attack(card, self.attacker).unwrap();

            return Ok(())
        } else {return Err(RuleBreaking)}
    }

    fn replenish_cards(&mut self, initial_attacker: u8) {
        for step in 0..self.players_count {
            let chair = (initial_attacker + step) % self.players_count;
            if chair != self.defender {
                self.draw(chair);
            }
        }

        self.draw(self.defender);
    }

    fn end_bout(&mut self, is_defended: bool) {
        if !is_defended {
            self.attacker = self.find_active(self.defender);
            self.defender = self.find_active(self.attacker);
        } else {
            self.attacker = self.find_active(self.attacker);
            self.defender = self.find_active(self.attacker);
        }

        self.defender_hand_at_bout_start =
            self.players[self.defender as usize].hand.count_ones() as u8;

        let active_players = (0..self.players_count)
            .filter(|&x| self.is_active(x))
            .count();

        self.initial_attacker = None;
        self.throw_in_players.fill(None);

        if self.rules.throwin == Neighbors {
            self.throw_in_players[0] = Some(self.find_active(self.defender))
        } else {
            for i in 0..6 {
                self.throw_in_players[i] = Some(i as u8)
            }
        }
        self.attacker_passed = false;

        if active_players <= 1 {
            self.state = GameState::GameOver;
        }
    }

    pub fn is_active(&self, chair: u8) -> bool {
        if self.deck.len != 0 {
            return true;
        }
        self.players[chair as usize].hand != 0
    }

    pub fn find_active(&self, chair: u8) -> u8 {
        let mut x = chair;
        for i in 1..self.players_count {
            let next_player = (chair + i) % self.players_count;
            if self.is_active(next_player) {
                x = next_player;
                break;
            }
        }
        x
    }

    pub fn find_previous_active(&self, chair: u8) -> u8 {
        let mut x = chair;
        for i in 1..self.players_count {
            let previous_player = (chair - i) % self.players_count;
            if self.is_active(previous_player) {
                x = previous_player;
                break;
            }
        }
        x
    }

    fn shift_roles(&mut self) {self.attacker = self.defender; self.defender = self.find_active(self.attacker)}

    //Getters
    pub fn get_state(&self) -> GameState {self.state}
    pub fn get_hand(&self, player: u8) -> u64 {self.players[player as usize].hand}
    pub fn get_attacker(&self) -> u8 {self.attacker}
    pub fn get_defender(&self) -> u8 {self.defender}
    pub fn get_players_count(&self) -> u8 {self.players_count}
    pub fn get_table(&self) -> Table {self.table}
    pub fn get_trump_card(&self) -> u8 {self.deck.get_trump_card()}
    pub fn get_deck(&self) -> &[u8] {self.deck.get_cards()}
    pub fn get_deck_len(&self) -> u8 {self.deck.len}
    pub fn get_transfer_state(&self) -> bool {self.rules.transfer == Transferable}
    pub fn get_hand_len(&self, player: u8) -> u8 {self.players[player as usize].hand.count_ones() as u8}
    pub fn get_attacker_hand_len(&self) -> u8 {self.players[self.get_attacker() as usize].hand.count_ones() as u8}
    pub fn get_defender_hand_len(&self) -> u8 {self.players[self.get_defender() as usize].hand.count_ones() as u8}
}

#[cfg(test)]
mod tests {
use crate::{deck::DeckSize::TwentyFour, game::GameState::GameOver};

    use super::*;

    #[test]
    fn test_find_active() {
        let mut game = Game::new(3, TwentyFour, GameModes::default());

        game.deck.len = 0;
        game.players[0].hand = 0;
        game.players[1].hand = 0;
        game.players[2].hand = 1;

        let x = game.find_active(0);
        assert_eq!(x, 2);
    }

    #[test]
    fn test_end_bout() {
        let mut game = Game::new(3, TwentyFour, GameModes::default());

        game.deck.len = 0;
        game.players[0].hand = 0;
        game.players[1].hand = 0;
        game.players[2].hand = 1;
        game.attacker = 1;
        game.defender = 2;
        game.table.attack_cards[0] = Some(1);
        game.table.defense_cards[0] = Some(5);
        game.state = Playing;
        game.pass_counter.fill(Some(1));
        game.pass_counter[2] = None;
        game.pass(2).unwrap();

        assert_eq!(game.state, GameOver)
    }

    #[test]
    fn test_pass_rotation() {
        let mut game = Game::new(3, TwentyFour, GameModes::default());

        game.deck.len = 0;

        game.players[0].hand = 1;
        game.players[1].hand = 1;
        game.players[2].hand = 1;

        game.attacker = 0;
        game.defender = 1;

        game.table.attack_cards[0] = Some(1);
        game.table.defense_cards[0] = Some(5);

        game.state = Playing;
        game.pass_counter.fill(Some(1));


        game.pass(1).unwrap();
        assert_eq!(game.attacker, 1);
        assert_eq!(game.defender, 2);
    }

    #[test]
    fn test_take_rotation() {
        let mut game = Game::new(3, TwentyFour, GameModes::default());

        game.deck.len = 0;

        game.players[0].hand = 1;
        game.players[1].hand = 1;
        game.players[2].hand = 1;

        game.attacker = 0;
        game.defender = 1;

        game.table.attack_cards[0] = Some(1);

        game.state = Playing;
        game.pass_counter.fill(Some(1));

        game.take(game.defender).unwrap();
        assert_eq!(game.attacker, 2);
        assert_eq!(game.defender, 0);
    }

    #[test]
    fn test_turn_init() {
        let mut game = Game::new(3, TwentyFour, GameModes::default());
        game.deck.len = 0;
        game.deck.set_trump_card(2);
        game.players[0].hand = 1u64 << 30;
        game.players[1].hand = 1u64 << 6;
        game.players[2].hand = 1u64 << 10;
        game.turn_init();
        assert_eq!(game.attacker, 1);
        assert_eq!(game.defender, 2);
    }

    #[test]
    fn test_transfer() {
        let mut game = Game::new(3, TwentyFour, GameModes{transfer: Transferable, ..GameModes::default()});
        game.state = Playing;
        game.deck.len = 0;
        game.defender_hand_at_bout_start = 6;
        game.players[0].hand = 1;
        game.players[1].hand = 7; //first three bits enabled to have the required cards
        game.players[2].hand = 5000; // giving enough cards to allow transfer

        game.attacker = 0;
        game.defender = 1;

        game.table.attack_cards[0] = Some(1);

        game.transfer(2, game.defender).unwrap();

        assert_eq!(game.attacker, 1);
        assert_eq!(game.defender, 2);
        assert_eq!(game.table.attack_cards[0], Some(1));
        assert_eq!(game.table.attack_cards[1], Some(2));
    }

        #[test]
    fn test_throwin() {
        let mut game = Game::new(3, TwentyFour, GameModes{throwin: Neighbors, ..GameModes::default()});
        game.state = Playing;
        game.deck.len = 0;
        game.defender_hand_at_bout_start = 6;
        game.players[0].hand = 1;
        game.players[1].hand = 7;
        game.players[2].hand = 7;

        game.attacker = 0;
        game.defender = 1;
        game.throw_in_players[0] = Some(2);
        game.table.attack_cards[0] = Some(1);
        game.attacker_passed = true;
        game.attack(2, 2).unwrap();

        assert_eq!(game.table.attack_cards[1], Some(2))
    }
}
