#nullable enable

using MessagePack;
using Prague.Core;

namespace Tenant;

[MessagePackObject]
[DataCache]
[DataCacheTopic("platform.settings.cache.v1")]
public sealed partial class PlatformSetting
{
    /// <summary>The Kafka header <see cref="SchemaVersion">SchemaVersion</see> is read from.</summary>
    public const string SchemaVersionHeader = "schema-version";

    /// <summary>The Kafka header <see cref="SettingType">SettingType</see> is read from.</summary>
    public const string SettingTypeHeader = "setting-type";

    /// <summary>The Kafka header <see cref="TenantId">TenantId</see> is read from.</summary>
    public const string TenantIdHeader = "tenant-id";

    [Key(0)]
    [DataCacheKey]
    public PlatformSettingKey Key { get; set; }

    [IgnoreMember]
    [DataCacheHeader("schema-version")]
    public int SchemaVersion { get; set; }

    [IgnoreMember]
    [DataCacheHeader("setting-type")]
    public int SettingType { get; set; }

    [IgnoreMember]
    [DataCacheHeader("tenant-id")]
    public Guid TenantId { get; set; }

    [Key(1)]
    public int Version { get; set; }

    [Key(2)]
    public long UpdatedAtUnixMs { get; set; }

    [Key(3)]
    public PasswordPolicySetting? PasswordPolicy { get; set; }
}
