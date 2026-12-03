#nullable enable

using MessagePack;
using Prague.Core;

namespace Wide;

[MessagePackObject]
[DataCache]
[DataCacheTopic("wide.color")]
public sealed partial class ByColor
{
    [Key(0)]
    [DataCacheKey]
    public Color Id { get; set; }
}
