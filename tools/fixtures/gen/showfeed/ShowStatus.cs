#nullable enable

namespace ShowFeed;

public enum ShowStatus
{
    Scheduled = 0,
    Live = 1,
    Suspended = 2,
    Ended = 3,
    Closed = 4,
    Cancelled = 5,
    Postponed = 6,
    Abandoned = 7,
    Interrupted = 8,
    Delayed = 9,
    Started = 10,
    Unknown = 255,
}
