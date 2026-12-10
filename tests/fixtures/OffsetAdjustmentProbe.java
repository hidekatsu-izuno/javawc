import java.time.LocalDateTime;
import java.time.LocalTime;
import java.time.OffsetDateTime;
import java.time.OffsetTime;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.format.DateTimeFormatter;

public final class OffsetAdjustmentProbe {
    public static void main(String[] args) {
        ZoneOffset first = ZoneOffset.of("+05:30");
        ZoneOffset second = ZoneOffset.of("-08:15");
        OffsetTime time = LocalTime.of(1, 2, 3, 123000000).atOffset(first);
        System.out.println(time + ":" + (time.getOffset() == first));
        System.out.println(time.withOffsetSameInstant(second));
        System.out.println(time.withOffsetSameLocal(second));
        System.out.println((time.withOffsetSameInstant(first) == time) + ":" + (time.withOffsetSameLocal(first) == time));
        System.out.println(DateTimeFormatter.ofPattern("HH:mm:ss.SSS").format(time));
        OffsetTime overnight = LocalTime.of(0, 30).atOffset(ZoneOffset.of("-18:00"));
        System.out.println(overnight.withOffsetSameInstant(ZoneOffset.of("+18:00")));
        for (String prefix : new String[] {"", "UT", "UTC", "GMT"}) {
            ZoneId region = ZoneId.ofOffset(prefix, first);
            System.out.println(region + ":" + region.getRules().isFixedOffset() + ":" + (region == first));
            System.out.println(ZoneId.ofOffset(prefix, ZoneOffset.UTC));
        }
        try {
            ZoneId.ofOffset("EST", first);
        } catch (IllegalArgumentException bad) {
            System.out.println(bad.getMessage());
        }
        ZoneId newYork = ZoneId.of("America/New_York");
        OffsetDateTime date = OffsetDateTime.of(LocalDateTime.of(2024, 11, 3, 1, 30), ZoneOffset.of("-05:00"));
        System.out.println(date.atZoneSameInstant(newYork));
        System.out.println(date.atZoneSimilarLocal(newYork));
        System.out.println(date.atZoneSameInstant(ZoneOffset.UTC) + ":" + date.atZoneSimilarLocal(ZoneOffset.UTC));
        System.out.println(DateTimeFormatter.ofPattern("uuuu/MM/dd HH:mm").format(date));
        System.out.println(DateTimeFormatter.ofPattern("uuuu/MM/dd HH:mm").withZone(ZoneOffset.UTC).format(date));
    }
}
