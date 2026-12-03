#nullable enable

using MessagePack;
using Prague.Core;

namespace Wide;

[MessagePackObject]
[DataCache]
[DataCacheTopic("wide.every")]
public sealed partial class Every
{
    [Key(0)]
    [DataCacheKey]
    public (long I64, int I32, short I16, sbyte I8, ulong U64, uint U32, ushort U16, byte U8, Color Color, string Name, Guid Id) Key => (I64, I32, I16, I8, U64, U32, U16, U8, Color, Name, Id);

    [Key(1)]
    public sbyte I8 { get; set; }

    [Key(2)]
    public short I16 { get; set; }

    [Key(3)]
    public int I32 { get; set; }

    [Key(4)]
    public long I64 { get; set; }

    [Key(5)]
    public byte U8 { get; set; }

    [Key(6)]
    public ushort U16 { get; set; }

    [Key(7)]
    public uint U32 { get; set; }

    [Key(8)]
    public ulong U64 { get; set; }

    [Key(9)]
    public sbyte? NI8 { get; set; }

    [Key(10)]
    public short? NI16 { get; set; }

    [Key(11)]
    public int? NI32 { get; set; }

    [Key(12)]
    public long? NI64 { get; set; }

    [Key(13)]
    public byte? NU8 { get; set; }

    [Key(14)]
    public ushort? NU16 { get; set; }

    [Key(15)]
    public uint? NU32 { get; set; }

    [Key(16)]
    public ulong? NU64 { get; set; }

    [Key(17)]
    public List<int> LI32 { get; set; } = [];

    [Key(18)]
    public List<long> LI64 { get; set; } = [];

    [Key(19)]
    public List<ushort> LU16 { get; set; } = [];

    [Key(20)]
    public List<int?> LnI32 { get; set; } = [];

    [Key(21)]
    public Color Color { get; set; }

    [Key(22)]
    public Color? NColor { get; set; }

    [Key(23)]
    public List<Color> LColor { get; set; } = [];

    [Key(24)]
    public Big Big { get; set; }

    [Key(25)]
    public Big? NBig { get; set; }

    [Key(26)]
    public DateTime At { get; set; }

    [Key(27)]
    public DateTime? NAt { get; set; }

    [Key(28)]
    public List<DateTime> LAt { get; set; } = [];

    [Key(29)]
    public DateOnly Day { get; set; }

    [Key(30)]
    public DateOnly? NDay { get; set; }

    [Key(31)]
    public Guid Id { get; set; }

    [Key(32)]
    public Guid? NId { get; set; }

    [Key(33)]
    [MessagePackFormatter(typeof(global::MessagePack.Formatters.NativeGuidFormatter))]
    public Guid BinId { get; set; }

    [Key(34)]
    public decimal Price { get; set; }

    [Key(35)]
    public decimal? NPrice { get; set; }

    [Key(36)]
    public bool Flag { get; set; }

    [Key(37)]
    public bool? NFlag { get; set; }

    [Key(38)]
    public double Ratio { get; set; }

    [Key(39)]
    public double? NRatio { get; set; }

    [Key(40)]
    public string Name { get; set; } = "";

    [Key(41)]
    public string? NName { get; set; }

    [Key(42)]
    public byte[] Blob { get; set; } = [];

    [Key(43)]
    public Inner Inner { get; set; } = new();

    [Key(44)]
    public Inner? NInner { get; set; }

    [Key(45)]
    public List<Inner> LInner { get; set; } = [];

    [Key(46)]
    public Payload Payload { get; set; } = new();

    [Key(47)]
    public List<Payload> LPayload { get; set; } = [];
}
