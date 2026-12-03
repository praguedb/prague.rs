#nullable enable

using MessagePack;
using Prague.Core;

namespace Catalog;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.show.cache.v1")]
public sealed partial class ShowInfo
{
    [Key(0)]
    [DataCacheKey]
    public long Id { get; set; }

    [Key(1)]
    public int GenreId { get; set; }

    [Key(2)]
    public int CountryId { get; set; }

    [Key(3)]
    public Guid TourId { get; set; }

    [Key(4)]
    public Guid? EditionId { get; set; }

    [Key(5)]
    public long? VenueId { get; set; }

    [Key(6)]
    public long HeadlinerId { get; set; }

    [Key(7)]
    public long OpenerId { get; set; }

    [Key(10)]
    public bool IsArchived { get; set; }

    [Key(11)]
    public int Version { get; set; }

    [Key(8)]
    public DateTime? ScheduledStart { get; set; }

    [Key(9)]
    public DateTime? ScheduledEnd { get; set; }

    [Key(12)]
    public DateTime CreatedAt { get; set; }

    [Key(13)]
    public DateTime UpdatedAt { get; set; }
}
