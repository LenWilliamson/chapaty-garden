pub mod breakout;
pub mod fade;
pub mod hybrid;

pub use breakout::*;
use chapaty::prelude::{
    EconomicCalendarId, EconomicEvent, EventTracker, Observation, Ohlcv, OhlcvId,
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
    const fn is_post_news(&self) -> bool {
        matches!(
            self,
            Self::PostNews {
                news_candle: Some(_),
                ..
            }
        )
    }

    fn update(&mut self, tracker: &mut NfpTracker, obs: &Observation, ohlcv_id: OhlcvId) {
        if self.is_post_news() {
            return;
        }

        if let Some(release) = tracker.update(obs) {
            *self = Self::PostNews {
                news_time: release.timestamp,
                news_candle: None,
            };
        }

        if let Self::PostNews {
            news_time,
            news_candle: candle @ None,
        } = self
        {
            *candle = obs.market_view.find_candle(&ohlcv_id, *news_time);
        }
    }
}

/// Follows the newest NFP release in the economic calendar.
///
/// The calendar may list an NFP date more than once, so a release only counts
/// when it is rated high and carries all three values: actual, forecast and
/// previous. The tracker hands out each release once, so the agent cannot trade
/// the same release again.
pub type NfpTracker = EventTracker<EconomicCalendarId, fn(&EconomicEvent) -> bool>;

pub fn nfp_tracker(id: EconomicCalendarId) -> NfpTracker {
    EventTracker::new(id, is_complete_nfp)
}

fn is_complete_nfp(event: &EconomicEvent) -> bool {
    event.news_type.as_deref() == Some("nfp")
        && event.economic_impact.is_high()
        && event.actual.is_some()
        && event.forecast.is_some()
        && event.previous.is_some()
}
