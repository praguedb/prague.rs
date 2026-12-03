#nullable enable

using MessagePack;
using Prague.Core;

namespace Wide;

[MessagePackObject]
[DataCache]
[DataCacheTopic("wide.name")]
public sealed partial class ByName
{
    [Key(0)]
    [DataCacheKey]
    public string Id { get; set; } = "";
}
