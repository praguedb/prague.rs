#nullable enable

using MessagePack;

namespace Catalog;

[MessagePackObject]
public sealed partial class AttributeField
{
    [Key(0)]
    public string Name { get; set; } = "";

    [Key(1)]
    public AttributeKind Kind { get; set; }
}
