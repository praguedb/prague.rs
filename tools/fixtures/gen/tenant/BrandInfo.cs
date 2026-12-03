#nullable enable

using MessagePack;
using Prague.Core;

namespace Tenant;

[MessagePackObject]
[DataCache]
[DataCacheTopic("platform.brand.cache.v1")]
public sealed partial class BrandInfo
{
    /// <summary>The Kafka header <see cref="SchemaVersion">SchemaVersion</see> is read from.</summary>
    public const string SchemaVersionHeader = "schema-version";

    [Key(0)]
    [DataCacheKey]
    public Guid Id { get; set; }

    [IgnoreMember]
    [DataCacheHeader("schema-version")]
    public int SchemaVersion { get; set; }

    [Key(1)]
    public Guid OperatorId { get; set; }

    [Key(2)]
    public string Slug { get; set; } = "";

    [Key(3)]
    public string Name { get; set; } = "";

    [Key(4)]
    public BrandStatus Status { get; set; }

    [Key(5)]
    public long CreatedAtUnixMs { get; set; }

    [Key(6)]
    public long UpdatedAtUnixMs { get; set; }
}
