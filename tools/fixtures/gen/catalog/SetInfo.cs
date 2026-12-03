#nullable enable

using MessagePack;
using Prague.Core;

namespace Catalog;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.set.cache.v1")]
public sealed partial class SetInfo
{
    [Key(0)]
    [DataCacheKey]
    public SetKey Key { get; set; }

    [Key(1)]
    public string Slug { get; set; } = "";

    [Key(2)]
    public string Name { get; set; } = "";

    [Key(3)]
    public string ShortName { get; set; } = "";

    [Key(4)]
    public SetKind Kind { get; set; }

    [Key(5)]
    public bool IsOnStage { get; set; }

    [Key(6)]
    public int Position { get; set; }

    [Key(7)]
    public bool IsArchived { get; set; }

    [Key(8)]
    public int Version { get; set; }

    [Key(9)]
    public DateTime CreatedAt { get; set; }

    [Key(10)]
    public DateTime UpdatedAt { get; set; }
}
