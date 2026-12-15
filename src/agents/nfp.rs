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

/// The most recent NFP release the agent can see.
///
/// The calendar may lists every NFP date more than once, so a release only counts
/// when it is rated high and carries all three values: actual, forecast and
/// previous. The caller still has to remember which release it handled, since
/// the same one stays the latest until the next NFP date.
fn latest_nfp_release<'a>(
    obs: &'a Observation,
    id: EconomicCalendarId,
) -> Option<&'a EconomicEvent> {
    obs.market_view
        .economic_calendar()
        .rev_iter(&id)?
        .find(|event| {
            event.news_type.as_deref() == Some("nfp")
                && event.economic_impact == EconomicEventImpact::High
                && event.actual.is_some()
                && event.forecast.is_some()
                && event.previous.is_some()
        })
}
