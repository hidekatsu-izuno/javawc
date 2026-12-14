"""Turn the two inventory probes into direct, statically typed Java calls."""
import sys

print("""import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;
import java.time.format.*;
@SuppressWarnings({"unchecked", "rawtypes"})
public class TemporalCalls {
    public static void main(String[] args) {
        LocalDate date = LocalDate.of(2024, 2, 29);
        LocalTime time = LocalTime.of(13, 14, 15, 123000000);
        ZoneOffset offset = ZoneOffset.ofHours(2);
        LocalDateTime local = date.atTime(time);
        OffsetDateTime odt = local.atOffset(offset);
        OffsetTime ot = time.atOffset(offset);
        ZonedDateTime zdt = local.atZone(offset);
        ChronoZonedDateTime<?> chrono = zdt;
        Clock clock = Clock.fixed(odt.toInstant(), offset);
""")
receivers = dict(LocalDate="date", LocalTime="time", LocalDateTime="local",
                 OffsetDateTime="odt", OffsetTime="ot", ZonedDateTime="zdt",
                 ChronoZonedDateTime="chrono")
formats = dict(LocalDate="LOCAL_DATE", LocalTime="LOCAL_TIME",
               LocalDateTime="LOCAL_DATE_TIME", OffsetTime="OFFSET_TIME",
               OffsetDateTime="OFFSET_DATE_TIME", ZonedDateTime="ZONED_DATE_TIME",
               ChronoZonedDateTime="ZONED_DATE_TIME")

for line in sys.stdin:
    owner, static, bridge, result, method, *params = line.split()
    name = owner.split(".")[-1]
    receiver = receivers[name]
    only_time = name in ("OffsetTime", "LocalTime")
    args = dict(receivers, Clock="clock", Instant="odt.toInstant()", Month="Month.MARCH",
                ZoneId="offset", ZoneOffset="offset", Period="Period.ofDays(2)",
                ChronoLocalDate="date.plusDays(3)", ChronoLocalDateTime="local.plusDays(1)",
                Object=receiver, TemporalAccessor=receiver, Temporal=receiver,
                CharSequence=receiver + ".toString()", TemporalQuery="TemporalQueries.precision()",
                TemporalAdjuster="time" if only_time else "date",
                TemporalField="ChronoField.HOUR_OF_DAY" if only_time else "ChronoField.DAY_OF_MONTH",
                TemporalUnit="ChronoUnit.DAYS" if name == "LocalDate" else "ChronoUnit.HOURS",
                TemporalAmount="Duration.ofMinutes(7)" if only_time else "Period.ofDays(3)",
                DateTimeFormatter="DateTimeFormatter.ISO_" + formats[name], int="2", long="3L")
    if method == "datesUntil":
        args["LocalDate"] = "date.plusDays(7)"
    actual = [args[p.split(".")[-1]] for p in params]
    target = name if static == "true" else receiver
    # Select the erased or covariant signature through its declaring interface.
    if bridge == "true":
        if method == "compareTo":
            interface = "Comparable"
        elif result == "java.time.temporal.Temporal":
            interface = "Temporal"
        else:
            interface = {"LocalDate": "ChronoLocalDate", "LocalDateTime": "ChronoLocalDateTime",
                         "ZonedDateTime": "ChronoZonedDateTime"}[name]
        target = f"(({interface}) {receiver})"
    expr = f"{target}.{method}({', '.join(actual)})"
    if method == "now" and "java.time.Clock" not in params:
        expr += " != null"
    elif method == "timeLineOrder":
        value = "odt" if name == "OffsetDateTime" else "zdt"
        expr += f".compare({value}, {value}.plusHours(1))"
    elif method == "datesUntil":
        expr += ".count()"
    label = f"{name}.{method}({','.join(p.split('.')[-1] for p in params)})"
    if bridge == "true":
        label += " via " + interface
    print(f'        System.out.print("{label} ");')
    print(f'        try {{ System.out.println((Object) ({expr})); }}')
    print('        catch (RuntimeException e) { System.out.println(e.getClass().getName()); }')
print("    }\n}")
