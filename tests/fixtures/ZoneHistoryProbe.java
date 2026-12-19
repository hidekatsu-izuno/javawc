import java.time.*;
import java.time.zone.*;
import java.util.List;

public final class ZoneHistoryProbe {
    public static void main(String[] args) {
        for (String id : List.of("UTC", "Asia/Tokyo", "America/New_York", "Europe/Paris", "Australia/Lord_Howe")) {
            ZoneRules rules = ZoneId.of(id).getRules();
            List<ZoneOffsetTransition> history = rules.getTransitions();
            List<ZoneOffsetTransitionRule> future = rules.getTransitionRules();
            System.out.println(id + " " + history.size() + " " + future.size());
            if (!history.isEmpty()) {
                System.out.println(history.get(0));
                System.out.println(history.get(history.size() - 1));
                try { history.remove(0); } catch (UnsupportedOperationException expected) {
                    System.out.println("immutable history");
                }
            }
            for (ZoneOffsetTransitionRule rule : future) {
                System.out.println(rule);
                System.out.println(rule.createTransition(2040));
            }
            if (!future.isEmpty()) {
                try { future.remove(0); } catch (UnsupportedOperationException expected) {
                    System.out.println("immutable rules");
                }
            }
        }
        ZoneOffset zero = ZoneOffset.UTC;
        ZoneOffsetTransition neutral = ZoneOffsetTransitionRule.of(Month.JANUARY,
            1, null, LocalTime.MIDNIGHT, false, ZoneOffsetTransitionRule.TimeDefinition.WALL,
            zero, zero, zero).createTransition(2025);
        System.out.println(neutral.isValidOffset(zero));
    }
}
