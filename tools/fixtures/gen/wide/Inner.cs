#nullable enable

using MessagePack;

namespace Wide;

[MessagePackObject]
public sealed partial class Inner
{
    [Key(0)]
    public int A { get; set; }

    [Key(1)]
    public int? B { get; set; }

    [Key(2)]
    public long? C { get; set; }
}
