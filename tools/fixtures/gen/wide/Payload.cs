#nullable enable

using MessagePack;
using MessagePack.Formatters;
using System.Buffers;

namespace Wide;

[MessagePackFormatter(typeof(PayloadFormatter))]
public sealed partial class Payload
{
    public PayloadKind Kind { get; set; }

    public sbyte I8 { get; set; }

    public short I16 { get; set; }

    public int I32 { get; set; }

    public long I64 { get; set; }

    public byte U8 { get; set; }

    public ushort U16 { get; set; }

    public uint U32 { get; set; }

    public ulong U64 { get; set; }

    public Color Color { get; set; }

    public DateTime Time { get; set; }

    public DateOnly Day { get; set; }

    public string? Text { get; set; }

    public Inner? Inner { get; set; }

    /// <summary>The payload of an arm this schema gives no type, as written.</summary>
    public ReadOnlyMemory<byte> Raw { get; set; }
}

public sealed class PayloadFormatter : IMessagePackFormatter<Payload?>
{
    public void Serialize(ref MessagePackWriter writer, Payload? value, MessagePackSerializerOptions options)
    {
        if (value is null)
        {
            writer.WriteNil();
            return;
        }
        writer.WriteArrayHeader(2);
        MessagePackSerializer.Serialize(ref writer, value.Kind, options);
        switch (value.Kind)
        {
            case PayloadKind.None:
                writer.WriteNil();
                break;
            case PayloadKind.I8:
                MessagePackSerializer.Serialize(ref writer, value.I8, options);
                break;
            case PayloadKind.I16:
                MessagePackSerializer.Serialize(ref writer, value.I16, options);
                break;
            case PayloadKind.I32:
                MessagePackSerializer.Serialize(ref writer, value.I32, options);
                break;
            case PayloadKind.I64:
                MessagePackSerializer.Serialize(ref writer, value.I64, options);
                break;
            case PayloadKind.U8:
                MessagePackSerializer.Serialize(ref writer, value.U8, options);
                break;
            case PayloadKind.U16:
                MessagePackSerializer.Serialize(ref writer, value.U16, options);
                break;
            case PayloadKind.U32:
                MessagePackSerializer.Serialize(ref writer, value.U32, options);
                break;
            case PayloadKind.U64:
                MessagePackSerializer.Serialize(ref writer, value.U64, options);
                break;
            case PayloadKind.Color:
                MessagePackSerializer.Serialize(ref writer, value.Color, options);
                break;
            case PayloadKind.Time:
                MessagePackSerializer.Serialize(ref writer, value.Time, options);
                break;
            case PayloadKind.Day:
                MessagePackSerializer.Serialize(ref writer, value.Day, options);
                break;
            case PayloadKind.Text:
                MessagePackSerializer.Serialize(ref writer, value.Text, options);
                break;
            case PayloadKind.Inner:
                MessagePackSerializer.Serialize(ref writer, value.Inner, options);
                break;
            default:
                if (value.Raw.IsEmpty)
                    writer.WriteNil();
                else
                    writer.WriteRaw(value.Raw.Span);
                break;
        }
    }

    public Payload? Deserialize(ref MessagePackReader reader, MessagePackSerializerOptions options)
    {
        if (reader.TryReadNil())
            return null;
        var count = reader.ReadArrayHeader();
        if (count < 2)
            throw new MessagePackSerializationException("Payload is [arm, payload]; this array has " + count + " elements.");
        var value = new Payload { Kind = MessagePackSerializer.Deserialize<PayloadKind>(ref reader, options) };
        switch (value.Kind)
        {
            case PayloadKind.None:
                reader.Skip();
                break;
            case PayloadKind.I8:
                value.I8 = MessagePackSerializer.Deserialize<sbyte>(ref reader, options);
                break;
            case PayloadKind.I16:
                value.I16 = MessagePackSerializer.Deserialize<short>(ref reader, options);
                break;
            case PayloadKind.I32:
                value.I32 = MessagePackSerializer.Deserialize<int>(ref reader, options);
                break;
            case PayloadKind.I64:
                value.I64 = MessagePackSerializer.Deserialize<long>(ref reader, options);
                break;
            case PayloadKind.U8:
                value.U8 = MessagePackSerializer.Deserialize<byte>(ref reader, options);
                break;
            case PayloadKind.U16:
                value.U16 = MessagePackSerializer.Deserialize<ushort>(ref reader, options);
                break;
            case PayloadKind.U32:
                value.U32 = MessagePackSerializer.Deserialize<uint>(ref reader, options);
                break;
            case PayloadKind.U64:
                value.U64 = MessagePackSerializer.Deserialize<ulong>(ref reader, options);
                break;
            case PayloadKind.Color:
                value.Color = MessagePackSerializer.Deserialize<Color>(ref reader, options);
                break;
            case PayloadKind.Time:
                value.Time = MessagePackSerializer.Deserialize<DateTime>(ref reader, options);
                break;
            case PayloadKind.Day:
                value.Day = MessagePackSerializer.Deserialize<DateOnly>(ref reader, options);
                break;
            case PayloadKind.Text:
                value.Text = MessagePackSerializer.Deserialize<string>(ref reader, options);
                break;
            case PayloadKind.Inner:
                value.Inner = MessagePackSerializer.Deserialize<Inner>(ref reader, options);
                break;
            default:
                value.Raw = reader.ReadRaw().ToArray();
                break;
        }
        for (var i = 2; i < count; i++)
            reader.Skip();
        return value;
    }
}
