#nullable enable

using MessagePack;

namespace Catalog;

[MessagePackObject]
public partial struct SetKey : global::System.IEquatable<SetKey>
{
    [Key(0)]
    public int GenreId { get; set; }

    [Key(1)]
    public int Id { get; set; }

    /// <inheritdoc/>
    public bool Equals(SetKey other) => GenreId == other.GenreId
        && Id == other.Id;

    /// <inheritdoc/>
    public override bool Equals(object? obj) => obj is SetKey other && Equals(other);

    /// <inheritdoc/>
    public override int GetHashCode() => global::System.HashCode.Combine(GenreId, Id);

    /// <summary>Compares two <see cref="SetKey">SetKey</see> values by value: whether they are equal.</summary>
    public static bool operator ==(SetKey left, SetKey right) => left.Equals(right);

    /// <summary>Compares two <see cref="SetKey">SetKey</see> values by value: whether they differ.</summary>
    public static bool operator !=(SetKey left, SetKey right) => !left.Equals(right);
}
