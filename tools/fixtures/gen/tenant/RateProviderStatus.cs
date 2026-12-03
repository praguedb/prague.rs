#nullable enable

using MessagePack;
using Prague.Core;

namespace Tenant;

[MessagePackObject]
[DataCache]
[DataCacheTopic("finance.rate-provider.cache.v1")]
public sealed partial class RateProviderStatus
{
    [Key(0)]
    [DataCacheKey]
    public string Provider { get; set; } = "";

    [Key(1)]
    public long SnapshotId { get; set; }

    [Key(2)]
    public long VendorTimestampUnixMs { get; set; }

    [Key(3)]
    public long NextUpdateUnixMs { get; set; }

    [Key(4)]
    public long LastCheckedUnixMs { get; set; }
}
