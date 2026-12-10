import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.LocalTime;
import java.time.OffsetDateTime;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;
import java.time.chrono.ChronoLocalDateTime;
import java.time.temporal.Temporal;
import java.time.temporal.TemporalAdjuster;

public final class ZonedAdjusterProbe {
    private static final class Same implements TemporalAdjuster {
        public Temporal adjustInto(Temporal value) {
            return value;
        }
    }

    private static final class OtherType implements TemporalAdjuster {
        public Temporal adjustInto(Temporal value) {
            return LocalTime.MIDNIGHT;
        }
    }

    public static void main(String[] args) {
        ZoneId newYork = ZoneId.of("America/New_York");
        ZoneOffset earlyOffset = ZoneOffset.of("-04:00");
        ZoneOffset lateOffset = ZoneOffset.of("-05:00");
        LocalDateTime overlap = LocalDateTime.of(2024, 11, 3, 1, 45, 3, 425000000);
        ZonedDateTime early = overlap.atZone(newYork);
        ZonedDateTime late = ZonedDateTime.ofLocal(overlap, newYork, lateOffset);
        System.out.println(early + ":" + early.toInstant());
        System.out.println(late + ":" + late.toInstant() + ":" + (late.getOffset() == lateOffset));
        System.out.println(ZonedDateTime.ofLocal(overlap, newYork, ZoneOffset.UTC));
        System.out.println(((ChronoLocalDateTime<?>) overlap).atZone(newYork).equals(early));
        System.out.println(late.with(LocalTime.of(1, 10)));
        System.out.println(late.with(LocalDate.of(2024, 7, 4)));
        LocalDateTime gap = LocalDateTime.of(2024, 3, 10, 2, 15);
        System.out.println(late.with(gap) + ":" + gap.atZone(newYork));
        ZoneId lordHowe = ZoneId.of("Australia/Lord_Howe");
        System.out.println(LocalDateTime.of(2024, 10, 6, 2, 10).atZone(lordHowe));
        System.out.println(late.with(OffsetDateTime.of(overlap, earlyOffset)));
        System.out.println(late.with(Instant.EPOCH));
        System.out.println(late.with(earlyOffset) + ":" + (late.with(ZoneOffset.UTC) == late));
        System.out.println((late.with(lateOffset) == late) + ":" + (late.with(new Same()) == late));
        System.out.println(((Temporal) late).with(LocalTime.MIDNIGHT));
        System.out.println(ZonedDateTime.ofLocal(overlap, lateOffset, earlyOffset).getOffset() == lateOffset);
        try {
            late.with(new OtherType());
        } catch (ClassCastException expected) {
            System.out.println("adjustment must return a ZonedDateTime");
        }
    }
}
