//! Playback session state machine. Implemented at M2/M3.
//! Flow (server is the single source of truth for progress):
//! 1. POST /Items/{id}/PlaybackInfo -> MediaSources + PlayState.PositionTicks
//! 2. mpv start = PositionTicks / 10_000_000 seconds (resume)
//! 3. POST /Sessions/Playing then /Sessions/Playing/Progress every 5s
//!    (PositionTicks, NextMediaQueueId for episode queueing)
//! 4. POST /Sessions/Playing/Stopped on end -> server marks Played,
//!    which is what makes progress sync across devices.
