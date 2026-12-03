#nullable enable

using MessagePack;
using MessagePack.Formatters;
using System.Buffers;

namespace Tenant;

[MessagePackFormatter(typeof(SettingValueFormatter))]
public sealed partial class SettingValue
{
    public SettingKind Kind { get; set; }

    public bool Bool { get; set; }

    public long Int { get; set; }

    public double Real { get; set; }

    public byte[]? Guid { get; set; }

    public string? String { get; set; }

    public byte[]? Bytes { get; set; }

    public string? Json { get; set; }

    public ReadOnlyMemory<byte> Object { get; set; }

    /// <summary>The payload of an arm this schema gives no type, as written.</summary>
    public ReadOnlyMemory<byte> Raw { get; set; }
}

public sealed class SettingValueFormatter : IMessagePackFormatter<SettingValue?>
{
    public void Serialize(ref MessagePackWriter writer, SettingValue? value, MessagePackSerializerOptions options)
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
            case SettingKind.Nil:
                writer.WriteNil();
                break;
            case SettingKind.Bool:
                MessagePackSerializer.Serialize(ref writer, value.Bool, options);
                break;
            case SettingKind.Int:
                MessagePackSerializer.Serialize(ref writer, value.Int, options);
                break;
            case SettingKind.Real:
                MessagePackSerializer.Serialize(ref writer, value.Real, options);
                break;
            case SettingKind.Guid:
                MessagePackSerializer.Serialize(ref writer, value.Guid, options);
                break;
            case SettingKind.String:
                MessagePackSerializer.Serialize(ref writer, value.String, options);
                break;
            case SettingKind.Bytes:
                MessagePackSerializer.Serialize(ref writer, value.Bytes, options);
                break;
            case SettingKind.Json:
                MessagePackSerializer.Serialize(ref writer, value.Json, options);
                break;
            case SettingKind.Object:
                writer.WriteRaw(value.Object.Span);
                break;
            default:
                if (value.Raw.IsEmpty)
                    writer.WriteNil();
                else
                    writer.WriteRaw(value.Raw.Span);
                break;
        }
    }

    public SettingValue? Deserialize(ref MessagePackReader reader, MessagePackSerializerOptions options)
    {
        if (reader.TryReadNil())
            return null;
        var count = reader.ReadArrayHeader();
        if (count < 2)
            throw new MessagePackSerializationException("SettingValue is [arm, payload]; this array has " + count + " elements.");
        var value = new SettingValue { Kind = MessagePackSerializer.Deserialize<SettingKind>(ref reader, options) };
        switch (value.Kind)
        {
            case SettingKind.Nil:
                reader.Skip();
                break;
            case SettingKind.Bool:
                value.Bool = MessagePackSerializer.Deserialize<bool>(ref reader, options);
                break;
            case SettingKind.Int:
                value.Int = MessagePackSerializer.Deserialize<long>(ref reader, options);
                break;
            case SettingKind.Real:
                value.Real = MessagePackSerializer.Deserialize<double>(ref reader, options);
                break;
            case SettingKind.Guid:
                value.Guid = MessagePackSerializer.Deserialize<byte[]>(ref reader, options);
                break;
            case SettingKind.String:
                value.String = MessagePackSerializer.Deserialize<string>(ref reader, options);
                break;
            case SettingKind.Bytes:
                value.Bytes = MessagePackSerializer.Deserialize<byte[]>(ref reader, options);
                break;
            case SettingKind.Json:
                value.Json = MessagePackSerializer.Deserialize<string>(ref reader, options);
                break;
            case SettingKind.Object:
                value.Object = reader.ReadRaw().ToArray();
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
