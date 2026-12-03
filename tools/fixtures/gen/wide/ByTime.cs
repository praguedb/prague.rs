#nullable enable

using MessagePack;
using Prague.Core;

namespace Wide;

[MessagePackObject]
[DataCache]
[DataCacheTopic("wide.time")]
public sealed partial class ByTime
{
    [Key(0)]
    [DataCacheKey]
    public DateTime Id { get; set; }
}
