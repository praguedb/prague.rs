#nullable enable

using MessagePack;
using Prague.Core;

namespace Catalog;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.country.cache.v1")]
public sealed partial class CountryInfo
{
    [Key(0)]
    [DataCacheKey]
    public int Id { get; set; }

    [Key(1)]
    public string Name { get; set; } = "";

    [Key(2)]
    public bool IsArchived { get; set; }

    [Key(3)]
    public int Version { get; set; }

    [Key(6)]
    public string? CountryCode { get; set; }

    [Key(4)]
    public DateTime CreatedAt { get; set; }

    [Key(5)]
    public DateTime UpdatedAt { get; set; }
}
