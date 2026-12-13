import java.time.*;

public class LocalZoneCompositionProbe {
    private static void start(LocalDate date, ZoneId zone) {
        ZonedDateTime first = date.atStartOfDay(zone);
        System.out.println(first + " " + first.toInstant() + " " + date.atStartOfDay().atZone(zone));
    }

    public static void main(String[] args) {
        LocalDate leap = LocalDate.of(2024, 2, 29);
        LocalTime late = LocalTime.of(23, 59, 59, 987654321);
        for (ZoneOffset offset : new ZoneOffset[] {ZoneOffset.UTC, ZoneOffset.of("-03:30"),
                ZoneOffset.of("+05:45:15"), ZoneOffset.ofHours(18)}) {
            OffsetDateTime fromLocal = leap.atTime(late).atOffset(offset);
            OffsetDateTime fromTime = leap.atTime(late.atOffset(offset));
            System.out.println(fromLocal + " " + fromTime + " " + fromLocal.equals(fromTime));
            start(leap, offset);
        }
        start(leap, ZoneId.of("Europe/Paris"));
        start(LocalDate.of(2018, 11, 4), ZoneId.of("America/Sao_Paulo"));
        start(LocalDate.of(2020, 11, 1), ZoneId.of("America/Havana"));
        start(LocalDate.of(2011, 12, 30), ZoneId.of("Pacific/Apia"));
        // A gap from 23:30 to 00:30 makes the first valid time differ from atZone.
        start(LocalDate.of(1919, 3, 31), ZoneId.of("America/Toronto"));
        try { leap.atStartOfDay(null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { leap.atTime(late).atOffset(null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { leap.atTime((OffsetTime) null); }
        catch (NullPointerException e) { System.out.println(e.getClass().getName()); }
    }
}
