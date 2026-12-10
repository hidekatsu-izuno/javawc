import java.time.Instant;
import java.time.LocalDateTime;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.zone.ZoneOffsetTransition;
import java.time.zone.ZoneRules;

public final class ZoneOffsetTransitionProbe {
    private static void describe(ZoneOffsetTransition transition) {
        System.out.println(transition + ":" + transition.getInstant() + ":"
                + transition.getDateTimeBefore() + ":" + transition.getDateTimeAfter() + ":"
                + transition.getDuration().getSeconds() + ":" + transition.isGap() + ":"
                + transition.isOverlap() + ":" + transition.isValidOffset(transition.getOffsetBefore())
                + ":" + transition.isValidOffset(transition.getOffsetAfter())
                + ":" + transition.isValidOffset(null) + ":" + transition.hashCode());
    }

    private static void exception(Runnable action) {
        try {
            action.run();
            System.out.println("no exception");
        } catch (IllegalArgumentException | NullPointerException error) {
            System.out.println(error.getClass().getSimpleName() + ":" + error.getMessage());
        }
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void main(String[] ignored) {
        ZoneRules rules = ZoneId.of("America/New_York").getRules();
        LocalDateTime inGap = LocalDateTime.of(2024, 3, 10, 2, 38, 0, 3123);
        LocalDateTime inOverlap = LocalDateTime.of(2024, 11, 3, 1, 44);
        ZoneOffsetTransition gap = rules.getTransition(inGap);
        ZoneOffsetTransition overlap = rules.getTransition(inOverlap);
        describe(gap);
        describe(overlap);
        System.out.println("valid " + rules.isValidOffset(inGap, gap.getOffsetBefore()) + ":"
                + rules.isValidOffset(inOverlap, overlap.getOffsetBefore()) + ":"
                + rules.isValidOffset(inOverlap, overlap.getOffsetAfter()));
        System.out.println("wall boundaries " + rules.getTransition(gap.getDateTimeBefore().minusNanos(1))
                + ":" + rules.getTransition(gap.getDateTimeBefore())
                + ":" + rules.getTransition(gap.getDateTimeAfter().minusNanos(1))
                + ":" + rules.getTransition(gap.getDateTimeAfter()));
        Instant instant = gap.getInstant();
        System.out.println("instant boundaries " + rules.nextTransition(instant.minusNanos(1)).equals(gap)
                + ":" + rules.nextTransition(instant).equals(overlap)
                + ":" + rules.previousTransition(instant).equals(gap)
                + ":" + rules.previousTransition(instant.plusNanos(1)).equals(gap));
        ZoneOffsetTransition custom = ZoneOffsetTransition.of(
                gap.getDateTimeBefore(), gap.getOffsetBefore(), gap.getOffsetAfter());
        System.out.println("value " + custom.equals(gap) + ":" + (custom.hashCode() == gap.hashCode())
                + ":" + custom.compareTo(overlap) + ":" + ((Comparable) overlap).compareTo(gap)
                + ":" + (custom.getDateTimeBefore() == gap.getDateTimeBefore()));
        exception(() -> ZoneOffsetTransition.of(inOverlap, ZoneOffset.UTC, ZoneOffset.UTC));
        exception(() -> ZoneOffsetTransition.of(inGap, ZoneOffset.UTC, gap.getOffsetAfter()));
        exception(() -> ZoneOffsetTransition.of(null, ZoneOffset.UTC, gap.getOffsetAfter()));

        ZoneRules fixed = ZoneOffset.of("+05:45").getRules();
        System.out.println("fixed " + fixed.getTransition(null) + ":"
                + fixed.nextTransition(null) + ":" + fixed.previousTransition(null));
        ZoneRules lordHowe = ZoneId.of("Australia/Lord_Howe").getRules();
        describe(lordHowe.getTransition(LocalDateTime.of(2024, 10, 6, 2, 10)));
        System.out.println("first " + rules.nextTransition(Instant.MIN) + ":" + rules.previousTransition(Instant.MIN));
        Instant future = LocalDateTime.of(12000, 7, 1, 9, 0).toInstant(ZoneOffset.UTC);
        System.out.println("far " + rules.previousTransition(future) + ":" + rules.nextTransition(future));
        ZoneRules tokyo = ZoneId.of("Asia/Tokyo").getRules();
        System.out.println("past-only " + tokyo.previousTransition(future) + ":" + tokyo.nextTransition(future));
    }
}
