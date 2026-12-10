import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.LocalTime;
import java.time.ZoneId;
import java.time.ZonedDateTime;
import java.time.format.DateTimeFormatter;
import java.util.Locale;

public final class DateTimeFormatterPatternProbe {
    public static void main(String[] args) {
        Instant instant = Instant.parse("2008-06-03T11:05:30.123456789Z");
        Locale us = Locale.US;
        ZoneId gmt = ZoneId.of("GMT");
        DateTimeFormatter http = DateTimeFormatter.ofPattern("EEE, dd MMM yyyy HH:mm:ss zzz", us);
        DateTimeFormatter fixed = http.withZone(gmt);
        System.out.println(http.getZone() == null && fixed.getZone() == gmt && fixed.getLocale() == us);
        System.out.println(fixed.withZone(gmt) == fixed && fixed.withZone(ZoneId.of("GMT")) == fixed);
        System.out.println(fixed.withZone(null).getZone() == null);
        System.out.println(fixed.format(instant));
        System.out.println(fixed.format(ZonedDateTime.ofInstant(instant, ZoneId.of("Asia/Tokyo"))));
        System.out.println(DateTimeFormatter.RFC_1123_DATE_TIME.withZone(gmt).format(instant));
        System.out.println(ZonedDateTime.parse("Tue, 03 Jun 2008 11:05:30 GMT", http));
        System.out.println(ZonedDateTime.parse("Tuesday, 03-Jun-08 11:05:30 GMT",
                DateTimeFormatter.ofPattern("EEEE, dd-MMM-yy HH:mm:ss zzz", us)));
        System.out.println(ZonedDateTime.parse("Tue Jun 03 11:05:30 2008",
                DateTimeFormatter.ofPattern("EEE MMM dd HH:mm:ss yyyy", us).withZone(gmt)));

        LocalDate date = LocalDate.of(2008, 6, 3);
        LocalTime time = LocalTime.of(11, 5, 30, 123456789);
        System.out.println(DateTimeFormatter.ofPattern("EEEE dd MMMM uuuu", Locale.FRANCE).format(date));
        System.out.println(DateTimeFormatter.ofPattern("uuuu-MM-dd'T'HH:mm:ss.SSSSSSSSS", us)
                .format(LocalDateTime.of(date, time)));
        System.out.println(DateTimeFormatter.ofPattern("HH:mm:ss.SSS", us).format(time));
        System.out.println(DateTimeFormatter.ofPattern("EEE dd MMM", us)
                .format(ZonedDateTime.ofInstant(instant, gmt)));
        System.out.println(fixed.withZone(ZoneId.of("Europe/Paris")).format(instant));
        System.out.println(ZonedDateTime.parse("2023-02-30 24:00:00",
                DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm:ss").withZone(gmt)));
        System.out.println(DateTimeFormatter.ofPattern("EEEE dd MMMM uuuu").format(date));
        try {
            DateTimeFormatter.ofPattern("JJJ", us);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            DateTimeFormatter.ofPattern("HH:mm:ss").format(date);
        } catch (java.time.temporal.UnsupportedTemporalTypeException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
