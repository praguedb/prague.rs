#nullable enable

using MessagePack;

namespace Catalog;

[MessagePackObject]
public sealed partial class MappingRequest
{
    [Key(0)]
    public int SourceId { get; set; }

    [Key(1)]
    public MappingKind Kind { get; set; }

    [Key(2)]
    public string ProviderId { get; set; } = "";

    [Key(3)]
    public string? Name { get; set; }

    [Key(4)]
    public string? GenreProviderId { get; set; }

    [Key(5)]
    public string? CountryProviderId { get; set; }

    [Key(6)]
    public string? TourProviderId { get; set; }

    [Key(8)]
    public string? CountryCode { get; set; }

    [Key(9)]
    public string? Year { get; set; }

    [Key(10)]
    public string? City { get; set; }

    [Key(11)]
    public int? Capacity { get; set; }

    [Key(12)]
    public string? HeadlinerProviderId { get; set; }

    [Key(13)]
    public string? OpenerProviderId { get; set; }

    [Key(14)]
    public string? EditionProviderId { get; set; }

    [Key(15)]
    public string? VenueProviderId { get; set; }

    [Key(16)]
    public long StartTimeUnixMs { get; set; }

    [Key(17)]
    public long EndTimeUnixMs { get; set; }
}
