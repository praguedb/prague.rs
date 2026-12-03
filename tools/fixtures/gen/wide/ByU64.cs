#nullable enable

using MessagePack;
using Prague.Core;

namespace Wide;

[MessagePackObject]
[DataCache]
[DataCacheTopic("wide.u64")]
public sealed partial class ByU64
{
    [Key(0)]
    [DataCacheKey]
    public ulong Id { get; set; }
}
