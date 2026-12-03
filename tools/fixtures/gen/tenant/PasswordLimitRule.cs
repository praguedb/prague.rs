#nullable enable

using MessagePack;

namespace Tenant;

[MessagePackObject]
public sealed partial class PasswordLimitRule
{
    [Key(0)]
    public PasswordRuleMode Mode { get; set; }

    [Key(1)]
    public int? Value { get; set; }

    [Key(2)]
    public bool? Locked { get; set; }
}
