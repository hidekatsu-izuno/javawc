import java.time.Instant;
import java.time.LocalDate;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeParseException;

public class ZonedDateTimeProbe {
    private static final DateTimeFormatter RFC = DateTimeFormatter.RFC_1123_DATE_TIME;
    private static final DateTimeFormatter ISO = DateTimeFormatter.ISO_ZONED_DATE_TIME;

    private static void check(String input, DateTimeFormatter formatter) {
        try {
            ZonedDateTime value = ZonedDateTime.parse(new StringBuilder(input), formatter);
            System.out.println(value + "/" + formatter.format(value) + "/" + value.hashCode());
        } catch (DateTimeParseException failure) {
            System.out.println(failure.getMessage() + "/" + failure.getErrorIndex()
                    + "/" + failure.getParsedString() + "/" + failure.getCause());
        }
    }

    private static void error(Runnable action) {
        try {
            action.run();
        } catch (RuntimeException failure) {
            System.out.println(failure.getClass().getSimpleName() + "/" + failure.getMessage());
        }
    }

    public static void main(String[] args) {
        check("Tue, 3 Jun 2008 11:05:30 GMT", RFC);
        check("3 jun 2008 1:5:3 gmt", RFC);
        check("03 Jun 2008 11:05 +02", RFC);
        check("3 Jun 08 11:05 +0200", RFC);
        check("3 Jun 2008 11:05 +02:00", RFC);
        check("3 Jun 2008 11:05 GMTx", RFC);
        check("3 Jun 2008 11:05 +1930", RFC);
        check("4 Jun 2008 24:00 GMT", RFC);
        check("Mon, 3 Jun 2008 11:05 GMT", RFC);
        check("31 Feb 2008 00:00 GMT", RFC);
        check("3 Jun 2008 25:01 GMT", RFC);
        check("2024-03-31T02:30:00+01:00[Europe/Paris]", ISO);
        check("2024-03-31t02:30z[UTC]", ISO);
        check("2024-03-31T02:30+01", ISO);
        check("2024-03-31T02:30Z[unknown]", ISO);
        check("2024-03-31T02:30+01:00[+02:00]", ISO);
        check("2024-03-31T02:30:00.1+00:00", ISO);
        check("2024-03-31T24:00Z", ISO);
        check("2024-02-30T00:00Z", ISO);
        check("+999999999-12-31T23:59:59+18:00", ISO);

        ZonedDateTime offset = ZonedDateTime.parse("2024-11-03T01:30:00.123456789-04:00");
        ZonedDateTime region = ZonedDateTime.parse("2024-11-03T01:30:00.123456789-04:00[America/New_York]");
        System.out.println(offset.equals(region) + "/" + offset.isEqual(region));
        System.out.println(region.equals(ZonedDateTime.parse(region.toString())) + "/" + region.hashCode());
        System.out.println(region.getZone() + "/" + region.getOffset() + "/" + region.getOffset().getTotalSeconds());
        System.out.println(region.toLocalDate() + "/" + region.toEpochSecond() + "/" + region.toInstant());
        System.out.println(region.getYear() + "/" + region.getMonthValue() + "/" + region.getDayOfMonth()
                + "/" + region.getDayOfYear() + "/" + region.getHour() + "/" + region.getMinute()
                + "/" + region.getSecond() + "/" + region.getNano());
        System.out.println(region.format(DateTimeFormatter.ISO_OFFSET_DATE_TIME));
        System.out.println(region.format(DateTimeFormatter.ISO_LOCAL_DATE_TIME));
        System.out.println(DateTimeFormatter.ISO_LOCAL_DATE.format(LocalDate.of(2001, 4, 6)));

        ZoneId tokyo = ZoneId.of("Asia/Tokyo");
        ZonedDateTime tokyoValue = ZonedDateTime.ofInstant(Instant.parse("2008-06-03T11:05:30Z"), tokyo);
        System.out.println(tokyoValue + "/" + tokyoValue.hashCode() + "/" + RFC.format(tokyoValue));
        System.out.println(Instant.parse("2008-06-03T11:05:30Z").atZone(tokyo).equals(tokyoValue));
        System.out.println(tokyoValue.withZoneSameInstant(ZoneOffset.UTC));
        System.out.println(tokyoValue == tokyoValue.withZoneSameInstant(ZoneId.of("Asia/Tokyo")));
        System.out.println(ZoneId.of("UTC+2") + "/" + ZoneOffset.of("-02:30:17") + "/"
                + (ZoneOffset.UTC == ZoneOffset.of("Z")));
        Comparable<ZoneOffset> offsetOrder = ZoneOffset.of("+00:15");
        System.out.println(offsetOrder.compareTo(ZoneOffset.UTC));
        error(() -> ZoneId.of("No/Such_Region"));
        error(() -> ZonedDateTime.parse("date", null));
        error(() -> ZonedDateTime.parse(null));
        error(() -> RFC.format(null));
        error(() -> RFC.format(ZonedDateTime.parse("+10000-12-31T23:59:59+18:00")));
        error(() -> Instant.MAX.atZone(ZoneOffset.UTC));
        error(() -> Instant.EPOCH.atZone(null));
        error(() -> ZonedDateTime.ofInstant(Instant.MIN, ZoneId.of("Europe/Paris")));
        check("2008-06-03", DateTimeFormatter.ISO_LOCAL_DATE);
        check("2008-06-03T01:02:03.4", DateTimeFormatter.ISO_LOCAL_DATE_TIME);
        error(() -> RFC.format(Instant.EPOCH));
        error(() -> ISO.format(LocalDate.of(1970, 1, 1)));
        error(() -> ZoneOffset.ofTotalSeconds(65_000));
    }
}
