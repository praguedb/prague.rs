#nullable enable

using MessagePack;
using Prague.Core;

namespace ShowFeed;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.source.ticket-type.cache.v1")]
public sealed partial class SourceTicketTypeInfo
{
    [Key(0)]
    [DataCacheKey]
    public TicketTypeKey Key { get; set; }

    [Key(1)]
    public long ShowId { get; set; }

    [Key(2)]
    public SaleStage Stage { get; set; }

    [Key(3)]
    public List<TierLine> Lines { get; set; } = [];
}
