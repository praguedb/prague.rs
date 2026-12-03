#nullable enable

using MessagePack;
using Prague.Core;

namespace Wide;

[MessagePackObject]
[DataCache]
[DataCacheTopic("wide.day")]
public sealed partial class ByDay
{
    [Key(0)]
    [DataCacheKey]
    public DateOnly Id { get; set; }
}
