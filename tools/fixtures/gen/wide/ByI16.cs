#nullable enable

using MessagePack;
using Prague.Core;

namespace Wide;

[MessagePackObject]
[DataCache]
[DataCacheTopic("wide.i16")]
public sealed partial class ByI16
{
    [Key(0)]
    [DataCacheKey]
    public short Id { get; set; }
}
