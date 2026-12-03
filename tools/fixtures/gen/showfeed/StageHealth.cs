#nullable enable

using MessagePack;

namespace ShowFeed;

[MessagePackObject]
public partial struct StageHealth : global::System.IEquatable<StageHealth>
{
    [Key(0)]
    public SaleStage Stage { get; set; }

    [Key(1)]
    public SourceState State { get; set; }

    [Key(2)]
    public long SinceUnixMs { get; set; }

    /// <inheritdoc/>
    public bool Equals(StageHealth other) => Stage == other.Stage
        && State == other.State
        && SinceUnixMs == other.SinceUnixMs;

    /// <inheritdoc/>
    public override bool Equals(object? obj) => obj is StageHealth other && Equals(other);

    /// <inheritdoc/>
    public override int GetHashCode() => global::System.HashCode.Combine(Stage, State, SinceUnixMs);

    /// <summary>Compares two <see cref="StageHealth">StageHealth</see> values by value: whether they are equal.</summary>
    public static bool operator ==(StageHealth left, StageHealth right) => left.Equals(right);

    /// <summary>Compares two <see cref="StageHealth">StageHealth</see> values by value: whether they differ.</summary>
    public static bool operator !=(StageHealth left, StageHealth right) => !left.Equals(right);
}
