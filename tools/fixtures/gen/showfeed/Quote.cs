#nullable enable

using MessagePack;

namespace ShowFeed;

[MessagePackObject]
public sealed partial class Quote
{
    [Key(0)]
    public double Price { get; set; }

    [Key(1)]
    public QuoteStatus Status { get; set; }
}
