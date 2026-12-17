import java.time.*;
import java.time.temporal.*;
import java.util.Locale;

public class TemporalOperatorProbe {
    public static void main(String[] args) {
        for (Locale l : new Locale[]{Locale.ROOT, Locale.US, Locale.JAPAN, Locale.FRANCE,
                Locale.GERMANY, Locale.forLanguageTag("zh-Hant-TW"), Locale.forLanguageTag("ar-EG")}) {
            for (ChronoField field : ChronoField.values()) {
                System.out.println(field.getDisplayName(l));
            }
        }
        LocalDate date = LocalDate.of(2024, 2, 28);
        int days = 2;
        TemporalAdjuster next = TemporalAdjusters.ofDateAdjuster(d -> d.plusDays(days));
        System.out.println(date.with(next));
        System.out.println(date.atTime(12, 34).with(next));
        System.out.println(date.with(TemporalAdjusters.lastDayOfMonth()));
        System.out.println(date.with(TemporalAdjusters.next(DayOfWeek.MONDAY)));
        try { TemporalAdjusters.ofDateAdjuster(null); throw new AssertionError(); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { next.adjustInto(LocalTime.NOON); throw new AssertionError(); }
        catch (DateTimeException e) { System.out.println(e.getClass().getName()); }
        Throwable cause = new IllegalStateException("original");
        UnsupportedTemporalTypeException e = new UnsupportedTemporalTypeException("field", cause);
        System.out.println(e.getMessage() + "/" + (e.getCause() == cause));
    }
}
