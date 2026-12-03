// Usage: dotnet run --project tools/fixtures [-- <prague.rs root>]
using MessagePack;
using Prague.Kafka;
using Prague.Kafka.SerDe;

var root = args.Length > 0 ? args[0] : Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "../../../../.."));
var src = Path.Combine(root, "testdata");
var dst = Path.Combine(src, "net");

// Read the way Prague's consumer does, with Prague's options.
T Read<T>(byte[] b) => MessagePackSerializer.Deserialize<T>(b, PragueMessagePack.Options);

void Redo<TKey, TValue>(string dir, string name) {
	var outDir = Path.Combine(dst, dir);
	Directory.CreateDirectory(outDir);
	var key = Read<TKey>(File.ReadAllBytes(Path.Combine(src, dir, name + ".key")));
	var value = Read<TValue>(File.ReadAllBytes(Path.Combine(src, dir, name + ".value")));
	File.WriteAllBytes(Path.Combine(outDir, name + ".key"), CacheSerde<TKey>.Serialize(key));
	File.WriteAllBytes(Path.Combine(outDir, name + ".value"), CacheSerde<TValue>.Serialize(value));
}

Redo<long, Catalog.ActInfo>("catalog", "act-full");
Redo<long, Catalog.ActInfo>("catalog", "act-sparse");
Redo<Catalog.MappingKey, Catalog.ActMappingInfo>("catalog", "act-mapping");
Redo<int, Catalog.CountryInfo>("catalog", "country-grouping");
Redo<int, Catalog.CountryInfo>("catalog", "country");
Redo<Guid, Catalog.EditionInfo>("catalog", "edition");
Redo<Catalog.MappingKey, Catalog.EditionMappingInfo>("catalog", "edition-mapping");
Redo<int, Catalog.GenreInfo>("catalog", "genre");
Redo<Catalog.MappingKey, Catalog.GenreMappingInfo>("catalog", "genre-mapping");
Redo<string, Catalog.MappingRequest>("catalog", "mapping-request");
Redo<long, Catalog.PerformerInfo>("catalog", "performer");
Redo<Catalog.SetKey, Catalog.SetInfo>("catalog", "set");
Redo<long, Catalog.ShowInfo>("catalog", "show");
Redo<Catalog.MappingKey, Catalog.ShowMappingInfo>("catalog", "show-mapping");
Redo<int, Catalog.SourceInfo>("catalog", "source");
Redo<long, Catalog.TicketTypeInfo>("catalog", "ticket-type-picks");
Redo<long, Catalog.TicketTypeInfo>("catalog", "ticket-type");
Redo<int, Catalog.TierFamilyInfo>("catalog", "tier-family");
Redo<Guid, Catalog.TourInfo>("catalog", "tour");
Redo<long, Catalog.VenueInfo>("catalog", "venue");
Redo<(long ProductId, long OfferId), Shop.Offer>("interop", "offer");
Redo<long, Shop.Product>("interop", "product-full");
Redo<long, Shop.Product>("interop", "product-sparse");
Redo<long, Shop.Product>("interop", "product-writer");
Redo<ShowFeed.ShowKey, ShowFeed.SourceLiveShowInfo>("showfeed", "live-health");
Redo<ShowFeed.ShowKey, ShowFeed.SourceLiveShowInfo>("showfeed", "live-show");
Redo<ShowFeed.ShowKey, ShowFeed.SourceShowInfo>("showfeed", "show");
Redo<ShowFeed.TicketTypeKey, ShowFeed.SourceTicketTypeInfo>("showfeed", "ticket-type");
Redo<Guid, Tenant.BrandInfo>("tenant", "brand-alpha");
Redo<int, Tenant.CurrencyInfo>("tenant", "currency-EUR");
Redo<int, Tenant.CurrencyInfo>("tenant", "currency-USD");
Redo<long, Tenant.ExchangeRate>("tenant", "exchange-rate");
Redo<Guid, Tenant.OperatorInfo>("tenant", "operator-acme");
Redo<Guid, Tenant.OperatorInfo>("tenant", "operator-zeta");
Redo<Tenant.PlatformSettingKey, Tenant.PlatformSetting>("tenant", "platform-setting-acme");
Redo<Tenant.PlatformSettingKey, Tenant.PlatformSetting>("tenant", "platform-setting-platform");
Redo<string, Tenant.RateProviderStatus>("tenant", "rate-provider");
Redo<Guid, Tenant.SiteInfo>("tenant", "site-alpha-com");
Redo<Tenant.SettingKey, Tenant.Setting>("tenant", "setting-bool");
Redo<Tenant.SettingKey, Tenant.Setting>("tenant", "setting-bytes");
Redo<Tenant.SettingKey, Tenant.Setting>("tenant", "setting-guid");
Redo<Tenant.SettingKey, Tenant.Setting>("tenant", "setting-int");
Redo<Tenant.SettingKey, Tenant.Setting>("tenant", "setting-json");
Redo<Tenant.SettingKey, Tenant.Setting>("tenant", "setting-nil");
Redo<Tenant.SettingKey, Tenant.Setting>("tenant", "setting-object");
Redo<Tenant.SettingKey, Tenant.Setting>("tenant", "setting-real");
Redo<Tenant.SettingKey, Tenant.Setting>("tenant", "setting-string");

// --- wide: values built here, for every scalar in every position ----------

void Emit<TKey, TValue>(string name, TKey key, TValue value) {
	var outDir = Path.Combine(dst, "wide");
	Directory.CreateDirectory(outDir);
	File.WriteAllBytes(Path.Combine(outDir, name + ".key"), CacheSerde<TKey>.Serialize(key));
	File.WriteAllBytes(Path.Combine(outDir, name + ".value"), CacheSerde<TValue>.Serialize(value));
}

var at = new DateTime(2026, 5, 17, 12, 30, 45, DateTimeKind.Utc).AddTicks(1234567);
var day = new DateOnly(1994, 5, 17);
var guid = Guid.Parse("0b6f2a1e-5c3d-4e7f-8a9b-0c1d2e3f4a5b");
Wide.Payload P(Wide.PayloadKind kind, Action<Wide.Payload> set) { var p = new Wide.Payload { Kind = kind }; set(p); return p; }

Wide.Every Small() => new() {
	I8 = 1, I16 = 2, I32 = 3, I64 = 4, U8 = 5, U16 = 6, U32 = 7, U64 = 8,
	NI8 = 1, NI16 = 2, NI32 = 3, NI64 = 4, NU8 = 5, NU16 = 6, NU32 = 7, NU64 = 8,
	LI32 = [1, 300, 70000], LI64 = [1, 5000000000], LU16 = [1, 65535], LnI32 = [1, null, 300],
	Color = Wide.Color.Green, NColor = Wide.Color.Blue, LColor = [Wide.Color.Red, Wide.Color.Blue],
	Big = Wide.Big.Huge, NBig = Wide.Big.Huge,
	At = at, NAt = at, LAt = [at, at.AddDays(1)], Day = day, NDay = day,
	Id = guid, NId = guid, BinId = guid,
	Price = 12.3400m, NPrice = -0.0001m, Flag = true, NFlag = false, Ratio = 1.5, NRatio = -2.25,
	Name = "small", NName = "n", Blob = [1, 2, 3],
	Inner = new() { A = 1, B = 2, C = 3 }, NInner = new() { A = 4 }, LInner = [new() { A = 5, B = 6 }],
	Payload = P(Wide.PayloadKind.I64, p => p.I64 = 12),
	LPayload = [
		P(Wide.PayloadKind.None, _ => { }), P(Wide.PayloadKind.I8, p => p.I8 = -3), P(Wide.PayloadKind.I16, p => p.I16 = 300),
		P(Wide.PayloadKind.I32, p => p.I32 = 7), P(Wide.PayloadKind.U8, p => p.U8 = 9), P(Wide.PayloadKind.U16, p => p.U16 = 10),
		P(Wide.PayloadKind.U32, p => p.U32 = 11), P(Wide.PayloadKind.U64, p => p.U64 = 12), P(Wide.PayloadKind.Color, p => p.Color = Wide.Color.Blue),
		P(Wide.PayloadKind.Time, p => p.Time = at), P(Wide.PayloadKind.Day, p => p.Day = day), P(Wide.PayloadKind.Text, p => p.Text = "t"),
		P(Wide.PayloadKind.Inner, p => p.Inner = new() { A = 1, B = 2 }),
	],
};

Wide.Every Max() => new() {
	I8 = sbyte.MaxValue, I16 = short.MaxValue, I32 = int.MaxValue, I64 = long.MaxValue,
	U8 = byte.MaxValue, U16 = ushort.MaxValue, U32 = uint.MaxValue, U64 = ulong.MaxValue,
	NI8 = sbyte.MaxValue, NI16 = short.MaxValue, NI32 = int.MaxValue, NI64 = long.MaxValue,
	NU8 = byte.MaxValue, NU16 = ushort.MaxValue, NU32 = uint.MaxValue, NU64 = ulong.MaxValue,
	LI32 = [int.MaxValue], LI64 = [long.MaxValue], LU16 = [ushort.MaxValue], LnI32 = [int.MaxValue],
	Color = Wide.Color.Blue, At = DateTime.SpecifyKind(DateTime.MaxValue, DateTimeKind.Utc), Day = DateOnly.MaxValue,
	Price = 79228162514264337593543950335m, Ratio = double.MaxValue, Name = "max",
	Payload = P(Wide.PayloadKind.U64, p => p.U64 = ulong.MaxValue),
	LPayload = [P(Wide.PayloadKind.I64, p => p.I64 = long.MaxValue), P(Wide.PayloadKind.U32, p => p.U32 = uint.MaxValue)],
};

Wide.Every Min() => new() {
	I8 = sbyte.MinValue, I16 = short.MinValue, I32 = int.MinValue, I64 = long.MinValue,
	NI8 = sbyte.MinValue, NI16 = short.MinValue, NI32 = int.MinValue, NI64 = long.MinValue,
	NU8 = 0, NU16 = 0, NU32 = 0, NU64 = 0,
	LI32 = [int.MinValue, -1], LI64 = [long.MinValue, -33], LnI32 = [-1, null],
	Price = -79228162514264337593543950335m, Ratio = double.MinValue, Name = "min",
	Payload = P(Wide.PayloadKind.I8, p => p.I8 = sbyte.MinValue),
	LPayload = [P(Wide.PayloadKind.I64, p => p.I64 = long.MinValue), P(Wide.PayloadKind.I32, p => p.I32 = -1)],
};

foreach (var (name, e) in new[] { ("every-small", Small()), ("every-max", Max()), ("every-min", Min()), ("every-default", new Wide.Every()) })
	Emit(name, e.Key, e);

// A key alone, small and at its extremes.
void Keys<TKey, TValue>(string name, Func<TKey, TValue> row, params TKey[] keys) {
	for (var i = 0; i < keys.Length; i++)
		Emit($"{name}-{i}", keys[i], row(keys[i]));
}
Keys("by-i8", k => new Wide.ByI8 { Id = k }, (sbyte)1, sbyte.MaxValue, sbyte.MinValue);
Keys("by-i16", k => new Wide.ByI16 { Id = k }, (short)1, short.MaxValue, short.MinValue);
Keys("by-i32", k => new Wide.ByI32 { Id = k }, 1, int.MaxValue, int.MinValue);
Keys("by-i64", k => new Wide.ByI64 { Id = k }, 1L, long.MaxValue, long.MinValue);
Keys("by-u8", k => new Wide.ByU8 { Id = k }, (byte)1, byte.MaxValue);
Keys("by-u16", k => new Wide.ByU16 { Id = k }, (ushort)1, ushort.MaxValue);
Keys("by-u32", k => new Wide.ByU32 { Id = k }, 1u, uint.MaxValue);
Keys("by-u64", k => new Wide.ByU64 { Id = k }, 1ul, ulong.MaxValue);
Keys("by-color", k => new Wide.ByColor { Id = k }, Wide.Color.Green, Wide.Color.Blue);
Keys("by-uuid", k => new Wide.ByUuid { Id = k }, guid);
Keys("by-name", k => new Wide.ByName { Id = k }, "a", "");
Keys("by-time", k => new Wide.ByTime { Id = k }, at, default);
Keys("by-day", k => new Wide.ByDay { Id = k }, day, DateOnly.MinValue);

Console.WriteLine($"wrote {dst}");
