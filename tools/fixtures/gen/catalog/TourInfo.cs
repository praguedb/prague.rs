#nullable enable

using MessagePack;
using Prague.Core;

namespace Catalog;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.tour.cache.v1")]
public sealed partial class TourInfo
{
    [Key(0)]
    [DataCacheKey]
    public Guid Id { get; set; }

    [Key(1)]
    public int GenreId { get; set; }

    [Key(2)]
    public int CountryId { get; set; }

    [Key(3)]
    public string Name { get; set; } = "";

    [Key(4)]
    public bool IsArchived { get; set; }

    [Key(5)]
    public int Version { get; set; }

    [Key(6)]
    public DateTime CreatedAt { get; set; }

    [Key(7)]
    public DateTime UpdatedAt { get; set; }
}
