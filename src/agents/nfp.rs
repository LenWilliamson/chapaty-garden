pub mod breakout;
pub mod fade;
pub mod hybrid;

pub use breakout::*;
use chapaty::prelude::{
    EconomicCalendarId, EconomicEvent, EconomicEventImpact, Observation, Ohlcv, StreamView,
};
use chrono::{DateTime, Utc};
pub use fade::*;
pub use hybrid::*;

#[derive(Debug, Copy, Clone, Default)]
enum NfpPhase {
    /// The agent is waiting for a news event to occur.
    #[default]
    AwaitingNews,

    /// A news event has been observed. The agent is now waiting for the
    /// `wait_duration` to elapse before entering a trade.
    PostNews {
        news_time: DateTime<Utc>,
        news_candle: Option<Ohlcv>,
    },
}

impl NfpPhase {
    const fn is_awaiting_news(&self) -> bool {
        matches!(self, Self::AwaitingNews)
    }
}

/// Finds the NFP releases an agent has not handled yet.
///
/// The calendar may list an NFP date more than once, so a release only counts
/// when it is rated high and carries all three values: actual, forecast and
/// previous.
///
/// `handled` is an idempotency check. The newest release stays the newest until
/// the next NFP date, so without it the agent could trade the same release
/// again. The tracker also remembers the calendar state it searched without
/// finding anything new, and skips the search until another event arrives.
#[derive(Debug, Clone, Default)]
struct NfpTracker {
    handled: Option<DateTime<Utc>>,
    searched_up_to: Option<DateTime<Utc>>,
}

impl NfpTracker {
    /// The newest NFP release that was not marked as handled.
    fn next_release<'a>(
        &mut self,
        obs: &'a Observation,
        id: EconomicCalendarId,
    ) -> Option<&'a EconomicEvent> {
        let calendar = obs.market_view.economic_calendar();
        let newest = calendar.last_event(&id).map(|event| event.timestamp);
        if newest == self.searched_up_to {
            return None;
        }

        let release = calendar
            .rev_iter(&id)?
            .find(|event| is_complete_nfp(event))
            .filter(|event| Some(event.timestamp) != self.handled);
        if release.is_none() {
            self.searched_up_to = newest;
        }
        release
    }

    /// Never offer this release again.
    const fn mark_handled(&mut self, release: DateTime<Utc>) {
        self.handled = Some(release);
    }
}

fn is_complete_nfp(event: &EconomicEvent) -> bool {
    event.news_type.as_deref() == Some("nfp")
        && event.economic_impact == EconomicEventImpact::High
        && event.actual.is_some()
        && event.forecast.is_some()
        && event.previous.is_some()
}
