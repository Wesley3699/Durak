#[derive(Clone, Copy, Debug, PartialEq, Eq)] 
pub enum AppError {
    NotPlaying,
    TableisEmpty,
    MoveError,
    InvalidCard,
    RuleBreaking,
}