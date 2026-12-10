import java.time.DayOfWeek;
import java.time.temporal.WeekFields;
import java.util.Locale;

public final class WeekFieldsProbe {
    public static void main(String[] args) {
        for (String tag : new String[] {
                "en", "fr", "en-GB", "fr-US", "zz-GB", "zz-001", "zh-CN",
                "ar-AE", "fa-IR", "ga-IE", "pt-PT", "fr-FR-x-custom",
                "en-GB-u-fw-sun", "en-US-u-rg-gbzzzz", "en-US-u-fw-tue-rg-gbzzzz",
                "en-US-u-fw-mon-tue", "en-GB-u-rg-001zzzz"
        }) {
            WeekFields week = WeekFields.of(Locale.forLanguageTag(tag));
            DayOfWeek first = week.getFirstDayOfWeek();
            int minimum = week.getMinimalDaysInFirstWeek();
            System.out.println(tag + "=" + week + ":" + first.getValue() + ":" + minimum
                    + ":" + (week == WeekFields.of(first, minimum)));
        }
        int count = 0;
        for (DayOfWeek first : DayOfWeek.values()) {
            for (int minimum = 1; minimum <= 7; minimum++) {
                WeekFields left = WeekFields.of(first, minimum);
                WeekFields right = WeekFields.of(first, minimum);
                if (left == right && left.hashCode() == ++count && !left.equals(null)
                        && !left.equals(first) && left.getFirstDayOfWeek() == first
                        && left.getMinimalDaysInFirstWeek() == minimum) {
                    continue;
                }
                throw new AssertionError(left);
            }
        }
        WeekFields iso = WeekFields.of(DayOfWeek.MONDAY, 4);
        System.out.println(count + ":" + (WeekFields.ISO == iso) + ":" + iso.equals(WeekFields.ISO)
                + ":" + (WeekFields.SUNDAY_START == WeekFields.of(DayOfWeek.SUNDAY, 1)));
        try {
            WeekFields.of((Locale) null);
        } catch (NullPointerException failure) {
            System.out.println(failure.getClass().getSimpleName() + ":" + failure.getMessage());
        }
        try {
            WeekFields.of(null, 1);
        } catch (NullPointerException failure) {
            System.out.println(failure.getClass().getSimpleName() + ":" + failure.getMessage());
        }
        try {
            WeekFields.of(DayOfWeek.SUNDAY, 8);
        } catch (IllegalArgumentException failure) {
            System.out.println(failure.getClass().getSimpleName() + ":" + failure.getMessage());
        }
    }
}
