#nullable enable

using MessagePack;
using Prague.Core;

namespace Catalog;

[MessagePackObject]
[DataCache]
[DataCacheTopic("show.ticket-type.cache.v1")]
public sealed partial class TicketTypeInfo
{
    [Key(0)]
    [DataCacheKey]
    public long Id { get; set; }

    [Key(1)]
    public int GenreId { get; set; }

    [Key(2)]
    public string Slug { get; set; } = "";

    [Key(3)]
    public int Revision { get; set; }

    [Key(4)]
    public string Name { get; set; } = "";

    [Key(5)]
    public int FamilyId { get; set; }

    [Key(6)]
    public SaleWindow Offered { get; set; }

    [Key(7)]
    public List<TicketSlot> Slots { get; set; } = [];

    [Key(8)]
    public List<AttributeField> LineAttributes { get; set; } = [];

    [Key(10)]
    public bool IsArchived { get; set; }

    [Key(11)]
    public int Version { get; set; }

    [Key(14)]
    public int? SetId { get; set; }

    [Key(15)]
    public List<AttributeField> TicketAttributes { get; set; } = [];

    [Key(9)]
    public DateTime PublishedAt { get; set; }

    [Key(12)]
    public DateTime CreatedAt { get; set; }

    [Key(13)]
    public DateTime UpdatedAt { get; set; }
}
