#nullable enable

using MessagePack;
using Prague.Core;

namespace Catalog;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.genre.cache.v1")]
public sealed partial class GenreInfo
{
    [Key(0)]
    [DataCacheKey]
    public int Id { get; set; }

    [Key(1)]
    public string Slug { get; set; } = "";

    [Key(2)]
    public string Name { get; set; } = "";

    [Key(3)]
    public bool IsArchived { get; set; }

    [Key(4)]
    public int Version { get; set; }

    [Key(5)]
    public DateTime CreatedAt { get; set; }

    [Key(6)]
    public DateTime UpdatedAt { get; set; }
}
