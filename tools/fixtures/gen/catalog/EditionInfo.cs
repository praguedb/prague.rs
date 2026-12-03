#nullable enable

using MessagePack;
using Prague.Core;

namespace Catalog;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.edition.cache.v1")]
public sealed partial class EditionInfo
{
    [Key(0)]
    [DataCacheKey]
    public Guid Id { get; set; }

    [Key(1)]
    public Guid TourId { get; set; }

    [Key(2)]
    public string Name { get; set; } = "";

    [Key(3)]
    public string? Year { get; set; }

    [Key(4)]
    public DateOnly? StartDate { get; set; }

    [Key(5)]
    public DateOnly? EndDate { get; set; }

    [Key(6)]
    public bool IsArchived { get; set; }

    [Key(7)]
    public int Version { get; set; }

    [Key(8)]
    public DateTime CreatedAt { get; set; }

    [Key(9)]
    public DateTime UpdatedAt { get; set; }
}
