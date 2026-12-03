#nullable enable

using MessagePack;
using Prague.Core;

namespace Shop;

[MessagePackObject]
[DataCache]
public sealed partial class SlimProduct
{
    [Key(0)]
    [DataCacheKey]
    public long Id { get; set; }

    [Key(1)]
    public string Name { get; set; } = "";

    [Key(6)]
    public Status Status { get; set; }
}
