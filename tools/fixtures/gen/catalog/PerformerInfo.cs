#nullable enable

using MessagePack;
using Prague.Core;

namespace Catalog;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.performer.cache.v1")]
public sealed partial class PerformerInfo
{
    [Key(0)]
    [DataCacheKey]
    public long Id { get; set; }

    [Key(1)]
    public int GenreId { get; set; }

    [Key(2)]
    public string Name { get; set; } = "";

    [Key(3)]
    public string? ShortName { get; set; }

    [Key(4)]
    public int? CountryId { get; set; }

    [Key(5)]
    public Gender Gender { get; set; }

    [Key(6)]
    public DateOnly? DateOfBirth { get; set; }

    [Key(7)]
    public string? Role { get; set; }

    [Key(8)]
    public bool IsArchived { get; set; }

    [Key(9)]
    public int Version { get; set; }

    [Key(10)]
    public DateTime CreatedAt { get; set; }

    [Key(11)]
    public DateTime UpdatedAt { get; set; }
}
