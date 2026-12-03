#nullable enable

using MessagePack;

namespace ShowFeed;

[MessagePackObject]
public partial struct ShowKey : global::System.IEquatable<ShowKey>
{
    [Key(0)]
    public int Source { get; set; }

    [Key(1)]
    public long ShowId { get; set; }

    /// <inheritdoc/>
    public bool Equals(ShowKey other) => Source == other.Source
        && ShowId == other.ShowId;

    /// <inheritdoc/>
    public override bool Equals(object? obj) => obj is ShowKey other && Equals(other);

    /// <inheritdoc/>
    public override int GetHashCode() => global::System.HashCode.Combine(Source, ShowId);

    /// <summary>Compares two <see cref="ShowKey">ShowKey</see> values by value: whether they are equal.</summary>
    public static bool operator ==(ShowKey left, ShowKey right) => left.Equals(right);

    /// <summary>Compares two <see cref="ShowKey">ShowKey</see> values by value: whether they differ.</summary>
    public static bool operator !=(ShowKey left, ShowKey right) => !left.Equals(right);
}
