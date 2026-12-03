#nullable enable

using MessagePack;
using Prague.Core;

namespace Catalog;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.act.cache.v1")]
public sealed partial class ActInfo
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
    public string? Abbreviation { get; set; }

    [Key(5)]
    public int? CountryId { get; set; }

    [Key(6)]
    public Gender Gender { get; set; }

    [Key(7)]
    public string? AgeGroup { get; set; }

    [Key(8)]
    public ActType ActType { get; set; }

    [Key(9)]
    public bool IsVirtual { get; set; }

    [Key(10)]
    public bool IsArchived { get; set; }

    [Key(11)]
    public int Version { get; set; }

    [Key(12)]
    public DateTime CreatedAt { get; set; }

    [Key(13)]
    public DateTime UpdatedAt { get; set; }
}
