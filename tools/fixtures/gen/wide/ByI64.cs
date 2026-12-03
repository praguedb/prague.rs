#nullable enable

using MessagePack;
using Prague.Core;

namespace Wide;

[MessagePackObject]
[DataCache]
[DataCacheTopic("wide.i64")]
public sealed partial class ByI64
{
    [Key(0)]
    [DataCacheKey]
    public long Id { get; set; }
}
