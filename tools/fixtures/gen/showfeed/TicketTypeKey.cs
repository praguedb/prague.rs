#nullable enable

using MessagePack;

namespace ShowFeed;

[MessagePackObject]
public partial struct TicketTypeKey : global::System.IEquatable<TicketTypeKey>
{
    [Key(0)]
    public int Source { get; set; }

    [Key(1)]
    public long ShowId { get; set; }

    [Key(2)]
    public int TicketTypeId { get; set; }

    /// <inheritdoc/>
    public bool Equals(TicketTypeKey other) => Source == other.Source
        && ShowId == other.ShowId
        && TicketTypeId == other.TicketTypeId;

    /// <inheritdoc/>
    public override bool Equals(object? obj) => obj is TicketTypeKey other && Equals(other);

    /// <inheritdoc/>
    public override int GetHashCode() => global::System.HashCode.Combine(Source, ShowId, TicketTypeId);

    /// <summary>Compares two <see cref="TicketTypeKey">TicketTypeKey</see> values by value: whether they are equal.</summary>
    public static bool operator ==(TicketTypeKey left, TicketTypeKey right) => left.Equals(right);

    /// <summary>Compares two <see cref="TicketTypeKey">TicketTypeKey</see> values by value: whether they differ.</summary>
    public static bool operator !=(TicketTypeKey left, TicketTypeKey right) => !left.Equals(right);
}
