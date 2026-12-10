import java.time.Instant;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;
import java.util.Calendar;
import java.util.GregorianCalendar;

public final class GregorianCalendarZonedProbe {
    private static void convert(ZonedDateTime original) {
        GregorianCalendar calendar = GregorianCalendar.from(original);
        System.out.println(calendar.getTimeZone().getID() + "|" + calendar.getTimeInMillis()
                + "|" + calendar.getGregorianChange().getTime() + "|"
                + calendar.getFirstDayOfWeek() + "|" + calendar.getMinimalDaysInFirstWeek());
        System.out.println(calendar.get(Calendar.YEAR) + "|" + calendar.get(Calendar.DAY_OF_YEAR)
                + "|" + calendar.getWeekYear() + "|" + calendar.get(Calendar.WEEK_OF_YEAR)
                + "|" + calendar.get(Calendar.ZONE_OFFSET) + "|" + calendar.get(Calendar.DST_OFFSET));
        System.out.println(calendar.toZonedDateTime());
    }

    private static void overflow(long seconds, long nanos) {
        try {
            GregorianCalendar.from(ZonedDateTime.ofInstant(Instant.ofEpochSecond(seconds, nanos), ZoneOffset.UTC));
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getCause().getClass().getSimpleName() + "|" + expected.getMessage());
        }
    }

    public static void main(String[] args) {
        convert(ZonedDateTime.ofInstant(Instant.parse("2024-11-03T06:30:00.123456789Z"),
                ZoneId.of("America/New_York")));
        convert(ZonedDateTime.parse("1500-03-01T13:20:00Z"));
        convert(ZonedDateTime.ofInstant(Instant.ofEpochSecond(-1, 123456789), ZoneOffset.of("+05:45")));
        convert(ZonedDateTime.parse("2021-01-01T00:00:00.999999999+01:00[Europe/Paris]"));
        overflow(Long.MAX_VALUE / 1000, 808000000);
        overflow(Long.MIN_VALUE / 1000 - 1, 192000000);
        try {
            GregorianCalendar.from(null);
        } catch (NullPointerException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
