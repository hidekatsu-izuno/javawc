import java.util.Calendar;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;
import static java.util.Calendar.*;

public class CalendarBuilderProbe {
    static Calendar.Builder builder() {
        return new Calendar.Builder().setTimeZone(TimeZone.getTimeZone("UTC")).setLocale(Locale.US);
    }

    static void show(Calendar value) {
        System.out.println(value.getClass().getName() + "/" + value.getCalendarType()
                + "/" + value.getTimeInMillis() + "/" + value.getFirstDayOfWeek()
                + "/" + value.getMinimalDaysInFirstWeek() + "/" + value.isLenient());
        System.out.println(value.get(ERA) + "/" + value.get(YEAR) + "/" + value.get(MONTH)
                + "/" + value.get(DAY_OF_MONTH) + "/" + value.get(HOUR_OF_DAY)
                + "/" + value.get(MILLISECOND));
    }

    static void invalid(Runnable action) {
        try {
            action.run();
            throw new AssertionError("accepted invalid builder");
        } catch (RuntimeException expected) {
            System.out.println(expected.getClass().getName());
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(Calendar.getAvailableCalendarTypes().size());
        System.out.println(Calendar.getAvailableCalendarTypes().contains("japanese"));
        invalid(() -> Calendar.getAvailableCalendarTypes().add("foo"));
        System.out.println(Calendar.getAvailableLocales().length > 0);
        Calendar empty = builder().build();
        System.out.println(empty.isSet(YEAR));
        show(empty);
        Calendar.Builder b = builder().setDate(2024, FEBRUARY, 29)
                .setTimeOfDay(23, 5, 7, 345).setLenient(false);
        Calendar leap = b.build();
        show(b.setTimeOfDay(16, 20, 3).set(YEAR, 2020).build());
        show(leap);
        Calendar copy = (Calendar) leap.clone();
        copy.setTimeZone(TimeZone.getTimeZone("Asia/Tokyo"));
        System.out.println(copy.getTimeZone().getID() + "/" + leap.getTimeZone().getID());
        show(builder().setInstant(10L).setInstant(new Date(-1)).build());
        show(builder().setCalendarType("gregorian").setCalendarType("gregory")
                .setWeekDefinition(SATURDAY, 5).setDate(2024, JANUARY, 32).build());
        show(builder().setFields(YEAR, 2000, DAY_OF_YEAR, 100, MONTH, 8, DAY_OF_MONTH, 1,
                DAY_OF_YEAR, 60).build());
        show(builder().setCalendarType("iso8601").setWeekDefinition(SUNDAY, 1)
                .setWeekDate(2020, 53, FRIDAY).build());
        show(builder().setCalendarType("iso8601").setDate(1500, MARCH, 1).build());
        show(builder().setWeekDate(2021, 1, MONDAY).setDate(2022, MAY, 8).build());
        show(builder().setCalendarType("buddhist").setDate(2567, FEBRUARY, 29).build());
        show(builder().setLocale(Locale.forLanguageTag("th-TH")).setInstant(0).build());
        show(builder().setLocale(Locale.forLanguageTag("en-US-u-ca-japanese")).setInstant(0).build());
        show(builder().setCalendarType("japanese").setInstant(1556582400000L).build());
        show(builder().setCalendarType("japanese").setInstant(1556668800000L).build());
        show(builder().setTimeZone(TimeZone.getTimeZone("Asia/Tokyo")).setInstant(0).build());
        invalid(() -> builder().setFields(YEAR));
        invalid(() -> builder().setFields((int[]) null));
        invalid(() -> builder().setInstant(0).setDate(2020, 0, 1));
        invalid(() -> builder().setFields().setInstant(0));
        invalid(() -> builder().set(-1, 1));
        invalid(() -> builder().set(FIELD_COUNT, 1));
        invalid(() -> builder().setWeekDefinition(0, 1));
        invalid(() -> builder().setWeekDefinition(1, 8));
        invalid(() -> builder().setLocale(null));
        invalid(() -> builder().setTimeZone(null));
        invalid(() -> builder().setInstant(null));
        invalid(() -> builder().setCalendarType(null));
        invalid(() -> builder().setCalendarType("invalid"));
        invalid(() -> builder().setCalendarType("gregory").setCalendarType("iso8601"));
        invalid(() -> builder().setLenient(false).setDate(2023, FEBRUARY, 29).build());
        invalid(() -> builder().setCalendarType("japanese").setWeekDate(2020, 1, 2).build());
        System.out.println(Calendar.Builder.class.getMethod("setFields", int[].class).isVarArgs());
    }
}
