import java.time.*;
import java.time.chrono.ChronoZonedDateTime;
import java.util.Comparator;

public class ZonedOrderProbe {
    static void compare(ZonedDateTime a, ZonedDateTime b) {
        Comparator<ChronoZonedDateTime<?>> timeline = ChronoZonedDateTime.timeLineOrder();
        System.out.println(timeline.compare(a,b));
        System.out.println(a.compareTo(b));
        Comparable<ChronoZonedDateTime<?>> cmp = a;
        System.out.println(cmp.compareTo(b));
        System.out.println(a.isEqual(b));
        OffsetDateTime x = a.toOffsetDateTime();
        OffsetDateTime y = b.toOffsetDateTime();
        System.out.println(OffsetDateTime.timeLineOrder().compare(x,y));
        System.out.println(x.compareTo(y));
        System.out.println(x.isEqual(y));
    }
    public static void main(String[] args) throws Exception {
        ZoneId paris = ZoneId.of("Europe/Paris");
        for (Instant stamp : new Instant[]{Instant.ofEpochSecond(-86401, 123456789),
                Instant.EPOCH, Instant.ofEpochSecond(1711846799), Instant.ofEpochSecond(1711846800)}) {
            for (ZoneId zone : new ZoneId[]{paris, ZoneOffset.ofHours(-5), ZoneOffset.UTC}) {
                OffsetTime time = OffsetTime.ofInstant(stamp, zone);
                System.out.println(time);
                System.out.println(OffsetTime.now(Clock.fixed(stamp,zone)).equals(time));
                ZonedDateTime z = stamp.atZone(zone);
                System.out.println(z.getMonth());
                System.out.println(z.getDayOfWeek());
                System.out.println(z.toEpochSecond());
                System.out.println(z.toInstant());
                System.out.println(ChronoZonedDateTime.from(z) == z);
                System.out.println(ChronoZonedDateTime.from(z.toOffsetDateTime()));
            }
        }
        System.out.println(OffsetTime.ofInstant(Instant.MIN,ZoneOffset.MIN));
        System.out.println(OffsetTime.ofInstant(Instant.MAX,ZoneOffset.MAX));
        ZonedDateTime z = ZonedDateTime.of(2024,3,31,1,30,0,15,paris);
        compare(z,z);
        compare(z,z.plusNanos(15));
        compare(z,z.plusHours(2));
        compare(z,z.withZoneSameInstant(ZoneOffset.UTC));
        compare(z,z.withFixedOffsetZone());
        compare(z,z.withZoneSameInstant(ZoneOffset.UTC).minusNanos(10));
        try { ChronoZonedDateTime.from(Instant.EPOCH); }
        catch (DateTimeException e) { System.out.println(e); }
        System.out.println(OffsetDateTime.class.getMethod("timeLineOrder").getGenericReturnType().getTypeName());
        System.out.println(ChronoZonedDateTime.class.getMethod("timeLineOrder").getGenericReturnType().getTypeName());
        System.out.println(ZonedDateTime.class.getMethod("toInstant").getDeclaringClass().getName());
        System.out.println(ZonedDateTime.class.getMethod("toEpochSecond").isDefault());
    }
}
