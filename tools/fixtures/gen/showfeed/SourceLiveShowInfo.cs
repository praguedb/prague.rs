#nullable enable

using MessagePack;
using Prague.Core;

namespace ShowFeed;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.source.live-show.cache.v1")]
public sealed partial class SourceLiveShowInfo
{
    [Key(0)]
    [DataCacheKey]
    public ShowKey Key { get; set; }

    [Key(1)]
    public long ShowId { get; set; }

    [Key(2)]
    public ShowStatus Status { get; set; }

    [Key(3)]
    public int StatusCode { get; set; }

    [Key(4)]
    public int HeadlinerScore { get; set; }

    [Key(5)]
    public int OpenerScore { get; set; }

    [Key(6)]
    public List<SetScore> Sets { get; set; } = [];

    [Key(7)]
    public int ClockSeconds { get; set; }

    [Key(8)]
    public StageHealth? Health { get; set; }
}
