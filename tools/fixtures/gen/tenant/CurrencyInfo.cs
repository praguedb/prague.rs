#nullable enable

using MessagePack;
using Prague.Core;

namespace Tenant;

[MessagePackObject]
[DataCache]
[DataCacheTopic("finance.currency.cache.v1")]
public sealed partial class CurrencyInfo
{
    [Key(0)]
    [DataCacheKey]
    public int Number { get; set; }

    [Key(1)]
    public string Code { get; set; } = "";

    [Key(2)]
    public string Name { get; set; } = "";

    [Key(3)]
    public string Kind { get; set; } = "";

    [Key(4)]
    public int MinorUnit { get; set; }

    [Key(5)]
    public int StorageExponent { get; set; }

    [Key(6)]
    public bool IsEnabled { get; set; }

    [Key(7)]
    public bool IsPivot { get; set; }

    [Key(8)]
    public string Provider { get; set; } = "";
}
