#nullable enable

using MessagePack;

namespace Shop;

[MessagePackObject]
public partial struct Dimensions : global::System.IEquatable<Dimensions>
{
    [Key(0)]
    public double Width { get; set; }

    [Key(1)]
    public double Height { get; set; }

    /// <inheritdoc/>
    public bool Equals(Dimensions other) => global::System.Collections.Generic.EqualityComparer<double>.Default.Equals(Width, other.Width)
        && global::System.Collections.Generic.EqualityComparer<double>.Default.Equals(Height, other.Height);

    /// <inheritdoc/>
    public override bool Equals(object? obj) => obj is Dimensions other && Equals(other);

    /// <inheritdoc/>
    public override int GetHashCode() => global::System.HashCode.Combine(Width, Height);

    /// <summary>Compares two <see cref="Dimensions">Dimensions</see> values by value: whether they are equal.</summary>
    public static bool operator ==(Dimensions left, Dimensions right) => left.Equals(right);

    /// <summary>Compares two <see cref="Dimensions">Dimensions</see> values by value: whether they differ.</summary>
    public static bool operator !=(Dimensions left, Dimensions right) => !left.Equals(right);
}
