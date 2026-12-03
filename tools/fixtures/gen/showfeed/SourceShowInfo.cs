#nullable enable

using MessagePack;
using Prague.Core;

namespace ShowFeed;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.source.show.cache.v1")]
public sealed partial class SourceShowInfo
{
    [Key(0)]
    [DataCacheKey]
    public ShowKey Key { get; set; }

    [Key(1)]
    public long ShowId { get; set; }

    [Key(2)]
    public int GenreId { get; set; }

    [Key(3)]
    public int CountryId { get; set; }

    [Key(4)]
    public Guid TourId { get; set; }

    [Key(5)]
    public long StartTimeUnixMs { get; set; }

    [Key(6)]
    public ShowStatus Status { get; set; }

    [Key(7)]
    public long HeadlinerId { get; set; }

    [Key(8)]
    public long OpenerId { get; set; }

    [Key(9)]
    public string ProviderShowId { get; set; } = "";
}
