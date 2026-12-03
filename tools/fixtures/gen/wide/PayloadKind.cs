#nullable enable

namespace Wide;

public enum PayloadKind
{
    None = 0,
    I8 = 1,
    I16 = 2,
    I32 = 3,
    I64 = 4,
    U8 = 5,
    U16 = 6,
    U32 = 7,
    U64 = 8,
    Color = 9,
    Time = 10,
    Day = 11,
    Text = 12,
    Inner = 13,
}
