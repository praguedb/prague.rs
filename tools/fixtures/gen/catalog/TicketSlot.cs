#nullable enable

using MessagePack;

namespace Catalog;

[MessagePackObject]
public sealed partial class TicketSlot
{
    [Key(0)]
    public SlotRole Role { get; set; }

    [Key(1)]
    public string? Name { get; set; }
}
