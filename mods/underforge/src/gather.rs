use mod_api::{PlayerRef, ServerHost, Text};
use std::sync::{Mutex, MutexGuard, PoisonError};
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
pub fn say(host: &mut dyn ServerHost, player: PlayerRef, key: &str, arguments: Vec<Text>) {
    let _ = player.action_bar(host, Text::translate(key, arguments));
}
pub fn number(value: impl ToString) -> Text {
    Text::literal(value.to_string())
}
