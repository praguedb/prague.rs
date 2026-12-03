#nullable enable

using MessagePack;

namespace Tenant;

[MessagePackObject]
public partial struct PlatformSettingKey : global::System.IEquatable<PlatformSettingKey>
{
    [Key(0)]
    public PlatformSettingType Type { get; set; }

    [Key(1)]
    public Guid? TenantId { get; set; }

    /// <inheritdoc/>
    public bool Equals(PlatformSettingKey other) => Type == other.Type
        && TenantId == other.TenantId;

    /// <inheritdoc/>
    public override bool Equals(object? obj) => obj is PlatformSettingKey other && Equals(other);

    /// <inheritdoc/>
    public override int GetHashCode() => global::System.HashCode.Combine(Type, TenantId);

    /// <summary>Compares two <see cref="PlatformSettingKey">PlatformSettingKey</see> values by value: whether they are equal.</summary>
    public static bool operator ==(PlatformSettingKey left, PlatformSettingKey right) => left.Equals(right);

    /// <summary>Compares two <see cref="PlatformSettingKey">PlatformSettingKey</see> values by value: whether they differ.</summary>
    public static bool operator !=(PlatformSettingKey left, PlatformSettingKey right) => !left.Equals(right);
}
