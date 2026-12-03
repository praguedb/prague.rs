#nullable enable

using MessagePack;
using Prague.Core;

namespace Catalog;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.tier-family.cache.v1")]
public sealed partial class TierFamilyInfo
{
    [Key(0)]
    [DataCacheKey]
    public int Id { get; set; }

    [Key(1)]
    public string Slug { get; set; } = "";

    [Key(2)]
    public string Name { get; set; } = "";

    [Key(3)]
    public string Description { get; set; } = "";

    [Key(4)]
    public bool IsArchived { get; set; }

    [Key(5)]
    public int Version { get; set; }

    [Key(6)]
    public DateTime CreatedAt { get; set; }

    [Key(7)]
    public DateTime UpdatedAt { get; set; }
}
