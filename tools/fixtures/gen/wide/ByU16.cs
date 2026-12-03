#nullable enable

using MessagePack;
using Prague.Core;

namespace Wide;

[MessagePackObject]
[DataCache]
[DataCacheTopic("wide.u16")]
public sealed partial class ByU16
{
    [Key(0)]
    [DataCacheKey]
    public ushort Id { get; set; }
}
