import java.time.ZoneId;
import java.time.ZoneOffset;
import java.util.Calendar;
import java.util.Date;
import java.util.GregorianCalendar;
import java.util.Locale;
import java.util.TimeZone;

public class LegacyTimeZoneProbe {
    private static final long JANUARY = 1705276800000L;
    private static final long JULY = 1721001600000L;

    public static void main(String[] args) {
        for (String id : new String[]{
                "UTC", "GMT", "GMT+0", "GMT-0", "GMT+9", "GMT+930", "GMT+5:45", "GMT-23:59",
                "GMT+24", "GMT+05:5", "gmt+09:00", "UTC+02:00", "EST", "MST", "HST", "CST", "PST",
                "GMT0", "America/New_York", "US/Eastern", "us/eastern", "Asia/Tokyo", "Europe/Dublin",
                "Australia/Lord_Howe", "Asia/Tehran", "No/Zone"}) {
            snapshot(TimeZone.getTimeZone(id));
        }
        snapshot(TimeZone.getTimeZone(ZoneOffset.UTC));
        snapshot(TimeZone.getTimeZone(ZoneOffset.of("-05:30")));
        TimeZone pacific = TimeZone.getTimeZone("PST");
        System.out.println("alias rules " + pacific.toZoneId().getId() + "/"
            + pacific.hasSameRules(TimeZone.getTimeZone("America/Los_Angeles")) + "/"
            + pacific.equals(TimeZone.getTimeZone("America/Los_Angeles")));
        System.out.println("retained alias " + TimeZone.getTimeZone("US/Eastern").toZoneId().getId());
        TimeZone eastern = TimeZone.getTimeZone("America/New_York");
        System.out.println("local offsets " + eastern.getOffset(1, 2024, Calendar.JANUARY, 15, 2, 0)
            + "/" + eastern.getOffset(1, 2024, Calendar.JULY, 15, 2, 0));
        exception("null ID", () -> TimeZone.getTimeZone((String) null));
        exception("null ZoneId", () -> TimeZone.getTimeZone((ZoneId) null));
        exception("set null ID", () -> eastern.setID(null));
        exception("null date", () -> eastern.inDaylightTime(null));
        exception("invalid fields", () -> eastern.getOffset(0, 2, -1, 1, 3, 0));
        exception("null factory zone", () -> Calendar.getInstance((TimeZone) null));
        exception("null constructor zone", () -> new GregorianCalendar((TimeZone) null));
        calendaring(eastern);
        defaults(eastern);
    }

    private static void snapshot(TimeZone zone) {
        System.out.println(zone.getID() + "/" + zone.getClass().getName() + "/" + zone.getRawOffset()
            + "/" + zone.getOffset(JANUARY) + "/" + zone.getOffset(JULY) + "/" + zone.useDaylightTime()
            + "/" + zone.observesDaylightTime() + "/" + zone.inDaylightTime(new Date(JANUARY))
            + "/" + zone.inDaylightTime(new Date(JULY)) + "/" + zone.getDSTSavings());
    }

    private static void exception(String label, Runnable action) {
        try {
            action.run();
        } catch (RuntimeException error) {
            System.out.println(label + " " + error.getClass().getSimpleName() + "/" + error.getMessage());
        }
    }

    private static void calendaring(TimeZone zone) {
        Calendar calendar = Calendar.getInstance(zone, Locale.US);
        System.out.println("calendar alias " + (calendar.getTimeZone() == zone) + "/"
            + (calendar.getTimeZone() == calendar.getTimeZone()) + "/"
            + (Calendar.getInstance(zone).getTimeZone() == zone));
        Calendar clone = (Calendar) calendar.clone();
        System.out.println("clone alias " + (calendar.getTimeZone() == clone.getTimeZone()) + "/"
            + calendar.getTimeZone().equals(clone.getTimeZone()));
        Calendar gregorian = new GregorianCalendar(zone, Locale.GERMANY);
        System.out.println("constructors " + (new GregorianCalendar(zone).getTimeZone() == zone) + "/"
            + (gregorian.getTimeZone() == zone) + "/" + gregorian.getFirstDayOfWeek());
        calendar.setTimeInMillis(JULY);
        System.out.println("hour " + calendar.get(Calendar.HOUR_OF_DAY));
        zone.setRawOffset(-21600000);
        System.out.println("cached hour " + calendar.get(Calendar.HOUR_OF_DAY));
        calendar.setTimeInMillis(calendar.getTimeInMillis());
        System.out.println("refreshed hour " + calendar.get(Calendar.HOUR_OF_DAY));
        calendar.setTimeZone(TimeZone.getTimeZone("Asia/Tokyo"));
        System.out.println("switched hour " + calendar.get(Calendar.HOUR_OF_DAY));
        calendar.setTimeZone(TimeZone.getTimeZone("GMT-03:30"));
        calendar.clear();
        calendar.set(2001, Calendar.DECEMBER, 14, 21, 59, 43);
        long millis = calendar.getTimeInMillis();
        System.out.println("wall time " + millis + "/" + calendar.toInstant().toEpochMilli());
        calendar.setTimeZone(null);
        System.out.println("null zone " + (calendar.getTimeZone() == null) + "/"
            + (calendar.getTimeInMillis() == millis));
    }

    private static void defaults(TimeZone zone) {
        TimeZone saved = TimeZone.getDefault();
        TimeZone.setDefault(zone);
        TimeZone first = TimeZone.getDefault();
        TimeZone second = TimeZone.getDefault();
        System.out.println("defaults " + (first == second) + "/" + first.getID() + "/" + second.getRawOffset());
        first.setID("other");
        first.setRawOffset(0);
        snapshot(TimeZone.getDefault());
        zone.setID("changed");
        System.out.println("default reference " + TimeZone.getDefault().getID() + "/"
            + Calendar.getInstance().getTimeZone().getID());
        TimeZone.setDefault(null);
        System.out.println("reset " + TimeZone.getDefault().getID().equals(saved.getID()));
    }
}
