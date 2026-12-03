#nullable enable

using MessagePack;

namespace Shop;

[MessagePackObject]
public sealed partial class Price
{
    [Key(0)]
    public string Currency { get; set; } = "";

    [Key(1)]
    public decimal Amount { get; set; }
}
