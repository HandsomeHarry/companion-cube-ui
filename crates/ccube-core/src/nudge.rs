//! Nudge pacing: when a detector drift decision becomes a card on screen.
//!
//! The detector decides *whether* the user drifted; this module decides
//! *whether to interrupt them about it*. One drift episode gets at most two
//! cards (the first, then one reminder no sooner than 15 minutes later). A
//! card never stacks on another card, a snooze holds everything back, and
//! repeated snoozes turn the next card into a break suggestion.
//!
//! Pure state, no I/O: the daemon owns one `NudgePacer` behind a mutex and
//! calls it from the detector loop, the card's HTTP actions and the tray.

use serde::Serialize;

/// A second card for the same drift waits at least this long.
pub const REMINDER_AFTER_MS: i64 = 15 * 60_000;
/// First card plus one reminder.
pub const MAX_CARDS_PER_DRIFT: u8 = 2;
/// Holding the card's snooze button for 3 seconds snoozes for this long.
pub const CARD_SNOOZE_MS: i64 = 15 * 60_000;
/// This many card snoozes inside `SNOOZE_WINDOW_MS` turns the next card into
/// a break suggestion.
pub const BREAK_AFTER_SNOOZES: usize = 3;
pub const SNOOZE_WINDOW_MS: i64 = 2 * 3_600_000;

pub const BREAK_MESSAGE: &str = "You've snoozed a few times. Maybe your brain wants a real break? Five minutes away from the screen can reset things.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CardKind {
    /// First card of a drift.
    Nudge,
    /// The one follow-up card, at least 15 minutes after the first.
    Reminder,
    /// Shown instead of a nudge after repeated snoozes.
    Break,
}

/// What the user seems to be working on: the open session, which the user
/// can rename from the card (logged as a correction).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Intention {
    pub session_id: i64,
    pub label: String,
}

/// The card currently on screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Card {
    pub decision_id: i64,
    pub kind: CardKind,
    pub message: String,
    pub intention: Option<Intention>,
    pub shown_ms: i64,
}

/// Why a drift decision did not produce a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hold {
    Snoozed,
    CardOpen,
    TooSoon,
    DriftCapped,
}

/// The user's answer on a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAction {
    /// "Back to it": close the card, the drift episode continues.
    Dismiss,
    /// Parked the distraction in the Vault: the drift episode ends.
    Vault,
    /// Held the snooze button: quiet for `CARD_SNOOZE_MS`.
    Snooze,
}

#[derive(Debug, Clone, Copy)]
struct Drift {
    cards: u8,
    last_card_ms: i64,
}

#[derive(Debug, Default)]
pub struct NudgePacer {
    drift: Option<Drift>,
    card: Option<Card>,
    snooze_until_ms: i64,
    /// Times of card snoozes (not tray snoozes) inside the break window.
    snoozes: Vec<i64>,
}

impl NudgePacer {
    pub fn card(&self) -> Option<&Card> {
        self.card.as_ref()
    }

    pub fn snoozed_until_ms(&self) -> i64 {
        self.snooze_until_ms
    }

    /// The detector judged a drift. Returns the card to show, or why not.
    pub fn on_drift(
        &mut self,
        now_ms: i64,
        decision_id: i64,
        message: &str,
        intention: Option<Intention>,
    ) -> Result<&Card, Hold> {
        if now_ms < self.snooze_until_ms {
            return Err(Hold::Snoozed);
        }
        if self.card.is_some() {
            return Err(Hold::CardOpen);
        }
        let kind = match self.drift {
            None => CardKind::Nudge,
            Some(d) if d.cards >= MAX_CARDS_PER_DRIFT => return Err(Hold::DriftCapped),
            Some(d) if now_ms - d.last_card_ms < REMINDER_AFTER_MS => return Err(Hold::TooSoon),
            Some(_) => CardKind::Reminder,
        };
        self.snoozes.retain(|&t| now_ms - t < SNOOZE_WINDOW_MS);
        let (kind, message) = if self.snoozes.len() >= BREAK_AFTER_SNOOZES {
            self.snoozes.clear();
            (CardKind::Break, BREAK_MESSAGE.to_string())
        } else {
            (kind, message.to_string())
        };
        let cards = self.drift.map_or(0, |d| d.cards) + 1;
        self.drift = Some(Drift {
            cards,
            last_card_ms: now_ms,
        });
        Ok(self.card.insert(Card {
            decision_id,
            kind,
            message,
            intention,
            shown_ms: now_ms,
        }))
    }

    /// The detector judged the user on track: the drift episode is over.
    /// Returns true when an open card should close.
    pub fn on_focused(&mut self) -> bool {
        self.drift = None;
        self.card.take().is_some()
    }

    /// The user answered the open card. Returns the closed card, or `None`
    /// when no card was open (a stale click: nothing changes).
    pub fn on_action(&mut self, now_ms: i64, action: CardAction) -> Option<Card> {
        let card = self.card.take()?;
        match action {
            CardAction::Dismiss => {}
            CardAction::Vault => self.drift = None,
            CardAction::Snooze => {
                self.snooze_until_ms = now_ms + CARD_SNOOZE_MS;
                self.snoozes.push(now_ms);
            }
        }
        Some(card)
    }

    /// Snooze from the tray menu. Doesn't count toward the break suggestion:
    /// it's a planned quiet period, not a brush-off. Returns true when an
    /// open card should close.
    pub fn snooze_for(&mut self, now_ms: i64, ms: i64) -> bool {
        self.snooze_until_ms = now_ms + ms;
        self.card.take().is_some()
    }

    /// Rename the open card's intention after the user corrected it.
    pub fn set_intention_label(&mut self, session_id: i64, label: &str) {
        if let Some(i) = self.card.as_mut().and_then(|c| c.intention.as_mut())
            && i.session_id == session_id
        {
            i.label = label.to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;

    fn drift(p: &mut NudgePacer, now: i64) -> Result<CardKind, Hold> {
        p.on_drift(now, now, "back to it?", None).map(|c| c.kind)
    }

    #[test]
    fn first_drift_shows_a_nudge_card() {
        let mut p = NudgePacer::default();
        assert_eq!(drift(&mut p, 0), Ok(CardKind::Nudge));
        assert_eq!(p.card().unwrap().message, "back to it?");
    }

    #[test]
    fn cards_never_stack() {
        let mut p = NudgePacer::default();
        drift(&mut p, 0).unwrap();
        assert_eq!(drift(&mut p, 20 * MIN), Err(Hold::CardOpen));
    }

    #[test]
    fn one_reminder_after_fifteen_minutes_then_capped() {
        let mut p = NudgePacer::default();
        drift(&mut p, 0).unwrap();
        p.on_action(MIN, CardAction::Dismiss);
        assert_eq!(drift(&mut p, 14 * MIN), Err(Hold::TooSoon));
        assert_eq!(drift(&mut p, 15 * MIN), Ok(CardKind::Reminder));
        p.on_action(16 * MIN, CardAction::Dismiss);
        assert_eq!(drift(&mut p, 60 * MIN), Err(Hold::DriftCapped));
    }

    #[test]
    fn getting_back_on_track_ends_the_drift_and_closes_the_card() {
        let mut p = NudgePacer::default();
        drift(&mut p, 0).unwrap();
        assert!(p.on_focused());
        assert!(p.card().is_none());
        assert_eq!(drift(&mut p, MIN), Ok(CardKind::Nudge));
    }

    #[test]
    fn saving_to_vault_ends_the_drift() {
        let mut p = NudgePacer::default();
        drift(&mut p, 0).unwrap();
        assert!(p.on_action(MIN, CardAction::Vault).is_some());
        assert_eq!(drift(&mut p, 2 * MIN), Ok(CardKind::Nudge));
    }

    #[test]
    fn card_snooze_holds_for_fifteen_minutes() {
        let mut p = NudgePacer::default();
        drift(&mut p, 0).unwrap();
        p.on_action(0, CardAction::Snooze);
        assert_eq!(drift(&mut p, 14 * MIN), Err(Hold::Snoozed));
        assert_eq!(drift(&mut p, 15 * MIN), Ok(CardKind::Reminder));
    }

    #[test]
    fn repeated_snoozes_suggest_a_break_once() {
        let mut p = NudgePacer::default();
        let mut t = 0;
        for _ in 0..BREAK_AFTER_SNOOZES {
            drift(&mut p, t).unwrap();
            p.on_action(t, CardAction::Snooze);
            p.on_focused();
            t += CARD_SNOOZE_MS;
        }
        assert_eq!(drift(&mut p, t), Ok(CardKind::Break));
        assert_eq!(p.card().unwrap().message, BREAK_MESSAGE);
        p.on_focused();
        assert_eq!(drift(&mut p, t + MIN), Ok(CardKind::Nudge));
    }

    #[test]
    fn old_snoozes_age_out_of_the_break_window() {
        let mut p = NudgePacer::default();
        let mut t = 0;
        for _ in 0..BREAK_AFTER_SNOOZES {
            drift(&mut p, t).unwrap();
            p.on_action(t, CardAction::Snooze);
            p.on_focused();
            t += SNOOZE_WINDOW_MS;
        }
        assert_eq!(drift(&mut p, t), Ok(CardKind::Nudge));
    }

    #[test]
    fn tray_snooze_closes_the_card_without_counting_toward_a_break() {
        let mut p = NudgePacer::default();
        drift(&mut p, 0).unwrap();
        assert!(p.snooze_for(0, 30 * MIN));
        assert_eq!(drift(&mut p, 29 * MIN), Err(Hold::Snoozed));
        assert!(p.snoozes.is_empty());
    }

    #[test]
    fn stale_action_with_no_card_changes_nothing() {
        let mut p = NudgePacer::default();
        assert!(p.on_action(0, CardAction::Snooze).is_none());
        assert_eq!(p.snoozed_until_ms(), 0);
    }

    #[test]
    fn correcting_the_intention_updates_the_open_card() {
        let mut p = NudgePacer::default();
        let i = Intention {
            session_id: 7,
            label: "Email".into(),
        };
        p.on_drift(0, 1, "hey", Some(i)).unwrap();
        p.set_intention_label(7, "Thesis chapter 2");
        assert_eq!(
            p.card().unwrap().intention.as_ref().unwrap().label,
            "Thesis chapter 2"
        );
    }
}
