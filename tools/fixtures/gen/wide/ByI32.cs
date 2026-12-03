#nullable enable

using MessagePack;
using Prague.Core;

namespace Wide;

[MessagePackObject]
[DataCache]
[DataCacheTopic("wide.i32")]
public sealed partial class ByI32
{
    [Key(0)]
    [DataCacheKey]
    public int Id { get; set; }
}
