#nullable enable

using MessagePack;
using Prague.Core;

namespace Shop;

[MessagePackObject]
[DataCache]
public sealed partial class Product
{
    /// <summary>The Kafka header <see cref="Region">Region</see> is read from.</summary>
    public const string RegionHeader = "x-region";

    /// <summary>The Kafka header <see cref="Tier">Tier</see> is read from.</summary>
    public const string TierHeader = "Tier";

    [Key(0)]
    [DataCacheKey]
    public long Id { get; set; }

    [Key(1)]
    public string Name { get; set; } = "";

    [Key(2)]
    public string? Brand { get; set; }

    [Key(6)]
    public Status Status { get; set; }

    [Key(7)]
    public Status? Override { get; set; }

    [Key(8)]
    public long Released { get; set; }

    [Key(9)]
    public int? Stock { get; set; }

    [Key(10)]
    public decimal? Discount { get; set; }

    [Key(11)]
    public Dimensions? Size { get; set; }

    [Key(12)]
    public List<Price> Prices { get; set; } = [];

    [Key(13)]
    public List<string> Tags { get; set; } = [];

    [Key(14)]
    public bool Published { get; set; }

    [Key(17)]
    [DataCacheHeader("x-region")]
    public string Region { get; set; } = "";

    [Key(20)]
    [DataCacheHeader]
    public int Tier { get; set; }
}
