#nullable enable

using MessagePack;
using Prague.Core;

namespace Catalog;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.show-mapping.cache.v1")]
public sealed partial class ShowMappingInfo
{
    [Key(0)]
    [DataCacheKey]
    public MappingKey Key { get; set; }

    [Key(1)]
    public long ShowId { get; set; }

    [Key(2)]
    public int Version { get; set; }

    [Key(5)]
    public string? ProviderName { get; set; }

    [Key(6)]
    public MappingMethod Method { get; set; }

    [Key(7)]
    public double? Score { get; set; }

    [Key(3)]
    public DateTime CreatedAt { get; set; }

    [Key(4)]
    public DateTime UpdatedAt { get; set; }
}
