# Formal Specification: NFP News (Fade)

## 1. Summary

`NfpFade` is the **mean-reversion** counterpart to `NfpBreakout`. After each **Non-Farm Payrolls (NFP)** release it fades the news candle: once a configurable wait has elapsed, it enters **against the candle's body** (bearish body -> Long, bullish body -> Short), betting that the initial spike overshoots and partially reverses. The take-profit is anchored to the news candle's body, and the stop-loss is derived from a fixed risk-reward ratio. Each NFP release is entered at most once. Only NFP is traded: it is the release that moves the market the most.

## 2. Environment

**Preset:** `EnvPreset::NinjaTraderCme6e1mUsEmpHighEventsOnly`
**Why:** Like the breakout, the fade reads exactly two streams — the economic calendar and a fast intraday OHLCV feed. This preset supplies 1-minute EUR/USD CME futures (`6E`, current front-month quarterly contract) and the US Employment, high-importance events. The agent keeps only the NFP releases among them.

## 3. Observation Inputs

- **Time:** `obs.market_view.current_timestamp()` to test whether `wait_duration` has elapsed since the release.
- **Economic Calendar:** `NfpTracker::next_release` (in `nfp.rs`) to detect the triggering release and read its `timestamp`. It returns the newest event that is NFP (`news_type == "nfp"`), rated high, has all three values (`actual`, `forecast`, `previous`), and was not marked handled. The calendar may list an NFP date more than once, and this keeps the complete row. After a search without a hit, the tracker skips the search until another calendar event arrives.
- **Market Data (news candle):** `obs.market_view.ohlcv().last_event(&ohlcv_id)`, kept only when `candle.open_timestamp == news_event.timestamp`, to derive the fade direction and the take-profit anchor.
- **Market Data (entry price):** `obs.market_view.try_resolved_close_price(ohlcv_id.symbol)` to price the stop-loss and submit the order.
- **Portfolio State:** `obs.states.any_active_trade_for_agent(&self.identifier())` to enforce at-most-one open position.

State: `NfpPhase` (`AwaitingNews` -> `PostNews { news_time, news_candle }`) plus an `NfpTracker`. Its `mark_handled(release)` is an **idempotency check**: the newest NFP release stays the newest until the next NFP date, so the tracker remembers which one was handled and never offers it again.

## 4. Entry Logic

```
if an active trade already exists for this agent:
    no_op

# Phase transition
if phase == AwaitingNews and an unhandled NFP release is present:
    capture news_candle = the OHLCV candle whose open == news.timestamp
    phase = PostNews { news_time, news_candle }

# Require a resolved news candle, else revert to AwaitingNews (retry the fetch)
if phase != PostNews with a Some(news_candle):
    phase = AwaitingNews; no_op

if now < news_time + wait_duration:             no_op        # still waiting

# Direction FADES the news candle body:
#   Bearish body -> Long, Bullish body -> Short, Doji -> abort
if news_candle is a Doji:
    mark_handled(news_time)          # never retry this release
    phase = AwaitingNews; no_op

entry = current resolved close
submit a market OpenCmd (entry_price = None) with the computed TP & SL
mark_handled(news_time)
phase = AwaitingNews
```

## 5. Exit Logic

Exits are delegated to the bracket on the `OpenCmd`; `act` never closes a position discretionarily:

- **Take-Profit** — anchored to the news candle, measured from its **close** toward (or beyond) its **open**:
  - Long (fading a bearish candle): `TP = news_close + body_size * take_profit_risk_factor`
  - Short (fading a bullish candle): `TP = news_close - body_size * take_profit_risk_factor`
  - where `body_size = |news_open - news_close|`.
- **Stop-Loss** — derived from the entry, the take-profit, and the RRR:
  - Long: `SL = entry - (TP - entry) * risk_reward_ratio`
  - Short: `SL = entry + (entry - TP) * risk_reward_ratio`

## 6. Parameters

| Field                     | Default (`baseline`) | Grid range (`baseline` grid)   |
| ------------------------- | -------------------- | ------------------------------ |
| `wait_duration`           | `420s` (7 min)       | `[5 min, 30 min)`, 1-min steps |
| `take_profit_risk_factor` | `1.27`               | `[0.5, 3.0]`, step `0.01`      |
| `risk_reward_ratio`       | `0.276`              | `[0.1, 1.0]`, step `0.01`      |

`take_profit_risk_factor` is how much of the news-candle body the reversal is expected to recover: `0.0` targets the close, `1.0` a full reversal back to the open, `> 1.0` an overshoot beyond the open. `risk_reward_ratio = |risk| / |reward|` and must be strictly `> 0.0`.

> The `main.rs` baseline overrides the constructor defaults to `wait_duration = 8 min`, `take_profit_risk_factor = 1.25`, `risk_reward_ratio = 1.0 / 2.8`.

## 7. Assumptions / Out of Scope

- Trades a **fixed quantity of `1.0`** contract. Risk-based position sizing is out of scope.
- **One position at a time**, and **one trade per NFP release** (guarded by the `NfpTracker`).
- The entry-price lookup uses `?`, so a missing resolved price propagates an error rather than yielding `no_op`. By the time `wait_duration` has elapsed the 1-minute stream has resolved, so this is acceptable. The implementation is treated as fixed and must not change.
