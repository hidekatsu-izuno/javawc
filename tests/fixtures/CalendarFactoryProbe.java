import java.lang.reflect.Modifier;
import java.time.*;
import java.time.chrono.*;
import java.time.temporal.TemporalAccessor;

public class CalendarFactoryProbe {
    static void check(Chronology calendar, ZonedDateTime input) throws Exception {
        Class<?> type = calendar.getClass();
        System.out.println(type.getDeclaredMethod("localDateTime", TemporalAccessor.class).getReturnType().getName());
        System.out.println(type.getDeclaredMethod("zonedDateTime", TemporalAccessor.class).getReturnType().getName());
        System.out.println(type.getDeclaredMethod("zonedDateTime", Instant.class, ZoneId.class).getReturnType().getName());
        ChronoLocalDateTime<?> local = calendar.localDateTime(input);
        ChronoZonedDateTime<?> byValue = calendar.zonedDateTime(input);
        ChronoZonedDateTime<?> byInstant = calendar.zonedDateTime(input.toInstant(), input.getZone());
        System.out.println(local.getChronology().getId() + "/" + local.toLocalDate() + "/" + local.toLocalTime());
        System.out.println(byValue.toLocalDateTime().equals(local));
        System.out.println(byValue.equals(byInstant));
        System.out.println(byInstant.toInstant().equals(input.toInstant()));
        System.out.println(byInstant.getOffset());
        try {
            calendar.zonedDateTime(input.toLocalDateTime());
        } catch (DateTimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(Modifier.isProtected(AbstractChronology.class.getDeclaredConstructor().getModifiers()));
        for (Class<?> type : new Class<?>[]{ChronoLocalDate.class, ChronoLocalDateTime.class}) {
            System.out.println(Modifier.isAbstract(type.getDeclaredMethod("equals", Object.class).getModifiers()));
            System.out.println(Modifier.isAbstract(type.getDeclaredMethod("hashCode").getModifiers()));
            System.out.println(Modifier.isAbstract(type.getDeclaredMethod("toString").getModifiers()));
        }
        ZonedDateTime input = ZonedDateTime.of(2019, 5, 1, 0, 7, 1, 123, ZoneId.of("Asia/Tokyo"));
        check(JapaneseChronology.INSTANCE, input);
        check(MinguoChronology.INSTANCE, input);
        check(ThaiBuddhistChronology.INSTANCE, input);
        check(HijrahChronology.INSTANCE, input);
        System.out.println(HijrahDate.class.getDeclaredMethod("isLeapYear").getReturnType().getName());
        for (int year = 1440; year <= 1450; year++) {
            HijrahDate date = HijrahDate.of(year, 1, 1);
            System.out.println(date.isLeapYear() == (date.lengthOfYear() == 355));
        }
    }
}
