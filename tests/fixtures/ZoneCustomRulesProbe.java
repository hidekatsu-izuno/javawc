import java.time.*;
import java.time.zone.*;
import java.util.*;

public class ZoneCustomRulesProbe {
    public static void main(String[] args) {
        ZoneOffset utc = ZoneOffset.UTC;
        ZoneOffset summer = ZoneOffset.ofHours(1);
        LocalDateTime march = LocalDateTime.of(2024, 3, 31, 1, 0);
        LocalDateTime october = LocalDateTime.of(2024, 10, 27, 2, 0);
        ZoneOffsetTransition gap = ZoneOffsetTransition.of(march, utc, summer);
        ZoneOffsetTransition fold = ZoneOffsetTransition.of(october, summer, utc);
        List<ZoneOffsetTransition> history = new ArrayList<>();
        history.add(gap);
        history.add(fold);
        ZoneRules rules = ZoneRules.of(utc, utc, Collections.emptyList(), history, Collections.emptyList());
        ZoneRules copy = ZoneRules.of(utc, utc, Collections.emptyList(), history, Collections.emptyList());
        history.clear();
        System.out.println(rules);
        System.out.println(rules.equals(copy));
        System.out.println(rules.hashCode());
        System.out.println(rules.isFixedOffset());
        System.out.println(rules.getTransitions().size());
        try { rules.getTransitions().clear(); }
        catch (UnsupportedOperationException ex) { System.out.println("immutable"); }
        for (LocalDateTime time : new LocalDateTime[]{march.minusMinutes(1), march, march.plusHours(1),
                october.minusMinutes(30), october, october.plusDays(1)}) {
            System.out.println(rules.getOffset(time));
            System.out.println(rules.getValidOffsets(time));
            System.out.println(rules.isValidOffset(time, utc));
        }
        for (Instant instant : new Instant[]{gap.getInstant().minusSeconds(1), gap.getInstant(), fold.getInstant()}) {
            System.out.println(rules.getOffset(instant));
            System.out.println(rules.getStandardOffset(instant));
            System.out.println(rules.getDaylightSavings(instant).getSeconds());
            System.out.println(rules.isDaylightSavings(instant));
        }
        ZoneRules standard = ZoneRules.of(utc, utc, Collections.singletonList(gap), Collections.emptyList(), Collections.emptyList());
        System.out.println(standard.getStandardOffset(gap.getInstant()));
        System.out.println(standard.getDaylightSavings(gap.getInstant()).getSeconds());
        System.out.println(standard);
        ZoneRules fixed = ZoneRules.of(utc, utc, Collections.emptyList(), Collections.emptyList(), Collections.emptyList());
        System.out.println(fixed.isFixedOffset());
        System.out.println(fixed.equals(ZoneRules.of(utc)));
        System.out.println(fixed.hashCode());
        try { ZoneRules.of(utc, utc, null, history, Collections.emptyList()); }
        catch (NullPointerException ex) { System.out.println(ex.getMessage()); }
    }
}
