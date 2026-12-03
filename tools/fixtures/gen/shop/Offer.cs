#nullable enable

using MessagePack;
using Prague.Core;

namespace Shop;

[MessagePackObject]
[DataCache]
public sealed partial class Offer
{
    [Key(0)]
    [DataCacheKey]
    public (long ProductId, long OfferId) Key => (ProductId, OfferId);

    [Key(1)]
    public long ProductId { get; set; }

    [Key(2)]
    public long Id { get; set; }

    [IgnoreMember]
    public long OfferId
    {
        get => Id;
        set => Id = value;
    }

    [Key(3)]
    public Price Price { get; set; } = new();

    [Key(4)]
    public long UpdatedAt { get; set; }

    [Key(5)]
    [DataCacheFromTimestamp]
    public long StampedAt { get; set; }
}
