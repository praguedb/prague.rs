#nullable enable

using MessagePack;
using Prague.Core;

namespace Tenant;

[MessagePackObject]
[DataCache]
[DataCacheTopic("platform.setting-values.cache.v1")]
public sealed partial class Setting
{
    /// <summary>The Kafka header <see cref="SchemaVersion">SchemaVersion</see> is read from.</summary>
    public const string SchemaVersionHeader = "schema-version";

    /// <summary>The Kafka header <see cref="SettingGroup">SettingGroup</see> is read from.</summary>
    public const string SettingGroupHeader = "setting-group";

    /// <summary>The Kafka header <see cref="SettingCode">SettingCode</see> is read from.</summary>
    public const string SettingCodeHeader = "setting-code";

    /// <summary>The Kafka header <see cref="EntityTypeNumber">EntityTypeNumber</see> is read from.</summary>
    public const string EntityTypeNumberHeader = "entity-type";

    /// <summary>The Kafka header <see cref="OperatorId">OperatorId</see> is read from.</summary>
    public const string OperatorIdHeader = "operator-id";

    /// <summary>The Kafka header <see cref="BrandId">BrandId</see> is read from.</summary>
    public const string BrandIdHeader = "brand-id";

    /// <summary>The Kafka header <see cref="SiteId">SiteId</see> is read from.</summary>
    public const string SiteIdHeader = "site-id";

    [Key(0)]
    [DataCacheKey]
    public SettingKey Key { get; set; }

    [Key(1)]
    public SettingValue Value { get; set; } = new();

    [Key(2)]
    public SettingLock LockState { get; set; }

    [Key(3)]
    public int Version { get; set; }

    [Key(4)]
    public long CreatedAtUnixMs { get; set; }

    [Key(5)]
    public long UpdatedAtUnixMs { get; set; }

    [Key(6)]
    public SettingEntityType EntityType { get; set; }

    [Key(7)]
    public SettingOwnerType OwnerType { get; set; }

    [IgnoreMember]
    [DataCacheHeader("schema-version")]
    public int SchemaVersion { get; set; }

    [IgnoreMember]
    [DataCacheHeader("setting-group")]
    public int SettingGroup { get; set; }

    [IgnoreMember]
    [DataCacheHeader("setting-code")]
    public int SettingCode { get; set; }

    [IgnoreMember]
    [DataCacheHeader("entity-type")]
    public int EntityTypeNumber { get; set; }

    [IgnoreMember]
    [DataCacheHeader("operator-id")]
    public Guid? OperatorId { get; set; }

    [IgnoreMember]
    [DataCacheHeader("brand-id")]
    public Guid? BrandId { get; set; }

    [IgnoreMember]
    [DataCacheHeader("site-id")]
    public Guid? SiteId { get; set; }
}
