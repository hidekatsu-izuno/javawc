import java.time.*;
import java.time.chrono.*;
import java.util.Comparator;

public class ChronoOrderProbe {
    static void compare(ChronoLocalDate a, ChronoLocalDate b, LocalTime time) {
        Comparator<ChronoLocalDate> dates = ChronoLocalDate.timeLineOrder();
        System.out.println(a.compareTo(b) + " " + dates.compare(a, b)
            + " " + a.isEqual(b) + " " + a.isBefore(b) + " " + a.isAfter(b));
        ChronoLocalDateTime<?> x = a.atTime(LocalTime.NOON);
        ChronoLocalDateTime<?> y = b.atTime(time);
        Comparator<ChronoLocalDateTime<?>> stamps = ChronoLocalDateTime.timeLineOrder();
        System.out.println(x.compareTo(y) + " " + stamps.compare(x, y)
            + " " + x.isEqual(y) + " " + x.isBefore(y) + " " + x.isAfter(y));
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void main(String[] args) {
        LocalDate iso = LocalDate.of(2024, 2, 29);
        Chronology calendar = new ChronoUntilProbe.Calendar();
        ChronoLocalDate custom = new ChronoUntilProbe.Date(iso, calendar);
        System.out.println(IsoChronology.INSTANCE.compareTo(calendar));
        System.out.println(((Comparable) calendar).compareTo(IsoChronology.INSTANCE));
        System.out.println(((Comparable) iso).compareTo(custom));
        ZonedDateTime base = iso.atStartOfDay(ZoneOffset.UTC);
        ChronoZonedDateTime<?> zoned = new ChronoZonedDefaultsProbe(base) {
            public Chronology getChronology() { return calendar; }
        };
        System.out.println(zoned.compareTo(base));
        System.out.println(ChronoZonedDateTime.timeLineOrder().compare(zoned, base));
        compare(iso, custom, LocalTime.NOON);
        compare(custom, iso, LocalTime.NOON);
        compare(custom, custom, LocalTime.NOON);
        compare(custom, iso, LocalTime.NOON.plusNanos(1));
        compare(iso, custom, LocalTime.MIN);
        compare(custom, iso.minusDays(1), LocalTime.MAX);
        compare(custom, iso.plusDays(1), LocalTime.MIN);
        compare(iso, LocalDate.MAX, LocalTime.MIN);
        for (Comparator c : new Comparator[] {
                ChronoLocalDate.timeLineOrder(), ChronoLocalDateTime.timeLineOrder()}) {
            System.out.println(c instanceof java.io.Serializable);
            try { c.compare(null, null); }
            catch (NullPointerException e) { System.out.println("null"); }
            try { c.compare("", ""); }
            catch (ClassCastException e) { System.out.println("cast"); }
        }
    }
}
