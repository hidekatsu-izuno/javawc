import java.time.DateTimeException;
import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.LocalTime;
import java.time.Month;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;
import java.time.chrono.ChronoLocalDateTime;
import java.time.chrono.ChronoZonedDateTime;
import java.time.format.DateTimeParseException;

public class LocalClockProbe {
    private static void invalid(Runnable action) {
        try {
            action.run();
            throw new AssertionError("expected date-time failure");
        } catch (DateTimeParseException failure) {
            System.out.println(failure.getErrorIndex() + ":" + failure.getParsedString()
                    + ":" + failure.getMessage());
        } catch (DateTimeException failure) {
            System.out.println(failure.getClass().getName() + ":" + failure.getMessage());
        }
    }

    private static void time() {
        System.out.println("constants:" + LocalTime.MIN + ":" + LocalTime.NOON + ":"
                + LocalTime.MAX + ":" + (LocalTime.MIN == LocalTime.MIDNIGHT));
        LocalTime time = LocalTime.of(3, 4, 5, 7_008_009);
        System.out.println(time + ":" + time.getHour() + ":" + time.getMinute() + ":" + time.getSecond()
                + ":" + time.getNano() + ":" + time.toSecondOfDay() + ":" + time.toNanoOfDay());
        System.out.println(LocalTime.ofSecondOfDay(time.toSecondOfDay())
                + ":" + LocalTime.ofNanoOfDay(time.toNanoOfDay()).equals(time)
                + ":" + time.hashCode());
        System.out.println(LocalTime.parse(new StringBuilder("03:04:05.123456"))
                + ":" + LocalTime.parse("03:04:00.001000000") + ":" + LocalTime.parse("03:04"));
        System.out.println(time.withHour(22).withMinute(59).withSecond(58).withNano(100)
                + ":" + time.plusHours(Long.MAX_VALUE).minusMinutes(Long.MIN_VALUE)
                + ":" + time.minusHours(Long.MIN_VALUE).plusSeconds(Long.MIN_VALUE)
                + ":" + time.plusNanos(Long.MIN_VALUE).minusNanos(Long.MIN_VALUE));
        System.out.println(LocalTime.MAX.plusNanos(1) + ":" + LocalTime.MIDNIGHT.minusNanos(1));
        Comparable<LocalTime> comparable = time;
        System.out.println(comparable.compareTo(LocalTime.NOON)
                + ":" + time.isBefore(LocalTime.NOON) + ":" + time.isAfter(LocalTime.MIDNIGHT)
                + ":" + time.equals("not a time"));
        invalid(() -> LocalTime.of(-1, 12));
        invalid(() -> LocalTime.of(0, 60, 1, 0));
        invalid(() -> LocalTime.ofSecondOfDay(86_400));
        invalid(() -> LocalTime.ofNanoOfDay(-1));
        invalid(() -> time.withNano(1_000_000_000));
        invalid(() -> LocalTime.parse("00:12."));
        invalid(() -> LocalTime.parse("24:00"));
        invalid(() -> LocalTime.parse("12:00:00.1234567890"));
    }

    private static void dateTime() {
        LocalDate date = LocalDate.of(2024, 2, 29);
        LocalTime time = LocalTime.of(23, 59, 59, 999_999_999);
        LocalDateTime value = LocalDateTime.of(date, time);
        System.out.println(value + ":" + (value.toLocalDate() == date) + ":" + (value.toLocalTime() == time)
                + ":" + date.atTime(time).equals(time.atDate(date)) + ":" + date.atStartOfDay());
        System.out.println(date.atTime(8, 20) + ":" + date.atTime(8, 20, 15) + ":"
                + date.atTime(8, 20, 15, 1) + ":" + LocalDateTime.of(2024, Month.FEBRUARY, 29, 8, 20));
        System.out.println(value.plusNanos(1) + ":" + date.atStartOfDay().minusNanos(1)
                + ":" + value.plusHours(26) + ":" + value.minusMinutes(1440));
        System.out.println(value.plusMonths(1).withDayOfMonth(30).withHour(9)
                + ":" + value.plusYears(1).withYear(2020).withMonth(4)
                + ":" + value.minusWeeks(3).minusDays(4).minusSeconds(1));
        System.out.println(value.getYear() + ":" + value.getMonth() + ":" + value.getMonthValue()
                + ":" + value.getDayOfMonth() + ":" + value.getDayOfYear() + ":" + value.getDayOfWeek()
                + ":" + value.getHour() + ":" + value.getMinute() + ":" + value.getSecond()
                + ":" + value.getNano() + ":" + value.hashCode());
        ChronoLocalDateTime<LocalDate> chrono = value;
        System.out.println(chrono.toLocalTime() + ":" + chrono.toLocalDate()
                + ":" + chrono.compareTo(value.plusDays(2))
                + ":" + chrono.isBefore(value.plusNanos(1)) + ":" + chrono.isAfter(value.minusNanos(1))
                + ":" + chrono.isEqual(value));
        System.out.println(LocalDateTime.parse(new StringBuilder("2024-02-29t08:12:03.009"))
                + ":" + LocalDateTime.parse("-0001-12-31T23:59")
                + ":" + LocalDateTime.parse("+12024-02-29T12:00"));
        System.out.println(LocalDateTime.MIN + ":" + LocalDateTime.MAX + ":" + LocalDateTime.from(value));
        invalid(() -> LocalDateTime.parse("2023-02-29T08:01"));
        invalid(() -> LocalDateTime.parse("2024-02-29T08:01Z"));
        invalid(() -> LocalDateTime.ofEpochSecond(8102, -1, ZoneOffset.UTC));
    }

    private static void instant() {
        ZoneOffset offset = ZoneOffset.of("+05:30");
        Instant instant = Instant.ofEpochSecond(-1, 999_999_999);
        LocalDateTime value = LocalDateTime.ofInstant(instant, offset);
        System.out.println(value + ":" + value.toEpochSecond(offset)
                + ":" + value.toInstant(offset) + ":" + value.toInstant(ZoneOffset.UTC));
        System.out.println(LocalDateTime.ofEpochSecond(-86_401, 3, ZoneOffset.of("-02:30")));
        ZoneId berlin = ZoneId.of("Europe/Berlin");
        for (String text : new String[] {"2024-03-31T00:59:59Z", "2024-03-31T01:00:00Z"}) {
            Instant source = Instant.parse(text);
            ZonedDateTime zoned = ZonedDateTime.ofInstant(source, berlin);
            ChronoZonedDateTime<LocalDate> chrono = zoned;
            System.out.println(LocalDateTime.ofInstant(source, berlin) + ":"
                    + zoned.toLocalDateTime() + ":" + chrono.toLocalDateTime() + ":"
                    + chrono.toLocalTime() + ":" + LocalTime.from(zoned)
                    + ":" + LocalDateTime.from(zoned));
        }
    }

    private static boolean within(LocalTime sample, LocalTime start, LocalTime end) {
        return start.isAfter(end) ? !sample.isBefore(start) || !sample.isAfter(end)
                : !sample.isBefore(start) && !sample.isAfter(end);
    }

    private static void clock(String expectedZone) {
        ZoneId zone = ZoneId.of(expectedZone);
        Instant start = Instant.now();
        LocalTime defaultTime = LocalTime.now();
        LocalDateTime defaultDateTime = LocalDateTime.now();
        LocalTime explicitTime = LocalTime.now(zone);
        LocalDateTime explicitDateTime = LocalDateTime.now(zone);
        Instant end = Instant.now();
        LocalDateTime lower = LocalDateTime.ofInstant(start, zone);
        LocalDateTime upper = LocalDateTime.ofInstant(end, zone);
        System.out.println("clock:" + expectedZone + ":" + within(defaultTime, lower.toLocalTime(), upper.toLocalTime())
                + ":" + (!defaultDateTime.isBefore(lower) && !defaultDateTime.isAfter(upper))
                + ":" + within(explicitTime, lower.toLocalTime(), upper.toLocalTime())
                + ":" + (!explicitDateTime.isBefore(lower) && !explicitDateTime.isAfter(upper)));
    }

    public static void main(String[] args) {
        time();
        dateTime();
        instant();
        clock(args.length == 0 ? "UTC" : args[0]);
    }
}
