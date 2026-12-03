#nullable enable

using MessagePack;

namespace ShowFeed;

[MessagePackObject]
public partial struct SetScore : global::System.IEquatable<SetScore>
{
    [Key(0)]
    public int Number { get; set; }

    [Key(1)]
    public int Headliner { get; set; }

    [Key(2)]
    public int Opener { get; set; }

    /// <inheritdoc/>
    public bool Equals(SetScore other) => Number == other.Number
        && Headliner == other.Headliner
        && Opener == other.Opener;

    /// <inheritdoc/>
    public override bool Equals(object? obj) => obj is SetScore other && Equals(other);

    /// <inheritdoc/>
    public override int GetHashCode() => global::System.HashCode.Combine(Number, Headliner, Opener);

    /// <summary>Compares two <see cref="SetScore">SetScore</see> values by value: whether they are equal.</summary>
    public static bool operator ==(SetScore left, SetScore right) => left.Equals(right);

    /// <summary>Compares two <see cref="SetScore">SetScore</see> values by value: whether they differ.</summary>
    public static bool operator !=(SetScore left, SetScore right) => !left.Equals(right);
}
