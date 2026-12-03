#nullable enable

using MessagePack;
using Prague.Core;

namespace Wide;

[MessagePackObject]
[DataCache]
[DataCacheTopic("wide.i8")]
public sealed partial class ByI8
{
    [Key(0)]
    [DataCacheKey]
    public sbyte Id { get; set; }
}
