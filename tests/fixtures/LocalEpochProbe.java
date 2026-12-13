import java.time.*;

public class LocalEpochProbe {
    private static void failure(Runnable action) {
        try {
            action.run();
            throw new AssertionError();
        } catch (DateTimeException | NullPointerException e) {
            System.out.println(e);
        }
    }

    public static void main(String[] args) {
        for (Instant instant : new Instant[] {Instant.ofEpochSecond(-86401, 999999999),
                Instant.ofEpochSecond(-1, 999999999), Instant.EPOCH,
                Instant.parse("2011-12-30T09:59:59.999999999Z"),
                Instant.parse("2011-12-30T10:00:00Z")}) {
            for (ZoneId zone : new ZoneId[] {ZoneOffset.UTC, ZoneOffset.MIN, ZoneOffset.MAX,
                    ZoneOffset.of("+00:00:01"), ZoneId.of("Pacific/Apia")}) {
                LocalDate date = LocalDate.ofInstant(instant, zone);
                LocalTime time = LocalTime.ofInstant(instant, zone);
                ZoneOffset offset = zone.getRules().getOffset(instant);
                System.out.println(date + " " + time + " " + offset + " "
                    + date.toEpochSecond(time, offset) + " " + time.toEpochSecond(date, offset));
            }
        }
        for (LocalDate date : new LocalDate[] {LocalDate.MIN, LocalDate.of(0, 2, 29), LocalDate.MAX}) {
            for (LocalTime time : new LocalTime[] {LocalTime.MIN, LocalTime.MAX}) {
                for (ZoneOffset offset : new ZoneOffset[] {ZoneOffset.MIN, ZoneOffset.MAX}) {
                    long seconds = date.toEpochSecond(time, offset);
                    System.out.println(seconds + " " + time.toEpochSecond(date, offset) + " "
                        + LocalDate.ofInstant(Instant.ofEpochSecond(seconds), offset));
                }
            }
        }
        failure(() -> LocalDate.ofInstant(null, null));
        failure(() -> LocalDate.ofInstant(Instant.EPOCH, null));
        failure(() -> LocalDate.ofInstant(Instant.MIN, ZoneOffset.MIN));
        failure(() -> LocalDate.ofInstant(Instant.MAX, ZoneOffset.MAX));
        failure(() -> LocalDate.EPOCH.toEpochSecond(null, null));
        failure(() -> LocalTime.NOON.toEpochSecond(null, null));
        failure(() -> LocalTime.NOON.toEpochSecond(LocalDate.EPOCH, null));
        failure(() -> LocalDate.EPOCH.toEpochSecond(LocalTime.NOON, null));
    }
}
