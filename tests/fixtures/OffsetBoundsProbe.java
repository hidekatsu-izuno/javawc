import java.time.*;
import java.time.format.TextStyle;
import java.util.Locale;

public class OffsetBoundsProbe {
    static class CustomClock extends Clock {
        public Instant instant() { return Instant.EPOCH; }
        public ZoneId getZone() { return ZoneOffset.UTC; }
        public Clock withZone(ZoneId zone) { return Clock.fixed(instant(), zone); }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(OffsetTime.MIN);
        System.out.println(OffsetTime.MAX);
        System.out.println(OffsetDateTime.MIN);
        System.out.println(OffsetDateTime.MAX);
        System.out.println(OffsetDateTime.MIN.toEpochSecond());
        System.out.println(OffsetDateTime.MAX.toEpochSecond());
        System.out.println(OffsetTime.MIN.getOffset() == ZoneOffset.MAX);
        System.out.println(OffsetDateTime.MAX.getOffset() == ZoneOffset.MIN);
        for (String name : new String[]{"MIN_VALUE", "MAX_VALUE"}) {
            System.out.println(Year.class.getField(name).getInt(null));
        }
        CustomClock c = new CustomClock();
        System.out.println(c.equals(c));
        System.out.println(c.equals(new CustomClock()));
        System.out.println(c.hashCode() == System.identityHashCode(c));
        System.out.println(Clock.class.getDeclaredConstructor().getModifiers());
        System.out.println(ZoneOffset.UTC.normalized() == ZoneOffset.UTC);
        for (String id : new String[]{"Z", "+05:45", "UTC", "GMT-03:30", "Etc/GMT+7",
                                       "Europe/Paris", "America/New_York", "Asia/Tokyo"}) {
            ZoneId zone = ZoneId.of(id);
            System.out.println(zone.normalized());
            System.out.println(zone.normalized() == zone);
            for (Locale locale : new Locale[]{Locale.ROOT, Locale.US, Locale.JAPAN, Locale.FRANCE}) {
                for (TextStyle style : TextStyle.values()) System.out.println(zone.getDisplayName(style, locale));
            }
        }
    }
}
