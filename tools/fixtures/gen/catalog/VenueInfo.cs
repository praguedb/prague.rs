#nullable enable

using MessagePack;
using Prague.Core;

namespace Catalog;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.venue.cache.v1")]
public sealed partial class VenueInfo
{
    [Key(0)]
    [DataCacheKey]
    public long Id { get; set; }

    [Key(1)]
    public string Name { get; set; } = "";

    [Key(2)]
    public string? City { get; set; }

    [Key(3)]
    public int? CountryId { get; set; }

    [Key(4)]
    public int? Capacity { get; set; }

    [Key(5)]
    public bool IsArchived { get; set; }

    [Key(6)]
    public int Version { get; set; }

    [Key(7)]
    public DateTime CreatedAt { get; set; }

    [Key(8)]
    public DateTime UpdatedAt { get; set; }
}
