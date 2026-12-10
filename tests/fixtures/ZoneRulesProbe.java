import java.time.Instant;
import java.time.LocalDateTime;
import java.time.OffsetDateTime;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;
import java.time.zone.ZoneRules;
import java.util.List;
import java.util.TimeZone;

public class ZoneRulesProbe {
    private static void show(ZoneId zone, LocalDateTime local) {
        ZoneRules rules = zone.getRules();
        ZonedDateTime value = ZonedDateTime.of(local, zone);
        OffsetDateTime withOffset = value.toOffsetDateTime();
        List<ZoneOffset> valid = rules.getValidOffsets(local);
        System.out.println(valid.getClass().getSimpleName() + ":" + valid);
        System.out.println(rules.getOffset(local) + ":" + rules.getOffset(value.toInstant())
                + ":" + value + ":" + withOffset + ":" + withOffset.toEpochSecond()
                + ":" + withOffset.getNano() + ":" + withOffset.toLocalDateTime()
                + ":" + withOffset.toInstant().equals(value.toInstant()));
        if (valid.size() == 2) {
            try {
                valid.set(0, ZoneOffset.UTC);
                System.out.println(valid);
            } catch (UnsupportedOperationException error) {
                System.out.println(error.getClass().getSimpleName());
            }
        }
    }

    public static void main(String[] ignored) {
        ZoneId newYork = ZoneId.of("America/New_York");
        ZoneId lordHowe = ZoneId.of("Australia/Lord_Howe");
        ZoneId utcRegion = ZoneId.of("Etc/UTC");
        ZoneOffset fixed = ZoneOffset.of("+05:45");
        System.out.println((newYork.getRules() == newYork.getRules()) + ":"
                + newYork.getRules().isFixedOffset() + ":" + utcRegion.getRules().isFixedOffset());
        System.out.println(fixed.getRules().isFixedOffset() + ":" + (fixed.getRules().getOffset((Instant) null) == fixed)
                + ":" + (ZoneRules.of(fixed).getOffset((LocalDateTime) null) == fixed));

        show(newYork, LocalDateTime.of(2024, 3, 10, 2, 30, 1, 123456789));
        show(newYork, LocalDateTime.of(2024, 11, 3, 1, 30));
        show(newYork, LocalDateTime.of(1880, 6, 15, 12, 5));
        show(newYork, LocalDateTime.of(12000, 7, 1, 9, 0));
        show(lordHowe, LocalDateTime.of(2024, 10, 6, 2, 10));
        show(lordHowe, LocalDateTime.of(2024, 4, 7, 1, 45));
        show(fixed, LocalDateTime.of(2000, 2, 29, 4, 3, 2, 1));
        show(utcRegion, LocalDateTime.of(2001, 1, 1, 0, 0));

        TimeZone previous = TimeZone.getDefault();
        try {
            TimeZone.setDefault(TimeZone.getTimeZone("Asia/Tokyo"));
            System.out.println(ZoneId.systemDefault());
            TimeZone.setDefault(TimeZone.getTimeZone("GMT+05:45"));
            System.out.println(ZoneId.systemDefault());
        } finally {
            TimeZone.setDefault(previous);
        }
        System.out.println(ZoneId.systemDefault());
    }
}
