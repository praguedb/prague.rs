#nullable enable

using MessagePack;
using Prague.Core;

namespace Wide;

[MessagePackObject]
[DataCache]
[DataCacheTopic("wide.uuid")]
public sealed partial class ByUuid
{
    [Key(0)]
    [DataCacheKey]
    public Guid Id { get; set; }
}
