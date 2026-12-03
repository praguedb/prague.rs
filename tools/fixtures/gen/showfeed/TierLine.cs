#nullable enable

using MessagePack;

namespace ShowFeed;

[MessagePackObject]
public sealed partial class TierLine
{
    [Key(0)]
    public int Slot { get; set; }

    [Key(2)]
    public SaleStatus Status { get; set; }

    [Key(3)]
    public List<Quote> Quotes { get; set; } = [];

    [Key(4)]
    public bool Favourite { get; set; }

    [Key(5)]
    public LineSettlement Settlement { get; set; }

    [Key(6)]
    public SettlementCertainty Certainty { get; set; }
}
