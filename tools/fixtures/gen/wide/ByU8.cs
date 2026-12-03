#nullable enable

using MessagePack;
using Prague.Core;

namespace Wide;

[MessagePackObject]
[DataCache]
[DataCacheTopic("wide.u8")]
public sealed partial class ByU8
{
    [Key(0)]
    [DataCacheKey]
    public byte Id { get; set; }
}
