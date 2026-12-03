#nullable enable

using MessagePack;

namespace Tenant;

[MessagePackObject]
public sealed partial class PasswordPolicySetting
{
    [Key(0)]
    public int MinLength { get; set; }

    [Key(1)]
    public bool RequireUppercase { get; set; }

    [Key(2)]
    public bool RequireLowercase { get; set; }

    [Key(3)]
    public bool RequireNumber { get; set; }

    [Key(4)]
    public bool RequireSymbol { get; set; }

    [Key(5)]
    public PasswordLimitRule Expiry { get; set; } = new();

    [Key(6)]
    public PasswordLimitRule Lockout { get; set; } = new();

    [Key(7)]
    public bool PasskeysAllowedForEveryone { get; set; }
}
