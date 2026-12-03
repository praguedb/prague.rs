#nullable enable

using MessagePack;

namespace Catalog;

[MessagePackObject]
public partial struct MappingKey : global::System.IEquatable<MappingKey>
{
    [Key(0)]
    public int SourceId { get; set; }

    [Key(1)]
    public string ProviderId { get; set; }

    /// <inheritdoc/>
    public bool Equals(MappingKey other) => SourceId == other.SourceId
        && ProviderId == other.ProviderId;

    /// <inheritdoc/>
    public override bool Equals(object? obj) => obj is MappingKey other && Equals(other);

    /// <inheritdoc/>
    public override int GetHashCode() => global::System.HashCode.Combine(SourceId, ProviderId);

    /// <summary>Compares two <see cref="MappingKey">MappingKey</see> values by value: whether they are equal.</summary>
    public static bool operator ==(MappingKey left, MappingKey right) => left.Equals(right);

    /// <summary>Compares two <see cref="MappingKey">MappingKey</see> values by value: whether they differ.</summary>
    public static bool operator !=(MappingKey left, MappingKey right) => !left.Equals(right);
}
