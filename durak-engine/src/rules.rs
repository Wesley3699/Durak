use crate::{game::Game, table::Table};

pub fn beats(attack_card: u8, defense_card: u8, trump_suit: u8) -> bool {
    let attack_suit = attack_card % 4;
    let defense_suit = defense_card % 4;
    let attack_rank = attack_card / 4;
    let defense_rank = defense_card / 4;

    (attack_suit == defense_suit && defense_rank > attack_rank)
        || (attack_suit != trump_suit && defense_suit == trump_suit)
}

pub fn attacker_allowance(table: &Table, card: u8, max_attack: u8) -> bool {
    if table.attack_cards.iter().flatten().count() < max_attack as usize
        && (table.is_empty() || table.match_rank(card / 4))
    {
        return true;
    } else {
        return false;
    }
}

pub fn allow_transfer(table: &Table, card: u8, transferable: bool, game: &Game) -> bool {
    if table.is_empty() {return false;}

    let match_attack_rank = (table.attack_cards[0].unwrap() / 4) == (card / 4);
    let attack_cards_len = table.attack_cards.iter().flatten().count() + 1;
    let match_transfer_arm = (game.get_hand_len(game.find_active(game.get_defender()))) >= attack_cards_len as u8;

    transferable && table.defense_cards.iter().all(Option::is_none) && match_attack_rank && match_transfer_arm
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn not_beats_different_suit_not_trump() {
        let x = beats(1, 8, 2);
        assert!(!x);
    }

    #[test]
    fn beats_higher_rank() {
        let x = beats(0, 4, 3);
        assert!(x);
    }

    #[test]
    fn not_beats_higher_rank() {
        let x = beats(4, 0, 3);
        assert!(!x);
    }
    #[test]
    fn beats_lower_trump() {
        let x = beats(0, 4, 0);
        assert!(x);
    }
}
