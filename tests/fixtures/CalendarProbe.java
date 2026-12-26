import java.util.Calendar;
import java.util.Date;
import java.util.GregorianCalendar;
import java.util.Locale;

public class CalendarProbe {
    public static void main(String[] args) {
        Calendar calendar = Calendar.getInstance(Locale.US);
        System.out.println(calendar.getClass().getName());
        System.out.println(calendar.getCalendarType());
        System.out.println(calendar.getFirstDayOfWeek());
        System.out.println(calendar.getMinimalDaysInFirstWeek());
        Calendar german = Calendar.getInstance(Locale.GERMANY);
        System.out.println(german.getFirstDayOfWeek());
        System.out.println(german.getMinimalDaysInFirstWeek());

        calendar.clear();
        System.out.println(calendar.isSet(Calendar.YEAR));
        calendar.set(2024, Calendar.FEBRUARY, 29, 14, 15, 16);
        calendar.set(Calendar.MILLISECOND, 789);
        System.out.println(calendar.isSet(Calendar.DAY_OF_YEAR));
        snapshot(calendar);
        Calendar copy = (Calendar) calendar.clone();
        copy.add(Calendar.YEAR, 1);
        snapshot(copy);
        snapshot(calendar);
        copy.add(Calendar.MONTH, -3);
        snapshot(copy);
        Date date = copy.getTime();
        date.setTime(0);
        snapshot(copy);
        copy.setTime(date);
        snapshot(copy);

        gregorianChange();
        fieldPrecedence();
        daylightSaving(args.length != 0);
        weekDate();
        fieldLimits();
        comparisons();
        rolls();
    }

    private static void gregorianChange() {
        GregorianCalendar calendar = new GregorianCalendar(1582, Calendar.OCTOBER, 4);
        snapshot(calendar);
        calendar.add(Calendar.DATE, 1);
        snapshot(calendar);
        System.out.println(calendar.isLeapYear(1500));
        System.out.println(calendar.isLeapYear(1700));
        calendar.setGregorianChange(new Date(Long.MIN_VALUE));
        System.out.println(calendar.getGregorianChange().getTime());
        System.out.println(calendar.isLeapYear(1500));
        calendar.clear();
        calendar.set(1582, Calendar.OCTOBER, 4);
        snapshot(calendar);
        calendar.set(Calendar.ERA, GregorianCalendar.BC);
        calendar.set(Calendar.YEAR, 1);
        snapshot(calendar);
    }

    private static void fieldPrecedence() {
        Calendar calendar = new GregorianCalendar(Locale.US);
        calendar.clear();
        calendar.set(2024, Calendar.APRIL, 15, 11, 30);
        calendar.set(Calendar.DAY_OF_YEAR, 60);
        calendar.set(Calendar.HOUR, 3);
        calendar.set(Calendar.AM_PM, Calendar.PM);
        snapshot(calendar);
        calendar.clear(Calendar.MINUTE);
        snapshot(calendar);
        calendar.clear();
        calendar.set(2024, Calendar.APRIL, 31);
        calendar.setLenient(false);
        try {
            calendar.getTimeInMillis();
            System.out.println("accepted invalid date");
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid date rejected");
        }
        calendar.set(Calendar.DATE, 30);
        snapshot(calendar);
        try {
            calendar.get(17);
        } catch (ArrayIndexOutOfBoundsException expected) {
            System.out.println("invalid field rejected");
        }
    }

    private static void daylightSaving(boolean easternTime) {
        Calendar calendar = new GregorianCalendar(2024, Calendar.MARCH, 9, 12, 30);
        snapshot(calendar);
        calendar.add(Calendar.DATE, 1);
        snapshot(calendar);
        calendar.clear();
        calendar.set(2024, Calendar.MARCH, 10, 2, 30);
        snapshot(calendar);
        calendar.clear();
        calendar.set(2024, Calendar.NOVEMBER, 3, 1, 30);
        snapshot(calendar);
        if (easternTime) {
            calendar.clear();
            calendar.setLenient(false);
            calendar.set(2024, Calendar.MARCH, 10, 2, 30);
            try {
                calendar.getTimeInMillis();
                System.out.println("accepted time in a DST gap");
            } catch (IllegalArgumentException expected) {
                System.out.println("DST gap rejected");
            }
        }
    }

    private static void weekDate() {
        GregorianCalendar calendar = new GregorianCalendar(Locale.GERMANY);
        calendar.clear();
        calendar.set(2021, Calendar.JANUARY, 1);
        System.out.println(calendar.isWeekDateSupported());
        System.out.println(calendar.getWeekYear());
        System.out.println(calendar.getWeeksInWeekYear());
        calendar.setWeekDate(2020, 53, Calendar.MONDAY);
        snapshot(calendar);
    }

    private static void fieldLimits() {
        Calendar leap = new GregorianCalendar(2024, Calendar.FEBRUARY, 29);
        Calendar cutover = new GregorianCalendar(1582, Calendar.OCTOBER, 15);
        for (int field = 0; field < Calendar.FIELD_COUNT; field++) {
            System.out.println(field + " " + leap.getMinimum(field) + " " + leap.getMaximum(field)
                + " " + leap.getGreatestMinimum(field) + " " + leap.getLeastMaximum(field)
                + " " + leap.getActualMinimum(field) + " " + leap.getActualMaximum(field)
                + " " + cutover.getActualMaximum(field));
        }
    }

    private static void comparisons() {
        Calendar original = new GregorianCalendar(2024, Calendar.FEBRUARY, 29);
        Calendar copy = (Calendar) original.clone();
        System.out.println(original.equals(copy));
        System.out.println(original.hashCode() == copy.hashCode());
        System.out.println(original.compareTo(copy));
        copy.setLenient(false);
        System.out.println(original.equals(copy));
        System.out.println(original.compareTo(copy));
        copy.add(Calendar.SECOND, 1);
        Comparable<Calendar> originalDate = original;
        System.out.println(originalDate.compareTo(copy));
        System.out.println(original.before(copy));
        System.out.println(copy.after(original));
        System.out.println(original.before(null));
        System.out.println(copy.after(new Date()));
        ((GregorianCalendar) copy).setGregorianChange(new Date(0));
        copy.setLenient(true);
        copy.setTimeInMillis(original.getTimeInMillis());
        System.out.println(original.equals(copy));
    }

    private static void rolls() {
        Calendar month = new GregorianCalendar(2024, Calendar.JANUARY, 31, 12, 30);
        month.roll(Calendar.MONTH, true);
        snapshot(month);
        month.roll(Calendar.DAY_OF_MONTH, 1);
        snapshot(month);
        Calendar cutover = new GregorianCalendar(1582, Calendar.OCTOBER, 4);
        cutover.roll(Calendar.DAY_OF_MONTH, 1);
        snapshot(cutover);
        cutover.roll(Calendar.DAY_OF_MONTH, false);
        snapshot(cutover);
        Calendar week = new GregorianCalendar(Locale.US);
        week.clear();
        week.set(1582, Calendar.DECEMBER, 31);
        week.roll(Calendar.WEEK_OF_YEAR, 1);
        snapshot(week);
        Calendar hour = new GregorianCalendar(2024, Calendar.MARCH, 10, 1, 30);
        hour.roll(Calendar.HOUR_OF_DAY, 1);
        snapshot(hour);
        // JDK-8367901. The reference instant must survive a complete cycle.
        if (!Boolean.getBoolean("unjw.reference")) hour.roll(Calendar.HOUR_OF_DAY, 24);
        snapshot(hour);
        for (int field = 0; field < Calendar.ZONE_OFFSET; field++) {
            Calendar calendar = new GregorianCalendar(2024, Calendar.AUGUST, 17, 8, 30);
            calendar.roll(field, -5);
            snapshot(calendar);
        }
    }

    private static void snapshot(Calendar calendar) {
        System.out.println(calendar.getTimeInMillis()
            + " " + calendar.get(Calendar.ERA)
            + " " + calendar.get(Calendar.YEAR)
            + " " + calendar.get(Calendar.MONTH)
            + " " + calendar.get(Calendar.DATE)
            + " " + calendar.get(Calendar.DAY_OF_YEAR)
            + " " + calendar.get(Calendar.WEEK_OF_YEAR)
            + " " + calendar.get(Calendar.HOUR_OF_DAY)
            + " " + calendar.get(Calendar.MINUTE)
            + " " + calendar.get(Calendar.SECOND)
            + " " + calendar.get(Calendar.MILLISECOND)
            + " " + calendar.get(Calendar.ZONE_OFFSET)
            + " " + calendar.get(Calendar.DST_OFFSET));
    }
}
