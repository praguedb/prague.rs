#nullable enable

using MessagePack;
using Prague.Core;

namespace Tenant;

[MessagePackObject]
[DataCache]
[DataCacheTopic("finance.exchange-rate.cache.v1")]
public sealed partial class ExchangeRate
{
    [Key(0)]
    [DataCacheKey]
    public long Pair { get; set; }

    [Key(1)]
    public int Base { get; set; }

    [Key(2)]
    public int Quote { get; set; }

    [Key(3)]
    public string BaseCode { get; set; } = "";

    [Key(4)]
    public string QuoteCode { get; set; } = "";

    [Key(5)]
    public long RateMantissa { get; set; }

    [Key(6)]
    public int RateScale { get; set; }

    [Key(7)]
    public string Source { get; set; } = "";

    [Key(8)]
    public string Provider { get; set; } = "";

    [Key(9)]
    public long EffectiveFromUnixMs { get; set; }

    [Key(10)]
    public long SnapshotId { get; set; }

    [Key(11)]
    public long RateId { get; set; }
}
