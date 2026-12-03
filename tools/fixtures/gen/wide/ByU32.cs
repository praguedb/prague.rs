#nullable enable

using MessagePack;
using Prague.Core;

namespace Wide;

[MessagePackObject]
[DataCache]
[DataCacheTopic("wide.u32")]
public sealed partial class ByU32
{
    [Key(0)]
    [DataCacheKey]
    public uint Id { get; set; }
}
