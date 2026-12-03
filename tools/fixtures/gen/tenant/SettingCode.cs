#nullable enable

namespace Tenant;

public enum SettingCode
{
    Other = 0,
    SsoProvider = 100,
    QuotaResetUnit = 201,
    QuotaValueMax = 204,
    TrialTermMax = 224,
    Password = 300,
    PasswordMinLength = 301,
    PasswordLockout = 305,
}
