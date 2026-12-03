#nullable enable

using MessagePack;

namespace Tenant;

[MessagePackObject]
public partial struct SettingKey : global::System.IEquatable<SettingKey>
{
    [Key(0)]
    public Guid Owner { get; set; }

    [Key(1)]
    public SettingGroup Group { get; set; }

    [Key(2)]
    public SettingCode Code { get; set; }

    [Key(3)]
    public Guid? SubjectId { get; set; }

    /// <inheritdoc/>
    public bool Equals(SettingKey other) => Owner == other.Owner
        && Group == other.Group
        && Code == other.Code
        && SubjectId == other.SubjectId;

    /// <inheritdoc/>
    public override bool Equals(object? obj) => obj is SettingKey other && Equals(other);

    /// <inheritdoc/>
    public override int GetHashCode() => global::System.HashCode.Combine(Owner, Group, Code, SubjectId);

    /// <summary>Compares two <see cref="SettingKey">SettingKey</see> values by value: whether they are equal.</summary>
    public static bool operator ==(SettingKey left, SettingKey right) => left.Equals(right);

    /// <summary>Compares two <see cref="SettingKey">SettingKey</see> values by value: whether they differ.</summary>
    public static bool operator !=(SettingKey left, SettingKey right) => !left.Equals(right);
}
